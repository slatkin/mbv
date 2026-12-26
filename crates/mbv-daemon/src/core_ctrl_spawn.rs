use super::control_queue::unified_queue_state_for_peer;
use super::core::{DaemonEvent, SharedQueueState};
use crate::connection_limit::ConnectionSlot;
use crate::ctrl::{ClientRegistry, CtrlConnectionRole, CtrlOutbound, CtrlTransport};
use crate::{DaemonRole, OwnerSettingsReader};
use mbv_ctrl::{
    CTRL_CAP_ABS_BOOK_PROGRESS, CTRL_CAP_ABS_BOOK_QUEUE, CTRL_CAP_ABS_PROGRESS, CTRL_CAP_ABS_QUEUE,
    CTRL_CAP_EMBY_SESSION_OUTPUT, CTRL_CAP_NAMED_QUEUES, CTRL_CAP_OUTPUT_DEVICES,
    CTRL_CAP_OWNER_ACTION, CTRL_CAP_OWNER_QUEUE_SOURCE_UPDATE, CTRL_CAP_PINNED_WINDOW,
    CTRL_CAP_PLAYBACK_OUTPUT, CTRL_CAP_SERVICE_SETUP_ADMIN, CTRL_CAP_SINGLE_GUI_WINDOW,
    CTRL_CAP_SUBSONIC_QUEUE, CTRL_CAP_TWITCH_QUEUE, CTRL_CAP_WINDOW_VIDEO_HANDOFF,
    CTRL_CAP_WINDOW_VIDEO_ROUTE, CtrlCmd, CtrlEvent, CtrlHello,
};
use mbv_net::stream::SocketStream;
use std::io::{BufRead, BufReader, ErrorKind, Write};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Deadline for an accepted Client's whole protocol Hello line. It bounds the
/// line, not one read of it: see [`read_hello_line`].
const CTRL_HELLO_DEADLINE: Duration = Duration::from_secs(10);

/// Interval the accepted stream allows between individual command writes.
const CTRL_WRITE_TIMEOUT: Duration = Duration::from_secs(30);

/// Decode one inbound ctrl line as a `CtrlCmd` — the single decode entry the
/// Hello classification and the per-line command loop share. The
/// ctrl-protocol-conformance corpus check in `tests/` pins this exact
/// function (design D6).
pub fn decode_ctrl_cmd(line: &str) -> Result<CtrlCmd, serde_json::Error> {
    serde_json::from_str::<CtrlCmd>(line)
}

/// Why one control command did not decode. It holds no value of that command.
///
/// A `serde_json::Error` shows the string value that it rejected in its
/// `Display` text. A Queue credential travels in a control command, so that
/// text can hold a secret. The daemon reports the error class, the line, and
/// the column only (design D9 of `mbvd-queue-credentials`).
#[derive(Debug)]
struct CtrlParseFailure {
    class: &'static str,
    line: usize,
    column: usize,
}

impl CtrlParseFailure {
    /// Read the three value-free facts of one serde error.
    fn of(error: &serde_json::Error) -> Self {
        Self {
            class: class_name(error.classify()),
            line: error.line(),
            column: error.column(),
        }
    }

    /// The reason that the Client receives. It holds no value of the command.
    fn reason(&self) -> String {
        format!(
            "mbvd ignored an unparsable control command: {} error at line {}, column {}",
            self.class, self.line, self.column
        )
    }
}

/// The name of one serde error class. `serde_json` gives no `Display` for the
/// class, so the daemon names the four classes itself.
fn class_name(class: serde_json::error::Category) -> &'static str {
    match class {
        serde_json::error::Category::Io => "io",
        serde_json::error::Category::Syntax => "syntax",
        serde_json::error::Category::Data => "data",
        serde_json::error::Category::Eof => "eof",
    }
}

/// What one decoded Hello classifies into for admission and registration
/// (tray-pin-swap design D7).
struct HelloClassification {
    /// The Audiobookshelf progress negotiations, which gate progress events
    /// rather than queue transport and so are not part of
    /// [`crate::ctrl::PeerHelloCapabilities`].
    abs_progress: bool,
    abs_book_progress: bool,
    capabilities: crate::ctrl::PeerHelloCapabilities,
    role: CtrlConnectionRole,
    swap_token: Option<String>,
    /// The launch's `XDG_ACTIVATION_TOKEN` (add-gui-inline-video design D19).
    /// A refused second GUI window hands it to the attached one, so the
    /// launch's compositor activation lands on the window that comes forward.
    activation_token: Option<String>,
}

/// Capabilities this runtime's daemon Hello advertises. Decided once at
/// startup and passed to every ctrl accept (cast-owner-output design D2/D3:
/// `playback-output` only when the runtime supplies a Cast connector;
/// emby-session-owner-output design D2: `emby-session-output` only when the
/// runtime hook enables it).
///
/// A static transport capability of the build takes no flag here:
/// `subsonic-queue` (add-subsonic-service design D10) says the binary decodes
/// `QueueItem::Subsonic`, which every role does, so `CtrlHello::current()`
/// advertises it and a fresh Owner still receives its first
/// `ApplyServiceSetup`.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct DaemonHelloCaps {
    pub(crate) audio_only: bool,
    pub(crate) playback_output: bool,
    pub(crate) emby_session_output: bool,
    /// Whether this runtime supplies the Local output hooks, so that the Hello
    /// advertises `output-devices` (output-priority design D6). A state rather
    /// than a bool keeps this struct under the excessive-bools lint.
    pub(crate) output_devices: crate::ctrl::Capability,
}

fn ctrl_client_capabilities(
    line: &str,
    control_credential: Option<&str>,
) -> Option<HelloClassification> {
    match decode_ctrl_cmd(line) {
        Ok(CtrlCmd::Hello(info)) => {
            if !hello_credentials_valid(&info, control_credential) {
                return None;
            }
            let role = connection_role_from_hello(&info)?;
            Some(HelloClassification {
                abs_progress: info.supports(CTRL_CAP_ABS_PROGRESS),
                abs_book_progress: info.supports(CTRL_CAP_ABS_BOOK_PROGRESS),
                capabilities: crate::ctrl::PeerHelloCapabilities {
                    owner_queue_source_update: info.supports(CTRL_CAP_OWNER_QUEUE_SOURCE_UPDATE),
                    playback_output: info.supports(CTRL_CAP_PLAYBACK_OUTPUT),
                    emby_session_output: info.supports(CTRL_CAP_EMBY_SESSION_OUTPUT),
                    window_video_route: crate::ctrl::Capability::of(
                        info.supports(CTRL_CAP_WINDOW_VIDEO_ROUTE),
                    ),
                    named_queues: crate::ctrl::NamedQueues::of(
                        info.supports(CTRL_CAP_NAMED_QUEUES),
                    ),
                    pinned_window: crate::ctrl::PinnedWindow::of(
                        info.supports(CTRL_CAP_PINNED_WINDOW),
                    ),
                    single_gui_window: crate::ctrl::Capability::of(
                        info.supports(CTRL_CAP_SINGLE_GUI_WINDOW),
                    ),
                    output_devices: crate::ctrl::Capability::of(
                        info.supports(CTRL_CAP_OUTPUT_DEVICES),
                    ),
                    queue_transport: crate::ctrl::QueueTransport {
                        abs_episode: info.supports(CTRL_CAP_ABS_QUEUE),
                        abs_book: info.supports(CTRL_CAP_ABS_BOOK_QUEUE),
                        twitch: info.supports(CTRL_CAP_TWITCH_QUEUE),
                        subsonic: crate::ctrl::SubsonicQueueTransport::of(
                            info.supports(CTRL_CAP_SUBSONIC_QUEUE),
                        ),
                    },
                },
                role,
                swap_token: info.swap_token,
                activation_token: info.activation_token,
            })
        }
        Ok(_) => {
            tracing::warn!(name: "daemon.ctrl_client.hello_missing", target: "daemon", "ctrl client rejected: missing protocol hello");
            None
        }
        Err(e) => {
            tracing::warn!(name: "daemon.ctrl_client_hello.invalid", target: "daemon", error = %e, "invalid ctrl protocol hello");
            None
        }
    }
}

/// Validates a decoded hello's peer identity and, when a Control credential
/// is required, that credential — logging the specific rejection.
fn hello_credentials_valid(info: &CtrlHello, control_credential: Option<&str>) -> bool {
    if let Err(e) = info.validate_peer() {
        tracing::warn!(name: "daemon.ctrl_client.peer_validation_failed", target: "daemon", error = %e, "ctrl client rejected");
        return false;
    }
    match control_credential {
        None => true,
        Some(control_credential) => control_credential_is_valid(info, control_credential),
    }
}

/// The connection role a Hello advertises; a Hello claiming both admin
/// capabilities is rejected (tray-pin-swap design D7).
fn connection_role_from_hello(info: &CtrlHello) -> Option<CtrlConnectionRole> {
    let service_setup_admin = info.supports(CTRL_CAP_SERVICE_SETUP_ADMIN);
    let owner_action = info.supports(CTRL_CAP_OWNER_ACTION);
    if service_setup_admin && owner_action {
        tracing::warn!(name: "daemon.ctrl_client.hello_conflicting_admin_roles", target: "daemon", "ctrl client rejected: hello advertises both admin capabilities");
        return None;
    }
    Some(if service_setup_admin {
        CtrlConnectionRole::ServiceSetupAdmin
    } else if owner_action {
        CtrlConnectionRole::OwnerAction
    } else {
        CtrlConnectionRole::Client
    })
}

fn control_credential_is_valid(info: &CtrlHello, control_credential: &str) -> bool {
    if info.control_token.is_none() {
        tracing::warn!(name: "daemon.ctrl_client.control_credential_missing", target: "daemon", "ctrl client rejected: missing Control credential");
        return false;
    }
    if let Err(e) = info.validate_control_credential(control_credential) {
        tracing::warn!(name: "daemon.ctrl_client.control_credential_invalid", target: "daemon", error = %e, "ctrl client rejected");
        return false;
    }
    true
}

/// What `send_admission_refusal` decided about one Hello.
enum AdmissionOutcome {
    /// The connection proceeds as a normal (or admin-role) connection.
    Admitted,
    /// The refusal event was sent; the connection ends.
    Refused,
    /// Admitted as the Pin swap's replacement Client: the pending one-shot
    /// token was consumed (design D4). The caller reports the attach to the
    /// loop, which completes the swap.
    AdmittedOpen(String),
}

fn send_admission_refusal(
    clients: &crate::ctrl::CtrlClients,
    role: DaemonRole,
    transport: CtrlTransport,
    stay_alive: bool,
    hello: &HelloClassification,
    ev_tx: &crate::ctrl::CtrlSender,
) -> AdmissionOutcome {
    let admin_connection = hello.role != CtrlConnectionRole::Client;
    if role == DaemonRole::Local && clients.shutting_down {
        crate::send_to(
            ev_tx,
            &CtrlEvent::Disconnected {
                reason: mbv_ctrl::DisconnectReason::OwnerShuttingDown,
            },
        );
        return AdmissionOutcome::Refused;
    }
    // One GUI window per Owner (design D16): a second GUI Client's Hello is
    // refused, and the attached window comes forward with the token this
    // launch carried. This covers two launches that raced past the launch
    // check (design D17), so it comes before the exclusive-owner rule that
    // would otherwise refuse the second window with no focus request.
    if transport == CtrlTransport::Local
        && hello.role == CtrlConnectionRole::Client
        && hello.capabilities.single_gui_window.is_supported()
        && clients.focus_gui_window(hello.activation_token.clone(), false)
    {
        crate::send_to(
            ev_tx,
            &CtrlEvent::Disconnected {
                reason: mbv_ctrl::DisconnectReason::GuiWindowAlreadyOpen,
            },
        );
        return AdmissionOutcome::Refused;
    }
    // A Hello carrying the pending one-shot token is the replacement Client
    // the Owner itself started for a Pin swap (design D4): it is admitted
    // despite `ExclusiveOwner`, and the token is spent whatever the
    // admission outcome — a second Hello presenting it finds nothing
    // pending. Under Stay-alive on, or with no Client attached, nothing
    // refuses the replacement, but the swap still completes when it
    // attaches. The token travels only through the child's environment and
    // the local Unix socket.
    if transport == CtrlTransport::Local
        && hello.role == CtrlConnectionRole::Client
        && clients
            .pending_open()
            .take_matching(hello.swap_token.as_deref())
        && let Some(token) = hello.swap_token.as_deref()
    {
        return AdmissionOutcome::AdmittedOpen(token.to_string());
    }
    if role == DaemonRole::Local && !stay_alive && clients.has_driver() && !admin_connection {
        crate::send_to(
            ev_tx,
            &CtrlEvent::Disconnected {
                reason: mbv_ctrl::DisconnectReason::ExclusiveOwner {
                    pid: std::process::id(),
                },
            },
        );
        return AdmissionOutcome::Refused;
    }
    AdmissionOutcome::Admitted
}

/// Refuses an Owner-action Hello that arrived over TCP (spec owner-actions
/// "Over TCP"): the connection closes without a reply, like a failed
/// credential.
fn owner_action_refused_over_tcp(transport: CtrlTransport, role: CtrlConnectionRole) -> bool {
    let refused = role == CtrlConnectionRole::OwnerAction && transport == CtrlTransport::Tcp;
    if refused {
        tracing::warn!(name: "daemon.ctrl_client.owner_action_over_tcp", target: "daemon", "ctrl client rejected: owner actions are local-only");
    }
    refused
}

/// Whether a restricted-role connection may send `cmd`; `Some` is the
/// `CommandRejected` reason (design D7: each admin role allows only its own
/// command).
fn restricted_command_rejection(role: CtrlConnectionRole, cmd: &CtrlCmd) -> Option<String> {
    match role {
        CtrlConnectionRole::Client => None,
        CtrlConnectionRole::ServiceSetupAdmin
            if matches!(
                cmd,
                CtrlCmd::ApplyServiceSetup { .. } | CtrlCmd::ApplySnapclientSetup { .. }
            ) =>
        {
            // The Snapclient setup reread is a setup-admin command
            // (add-snapcast-service design D12): the same restricted
            // connection carries it, and the client-side capability gate
            // (`snapclient-host`) keeps it off daemons that cannot answer.
            None
        }
        CtrlConnectionRole::ServiceSetupAdmin => {
            Some("service-setup admin connections cannot send other commands".to_string())
        }
        // A launch's window requests ride the owner-action connection
        // (add-gui-inline-video design D17): the launch is not a Client.
        CtrlConnectionRole::OwnerAction
            if matches!(
                cmd,
                CtrlCmd::RunOwnerAction(_) | CtrlCmd::FocusGuiWindow { .. }
            ) =>
        {
            None
        }
        CtrlConnectionRole::OwnerAction => {
            Some("owner action connections cannot send other commands".to_string())
        }
    }
}

fn initial_queue_state_json(
    player_status: &Arc<Mutex<mbv_ctrl::player::PlayerStatus>>,
    shared_queue: &SharedQueueState,
    hello: &HelloClassification,
) -> Option<String> {
    let status = player_status.lock().unwrap().clone();
    let q = shared_queue.queue.lock().unwrap().clone();
    let source = shared_queue.source.lock().unwrap().clone();
    let observed_active_slot = *shared_queue.observed_active_slot.lock().unwrap();
    let lineage = *shared_queue.lineage.lock().unwrap();
    let init_event = unified_queue_state_for_peer(
        None,
        &status,
        &q,
        &source,
        lineage,
        observed_active_slot,
        shared_queue.start_slot(),
        None,
        None,
        hello.capabilities.queue_transport,
    );
    serde_json::to_string(&init_event).ok()
}

/// A Client that negotiated `playback-output` receives the owner's active
/// output on connect, before any command (cast-owner-output design D3, spec
/// "Client connects to an owner that is casting"). A peer that did not
/// negotiate `emby-session-output` receives `Local` in place of an Emby
/// Session output (emby-session-owner-output design D3). Split from the
/// connect path so that path stays under the line-count lint.
fn seed_playback_output(
    shared_queue: &SharedQueueState,
    hello: &HelloClassification,
    ev_tx: &mpsc::Sender<CtrlOutbound>,
) {
    if !hello.capabilities.playback_output {
        return;
    }
    let state = shared_queue.playback_output.lock().unwrap().clone();
    let state = crate::ctrl::output_state_for_peer(&state, hello.capabilities.emby_session_output);
    if let Ok(json) = serde_json::to_string(&CtrlEvent::PlaybackOutput(state)) {
        let _ = ev_tx.send(CtrlOutbound::Event(json));
    }
}

/// A Client that negotiated `named-queues` receives the Owner's Named-queue
/// list on connect, before any command (gui-named-queues design D3, "sent on
/// attach"). The list is the one the Owner deposited in `SharedQueueState` at
/// startup and at every change, so the accept thread needs no access to the
/// Owner's store. A peer without the capability receives nothing, and a
/// packaged Owner, which holds one queue and publishes no list, has nothing to
/// send.
fn seed_named_queue_list(
    shared_queue: &SharedQueueState,
    hello: &HelloClassification,
    ev_tx: &mpsc::Sender<CtrlOutbound>,
) {
    if !hello.capabilities.named_queues.is_supported() {
        return;
    }
    let Some(mut seed) = shared_queue.named_queue_list() else {
        return;
    };
    // The current queue's slots live in this shared state, not in the seed, so
    // its length is read here instead of carried over from the last publish. A
    // resting queue's length can only change through a command that publishes
    // the list, so every other entry is current.
    let current_len = shared_queue.queue.lock().unwrap().len();
    if let Some(entry) = seed
        .queues
        .iter_mut()
        .find(|entry| entry.id == seed.current)
    {
        entry.len = current_len;
    }
    if let Ok(json) = serde_json::to_string(&seed.event()) {
        let _ = ev_tx.send(CtrlOutbound::Event(json));
    }
}

/// The peer identity for the ctrl connect line (design D5): the Unix peer's
/// process id from `SO_PEERCRED`, or the TCP peer address. Read before `stream`
/// moves into the reader thread.
fn ctrl_peer_identity(stream: &SocketStream) -> String {
    match stream {
        SocketStream::Unix(stream) => {
            nix::sys::socket::getsockopt(stream, nix::sys::socket::sockopt::PeerCredentials)
                .ok()
                .map_or_else(|| "unknown".to_string(), |cred| cred.pid().to_string())
        }
        SocketStream::Tcp(stream) => stream
            .peer_addr()
            .map_or_else(|_| "unknown".to_string(), |addr| addr.to_string()),
    }
}

/// The clock the Hello read measures its one total deadline against. A test
/// injects a clock that steps past the deadline, so no test waits.
trait HelloClock {
    fn now(&self) -> Instant;
}

/// The process clock, which is the Hello read's clock outside tests.
struct SystemClock;

impl HelloClock for SystemClock {
    fn now(&self) -> Instant {
        Instant::now()
    }
}

/// What the Hello read needs from an accepted ctrl stream: a bound on the next
/// read, and the next part of the line.
trait HelloRead {
    fn bound_read(&mut self, remaining: Duration);
    fn read_part(&mut self, line: &mut String) -> std::io::Result<usize>;
}

impl HelloRead for BufReader<SocketStream> {
    fn bound_read(&mut self, remaining: Duration) {
        let _ = self.get_ref().set_read_timeout(Some(remaining));
    }

    fn read_part(&mut self, line: &mut String) -> std::io::Result<usize> {
        self.read_line(line)
    }
}

/// Reads one accepted Client's Hello line under one total deadline.
///
/// A socket's read timeout bounds a single read, so a peer that sends a byte
/// before each timeout would hold its connection slot, and the capacity it
/// takes, with no total bound. The clock bounds the whole line instead: every
/// read is given what the deadline has left, and the connection is dropped
/// once it is spent.
fn read_hello_line(reader: &mut impl HelloRead, clock: &impl HelloClock) -> Option<String> {
    let started = clock.now();
    let mut line = String::new();
    loop {
        let remaining = CTRL_HELLO_DEADLINE
            .checked_sub(clock.now().saturating_duration_since(started))
            .filter(|remaining| !remaining.is_zero());
        let Some(remaining) = remaining else {
            tracing::warn!(name: "daemon.ctrl_client.hello_deadline_passed", target: "daemon", deadline = ?CTRL_HELLO_DEADLINE, "ctrl client rejected: no protocol hello within the deadline");
            return None;
        };
        reader.bound_read(remaining);
        match reader.read_part(&mut line) {
            Ok(0) => return None,
            Ok(_) if line.ends_with('\n') => return Some(line),
            Ok(_) => {}
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
            Err(_) => return None,
        }
    }
}

/// One accepted ctrl stream. `slot` is the connection slot it holds while its
/// session runs, or `None` when its listener has no connection limit.
pub(crate) struct AcceptedCtrl {
    pub(crate) stream: SocketStream,
    pub(crate) transport: CtrlTransport,
    pub(crate) slot: Option<ConnectionSlot>,
}

struct CtrlClientSession {
    stream: SocketStream,
    slot: Option<ConnectionSlot>,
    transport: CtrlTransport,
    merged_tx: mpsc::Sender<DaemonEvent>,
    ctrl_clients: ClientRegistry,
    control_credential: Option<String>,
    player_status: Arc<Mutex<mbv_ctrl::player::PlayerStatus>>,
    shared_queue: SharedQueueState,
    role: DaemonRole,
    owner_settings: OwnerSettingsReader,
}

fn log_ctrl_client_connected(client_id: u64, peer: &str) {
    tracing::info!(
        name: "ctrl.client.connected",
        target: "ctrl",
        client = %client_id,
        peer = %peer,
        "ctrl client connected"
    );
}

impl CtrlClientSession {
    fn run(self, peer: &str, ev_tx: mpsc::Sender<CtrlOutbound>) {
        // `slot` holds the connection slot until the session ends.
        let Self {
            stream,
            slot,
            transport,
            merged_tx,
            ctrl_clients,
            control_credential,
            player_status,
            shared_queue,
            role,
            owner_settings,
        } = self;
        let mut reader = BufReader::new(stream);
        let Some(hello_line) = read_hello_line(&mut reader, &SystemClock) else {
            return;
        };
        // Admitted Clients may be idle indefinitely.
        let _ = reader.get_ref().set_read_timeout(None);
        let Some(hello) =
            ctrl_client_capabilities(hello_line.trim(), control_credential.as_deref())
        else {
            return;
        };
        if owner_action_refused_over_tcp(transport, hello.role) {
            return;
        }
        let stay_alive = role != DaemonRole::Local || (owner_settings)().stay_alive;
        let initial_state = initial_queue_state_json(&player_status, &shared_queue, &hello);

        let mut clients = ctrl_clients.lock().unwrap();
        match send_admission_refusal(&clients, role, transport, stay_alive, &hello, &ev_tx) {
            AdmissionOutcome::Refused => return,
            AdmissionOutcome::AdmittedOpen(token) => {
                let _ = merged_tx.send(DaemonEvent::OpenAdmitted { token });
            }
            AdmissionOutcome::Admitted => {}
        }
        if let Some(initial_state) = initial_state {
            let _ = ev_tx.send(CtrlOutbound::Event(initial_state));
        }
        seed_playback_output(&shared_queue, &hello, &ev_tx);
        seed_named_queue_list(&shared_queue, &hello, &ev_tx);
        // A peer that advertised `output-devices` gets this machine's state
        // once, before it can send a command (output-priority design D7). The
        // seed is not subject to the equal-state skip of a later change.
        clients.seed_output_devices(hello.capabilities.output_devices, &ev_tx);
        let reply_tx = ev_tx.clone();
        let client_id = clients.connect_with_role(
            ev_tx,
            transport,
            hello.abs_progress,
            hello.abs_book_progress,
            hello.capabilities,
            hello.role,
        );
        drop(clients);
        log_ctrl_client_connected(client_id, peer);

        for line in reader.lines() {
            let Ok(line) = line else { break };
            if line.is_empty() {
                continue;
            }
            match decode_ctrl_cmd(&line) {
                Ok(cmd) => match restricted_command_rejection(hello.role, &cmd) {
                    Some(reason) => {
                        crate::send_to(&reply_tx, &CtrlEvent::CommandRejected(reason));
                    }
                    None => {
                        let _ = merged_tx.send(DaemonEvent::Ctrl(cmd, client_id, reply_tx.clone()));
                    }
                },
                Err(e) => {
                    // A drop here is silent playback loss for the client (e.g.
                    // a wire-shape drift this peer can't parse), so surface it
                    // on both ends: the log for operators, CommandRejected for
                    // the client's toast. The error class, line, and column
                    // locate the drift. Never the serde text: it can quote a
                    // Queue credential's value (design D9).
                    let failure = CtrlParseFailure::of(&e);
                    tracing::warn!(
                        name: "daemon.ctrl_command_parse.failed",
                        target: "daemon",
                        client = %client_id,
                        bytes = line.len(),
                        error_class = %failure.class,
                        error_line = failure.line,
                        error_column = failure.column,
                        "ctrl command parse failed"
                    );
                    crate::send_to(&reply_tx, &CtrlEvent::CommandRejected(failure.reason()));
                }
            }
        }
        // Free the slot before the registry can drop this Client's sender: that
        // closes the socket, and a peer that sees the close finds the slot free.
        drop(slot);
        let _ = merged_tx.send(DaemonEvent::CtrlDisconnected(client_id));
    }
}

/// The daemon Hello this runtime advertises. Built from the runtime's
/// startup-decided capabilities and its role, so one function decides what a
/// Client can negotiate with the Owner it just found.
///
/// `named-queues` is advertised only by [`DaemonRole::Local`]: a packaged
/// `mbvd` keeps one queue and offers no create, rename, or close of its queues
/// (gui-named-queues design D3, spec `named-queues` "Named queues are
/// local-Owner only").
///
/// `queue-move-slots` needs no flag here: it is a static capability of the
/// daemon build, because both roles dispatch `UnifiedQueueMoveSlots` through
/// the same handler (gui-native-drag-and-drop design D15), so every role
/// advertises it through `CtrlHello::current()`.
fn daemon_hello(
    caps: DaemonHelloCaps,
    role: DaemonRole,
    control_credential: Option<&str>,
) -> mbv_ctrl::CtrlHello {
    let mut daemon_hello = mbv_ctrl::CtrlHello::current();
    // The Owner runs Owner actions (tray-pin-swap design D7); a Client reads
    // this capability off the server Hello to report a restart requirement
    // instead of sending `RunOwnerAction` at an Owner that cannot run it.
    daemon_hello
        .capabilities
        .push(mbv_ctrl::CTRL_CAP_OWNER_ACTION.to_string());
    if control_credential.is_none() {
        daemon_hello
            .capabilities
            .retain(|cap| cap != mbv_ctrl::CTRL_CAP_CONTROL_AUTH);
    }
    if caps.audio_only {
        daemon_hello
            .capabilities
            .push(mbv_ctrl::CTRL_CAP_AUDIO_ONLY.to_string());
    }
    // Only a runtime that supplies a Cast connector offers the playback
    // output (cast-owner-output design D2).
    if caps.playback_output {
        daemon_hello
            .capabilities
            .push(mbv_ctrl::CTRL_CAP_PLAYBACK_OUTPUT.to_string());
    }
    // Only a runtime whose hook enables the Emby Session output offers it.
    if caps.emby_session_output {
        daemon_hello
            .capabilities
            .push(mbv_ctrl::CTRL_CAP_EMBY_SESSION_OUTPUT.to_string());
    }
    // Only a runtime that supplies the Local output hooks holds this machine's
    // output devices (output-priority design D6), so only it advertises them;
    // the packaged `mbvd` has no `PipeWire` worker. It advertises the
    // capability also when its host is `None`: the host failed to start, and
    // the unreachable state travels in the event, not in the Hello.
    if caps.output_devices.is_supported() {
        daemon_hello
            .capabilities
            .push(CTRL_CAP_OUTPUT_DEVICES.to_string());
    }
    // A runtime that hosts a remote output can switch to it and hand nothing
    // off (switch-output-without-hand-off design D4). Packaged `mbvd` hosts
    // none, so it advertises neither capability.
    if caps.playback_output || caps.emby_session_output {
        daemon_hello
            .capabilities
            .push(mbv_ctrl::CTRL_CAP_OUTPUT_SWITCH.to_string());
    }
    // Only the packaged owner takes Service credentials from its queue, so only
    // it advertises the Queue credential capability (design D1 of
    // `mbvd-queue-credentials`). It is additive: no protocol-version bump.
    if role == DaemonRole::Packaged {
        daemon_hello
            .capabilities
            .push(mbv_ctrl::CTRL_CAP_QUEUE_CREDENTIALS.to_string());
    }
    // Only the Local Owner holds Named queues, and only it hosts a
    // Snapclient output (add-snapcast-service design D12): the packaged
    // `mbvd` role advertises neither. Only the Local Owner has a desktop
    // window to host the mpv core of a video run, so only it advertises the
    // window video route (add-gui-inline-video design D6), and only it keeps
    // one GUI window, so only it advertises `single-gui-window` (design D16).
    // Only it also moves an active video between that window and its own mpv
    // child, so only it advertises `window-video-handoff` (change
    // `toggle-video-in-window`, design D1): a Client that sees the capability
    // at a packaged `mbvd` knows its switch would interrupt nothing.
    if role == DaemonRole::Local {
        daemon_hello
            .capabilities
            .push(mbv_ctrl::CTRL_CAP_NAMED_QUEUES.to_string());
        daemon_hello
            .capabilities
            .push(CTRL_CAP_WINDOW_VIDEO_HANDOFF.to_string());
        daemon_hello = daemon_hello
            .with_snapclient_host()
            .with_window_video_route()
            .with_single_gui_window();
    }
    daemon_hello
}

pub(crate) fn spawn_ctrl_client(
    accepted: AcceptedCtrl,
    merged_tx: mpsc::Sender<DaemonEvent>,
    ctrl_clients: ClientRegistry,
    control_credential: Option<String>,
    player_status: Arc<Mutex<mbv_ctrl::player::PlayerStatus>>,
    shared_queue: SharedQueueState,
    caps: DaemonHelloCaps,
    role: DaemonRole,
    owner_settings: OwnerSettingsReader,
) {
    let AcceptedCtrl {
        stream,
        transport,
        slot,
    } = accepted;
    let peer = ctrl_peer_identity(&stream);
    let _ = stream.set_write_timeout(Some(CTRL_WRITE_TIMEOUT));
    let Ok(writer_stream) = stream.try_clone() else {
        return;
    };
    let (ev_tx, ev_rx) = mpsc::channel::<CtrlOutbound>();

    let daemon_hello = daemon_hello(caps, role, control_credential.as_deref());
    if let Ok(hello_json) = serde_json::to_string(&CtrlEvent::Hello(daemon_hello)) {
        let _ = ev_tx.send(CtrlOutbound::Event(hello_json));
    }

    std::thread::spawn(move || {
        let mut w = writer_stream;
        for outbound in ev_rx {
            match outbound {
                CtrlOutbound::Event(line) => {
                    if writeln!(w, "{line}").is_err() {
                        break;
                    }
                }
                CtrlOutbound::Flush(ack) => {
                    let _ = w.flush();
                    let _ = ack.send(());
                }
            }
        }
        let _ = w.shutdown();
    });
    let session = CtrlClientSession {
        stream,
        slot,
        transport,
        merged_tx,
        ctrl_clients,
        control_credential,
        player_status,
        shared_queue,
        role,
        owner_settings,
    };
    std::thread::spawn(move || session.run(&peer, ev_tx));
}

#[cfg(test)]
mod tests;
