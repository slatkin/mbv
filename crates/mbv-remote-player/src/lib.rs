//! ctrl Client for a Player owner: connection, commands, and owner-state mirror.
//!
//! `RemotePlayer` dials a `DaemonEndpoint`, sends transport commands, queue operations,
//! and guarded playback intents, and mirrors owner status and queue snapshots. Playback
//! itself lives in `mbv-player`, queue authority in `mbv-queue`, and the wire vocabulary
//! in `mbv-ctrl`; this crate only speaks for a Client attached to an owner.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use mbv_ctrl::player::{PlayerCommand, PlayerEvent, PlayerStatus};
use mbv_ctrl::{BuildInfo, CtrlCmd, CtrlCompatibility, PlaybackIntent, WireCommand};
use mbv_emby::EmbyClient;
use mbv_emby_model::EmbyItem;
use mbv_queue::QueueItem;

/// Response from a bounded shutdown request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShutdownResponse {
    /// The daemon accepted the request after persisting its queue.
    Accepted,
    /// The daemon rejected the request (e.g. TCP transport, persistence failure).
    Rejected { reason: String },
    /// The connection closed before a response arrived.
    Disconnected,
    /// The bounded wait timed out without receiving a response.
    TimedOut,
    /// The peer daemon does not advertise the lifecycle-shutdown capability.
    Unsupported,
}

#[derive(Clone, Debug)]
pub struct RemotePlayer {
    status: Arc<Mutex<PlayerStatus>>,
    subtitle_prefs: Arc<Mutex<mbv_ctrl::player::SubtitlePrefs>>,
    unified_queue: Arc<Mutex<Option<mbv_ctrl::UnifiedQueueStateData>>>,
    /// The owner's active playback output as last reported on this
    /// connection, retained from the handshake cold seed and every
    /// `CtrlEvent::PlaybackOutput` since (cast-owner-output design D3).
    /// Per-connection like every other retained state: a new connection
    /// starts `None` until its own owner reports.
    playback_output: Arc<Mutex<Option<mbv_ctrl::OutputState>>>,
    pub(crate) cmd_tx: mpsc::Sender<CtrlCmd>,
    pub(crate) disconnected: Arc<AtomicBool>,
    /// Set when the connection closed after the daemon announced a
    /// deliberate shutdown, as opposed to closing with no warning.
    pub(crate) shutdown_announced: Arc<AtomicBool>,
    pub(crate) ctrl_compatibility: CtrlCompatibility,
    /// The Owner's identity from its hello, kept for the Settings version rows
    /// (`owner_build()`). Per-connection, like `ctrl_compatibility`.
    pub(crate) owner_build: BuildInfo,
    /// A kept clone of the control socket, used only by `disconnect()`
    /// (#233) to shut the connection down on demand rather than relying
    /// on `Drop` -- which only closes this clone's own fd duplicate, not
    /// the reader/writer threads' separate duplicates of the same
    /// underlying socket. `Arc<Mutex<..>>` so every `RemotePlayer` clone
    /// shares one handle and `disconnect()` is safe to call from any of
    /// them; `Option` so a second call is a no-op instead of a double
    /// shutdown.
    pub(crate) control_stream: Arc<Mutex<Option<SocketStream>>>,
    pub(crate) next_playback_id: Arc<std::sync::atomic::AtomicU64>,
    pub(crate) next_queue_op_id: Arc<std::sync::atomic::AtomicU64>,
    pub(crate) pending_playback: Arc<Mutex<HashMap<u64, PlaybackIntent>>>,
    /// Completer for a pending shutdown request.
    pub(crate) shutdown_request_tx: Arc<Mutex<Option<mpsc::Sender<ShutdownResponse>>>>,
}

pub(crate) mod connect;
mod error;
mod named_queue;
mod queue_op;
mod share;
mod window_video;
#[doc(inline)]
pub use error::RemotePlayerError;

mod stub;

#[cfg(test)]
mod tests;

#[doc(inline)]
pub use queue_op::QueueOp;

#[doc(inline)]
pub use connect::run_local_owner_action;
#[doc(inline)]
pub use connect::signal_local_daemon_service_setup;
#[doc(inline)]
pub use connect::signal_local_snapclient_setup;
#[doc(inline)]
pub use connect::{DaemonEndpoint, resolve_library_route};
#[doc(inline)]
pub use connect::{FocusGuiWindowOutcome, focus_local_gui_window};
#[cfg(any(test, feature = "test"))]
#[doc(inline)]
pub use connect::{connect_stub_daemon_pair, connect_stub_daemon_pair_with_sink};
pub(crate) use mbv_net::stream::SocketStream;

/// What one Client connection claims in its Hello beyond the standard Client
/// capabilities (gui-named-queues design D7). The Client kind that makes a
/// claim decides the value, so this crate holds no global Client state.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ClientHelloClaims {
    /// The one-shot token a Client the Owner itself started for a window launch
    /// (`Open`, or the Tray's Pin with no GUI window) carries. `None` for every
    /// Client the user started.
    pub swap_token: Option<String>,
    /// Advertise `named-queues`: this Client reads the local Owner's Named
    /// queues and shows one of them at a time (gui-named-queues design D3,
    /// D7). Only the GUI Client's link to the local Owner claims it; the TUI
    /// Client shows the current queue by its connection rule and never does.
    pub named_queues: bool,
    /// The window claims this Client's Hello carries (add-gui-pin-window D12,
    /// add-gui-inline-video D6, D7).
    pub window: WindowClaims,
    /// Advertise `output-devices`: this Client shows this machine's output
    /// devices and moves mbv's streams between them (output-priority D6, D9).
    /// Only a Client's link to the local Owner claims it, so another machine's
    /// Owner never sends its own sinks as this machine's.
    pub output_devices: bool,
    /// The GUI window this Client claims: the TUI Client claims none, and only
    /// the GUI Client's link to the local Owner claims `single-gui-window`
    /// (add-gui-inline-video D16).
    pub gui_window: GuiWindowClaim,
}

/// The window claims a Client's Hello carries (`add-gui-pin-window` D12,
/// `add-gui-inline-video` D6, D7).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct WindowClaims {
    /// Advertise `pinned-window`: this Client owns a pinned window the Owner
    /// can show or hide. Only the Client role's Hello carries it; a
    /// restricted-role hello stays plain.
    pub pinned: bool,
    /// Advertise `window-video-route`: this Client's window can host the mpv
    /// core of a video playback run. Only the GUI Client's link to the local
    /// Owner claims it; the TUI never does, so the Owner keeps spawning its own
    /// mpv child there.
    pub video_route: bool,
}

/// The window a Client's hello claims (`add-gui-inline-video` D16, D17).
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub enum GuiWindowClaim {
    /// The Client has no GUI window to claim: the TUI Client, a link to a peer
    /// that is not this machine's Owner, and every restricted role.
    #[default]
    None,
    /// The Client *is* the one GUI window: its hello advertises
    /// `single-gui-window`, so the Owner refuses a second one over it and
    /// forwards a launch's focus request here. The token is the launch's
    /// `XDG_ACTIVATION_TOKEN`, presented so the Owner hands it to the window it
    /// brings forward — this one, or the attached one a refused second hello
    /// aimed at (`None` for a launch with no token).
    Single(Option<String>),
}

/// An event a `RemotePlayer` hands to the emitter of
/// [`RemotePlayer::connect_endpoint_with_sink`].
#[derive(Debug)]
pub enum RemoteEvent {
    /// An Owner event, in the order the reader path read it.
    Player(PlayerEvent),
    /// The stored status changed on a status update. Read
    /// [`RemotePlayer::status_snapshot`] for the values.
    StatusUpdated,
}

impl RemotePlayer {
    /// Connect to `endpoint` as a control Client, advertising `claims` in the
    /// Client Hello. The GUI Client claims `named-queues` and
    /// `pinned-window` on its link to the local Owner.
    pub fn connect_endpoint(
        endpoint: &DaemonEndpoint,
        claims: &ClientHelloClaims,
    ) -> Result<(Self, mpsc::Receiver<PlayerEvent>), RemotePlayerError> {
        connect::connect_endpoint(endpoint, claims)
    }

    /// Connect to `endpoint` as a control Client, like
    /// [`RemotePlayer::connect_endpoint`], but deliver every event to `emit`
    /// instead of a channel. `emit` runs on the reader thread and must not
    /// block; it returns false once its consumer has gone.
    pub fn connect_endpoint_with_sink(
        endpoint: &DaemonEndpoint,
        claims: &ClientHelloClaims,
        emit: impl Fn(RemoteEvent) -> bool + Send + 'static,
    ) -> Result<Self, RemotePlayerError> {
        connect::connect_endpoint_with_sink(endpoint, claims, emit)
    }

    /// Connect to `endpoint` as a playback follower: the link a process opens
    /// to follow this Player owner's playback, sending transport commands and
    /// reading status and queue state (`owner-publishes-remote-mpris` design
    /// D9). The hello claims `playback-follower`, so the Owner holds no Client
    /// place for this connection, and it claims no window.
    pub fn connect_follower(
        endpoint: &DaemonEndpoint,
    ) -> Result<(Self, mpsc::Receiver<PlayerEvent>), RemotePlayerError> {
        connect::connect_follower(endpoint)
    }

    #[must_use]
    pub fn is_disconnected(&self) -> bool {
        self.disconnected.load(Ordering::SeqCst)
    }

    /// Whether the connection closed after the daemon announced a deliberate
    /// shutdown, as opposed to closing with no warning. Only meaningful once
    /// `is_disconnected()` is true.
    #[must_use]
    pub fn is_shutdown_announced(&self) -> bool {
        self.shutdown_announced.load(Ordering::SeqCst)
    }

    /// Test-support seam: force the disconnect flag for stubs that must
    /// present a disconnected remote without a live daemon connection.
    #[cfg(any(test, feature = "test"))]
    pub fn set_disconnected_for_test(&self, value: bool) {
        self.disconnected.store(value, Ordering::SeqCst);
    }

    #[must_use]
    pub fn send_ctrl_cmd(&self, cmd: CtrlCmd) -> bool {
        !self.is_disconnected() && self.cmd_tx.send(cmd).is_ok()
    }

    /// Bounded lifecycle shutdown request.
    ///
    /// Sends `RequestShutdown` and waits for the daemon's response with a
    /// bounded timeout. Returns `Accepted` only when the daemon has durably
    /// persisted its queue and acknowledged the request; enqueue success
    /// alone is never returned as `Accepted`.
    ///
    /// # Panics
    ///
    /// Panics if the `shutdown_request_tx` mutex is poisoned: a previous owner
    /// panicked while holding it. The early `Unsupported` return takes no lock.
    #[must_use]
    pub fn request_shutdown(&self, timeout: Duration) -> ShutdownResponse {
        if !self.supports_lifecycle_shutdown() {
            return ShutdownResponse::Unsupported;
        }

        let (response_tx, response_rx) = mpsc::channel();

        // Register the completer before sending the command so the reader
        // thread can resolve it immediately when the response arrives.
        {
            let mut guard = self.shutdown_request_tx.lock().unwrap();
            if guard.is_some() {
                // Another request is already in flight; reject immediately.
                return ShutdownResponse::Rejected {
                    reason: "shutdown request already in flight".to_string(),
                };
            }
            *guard = Some(response_tx);
        };

        // Send the request.
        if self.cmd_tx.send(CtrlCmd::RequestShutdown).is_err() {
            // Channel closed; daemon is disconnected.
            let mut guard = self.shutdown_request_tx.lock().unwrap();
            *guard = None;
            return ShutdownResponse::Disconnected;
        }

        // Wait for the response with the bounded timeout.
        match response_rx.recv_timeout(timeout) {
            Ok(response) => response,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                let mut guard = self.shutdown_request_tx.lock().unwrap();
                *guard = None;
                ShutdownResponse::TimedOut
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                // Reader thread dropped the sender (disconnect).
                let mut guard = self.shutdown_request_tx.lock().unwrap();
                *guard = None;
                ShutdownResponse::Disconnected
            }
        }
    }

    /// Send a guarded playback intent through its dedicated protocol
    /// envelope. There is deliberately no conversion to `PlayerCmd` here:
    /// callers that need lifecycle correlation must use this boundary.
    ///
    /// # Panics
    ///
    /// Panics if the `pending_playback` mutex is poisoned: a previous owner
    /// panicked while holding it.
    #[must_use]
    pub fn send_playback_intent(&self, intent: PlaybackIntent) -> bool {
        let request_id = intent.request_id;
        let generation = intent.generation;
        self.pending_playback
            .lock()
            .unwrap()
            .insert(request_id, intent.clone());
        if self.cmd_tx.send(CtrlCmd::PlaybackIntent(intent)).is_ok() {
            tracing::info!(
                name: "ctrl.intent.sent",
                target: "ctrl",
                request = request_id,
                generation = generation,
                "playback intent sent"
            );
            true
        } else {
            self.pending_playback.lock().unwrap().remove(&request_id);
            tracing::warn!(
                name: "ctrl.intent.send_failed",
                target: "ctrl",
                { request = request_id, generation = generation },
                "playback intent dropped: the ctrl channel is closed"
            );
            false
        }
    }

    #[must_use]
    pub fn new_playback_intent(&self, action: mbv_ctrl::PlaybackIntentAction) -> PlaybackIntent {
        let id = self.next_playback_id.fetch_add(1, Ordering::Relaxed);
        PlaybackIntent {
            request_id: id,
            generation: id,
            action,
        }
    }

    /// Dispatch a transport command (mpris/tray) to whichever protocol
    /// path it belongs on: `Step` becomes a guarded playback intent,
    /// everything else goes over the legacy command channel.
    pub fn send_transport(&self, transport: mbv_ctrl::TransportCommand) {
        match transport {
            mbv_ctrl::TransportCommand::Step(direction) => {
                let action = match direction {
                    mbv_ctrl::Direction::Next => mbv_ctrl::PlaybackIntentAction::Next,
                    mbv_ctrl::Direction::Previous => mbv_ctrl::PlaybackIntentAction::Previous,
                };
                let _ = self.send_playback_intent(self.new_playback_intent(action));
            }
            mbv_ctrl::TransportCommand::Player(command) => {
                let _ = self.send_command(command);
            }
            mbv_ctrl::TransportCommand::Stop => {
                // The uncorrelated wire stop: stop has no resolve/open
                // lifecycle, so it crosses as `CtrlCmd::Stop`, not as a
                // playback intent.
                let _ = self.send_ctrl_cmd(mbv_ctrl::CtrlCmd::Stop);
            }
            // Owner actions are resolved by the Owner in-process (tray
            // tray-pin-swap task 3.5); a RemotePlayer transport has no ctrl
            // path for them yet.
            mbv_ctrl::TransportCommand::OwnerAction(_) => {
                tracing::debug!(name: "remote.transport_owner_action.ignored", target: "remote", "ignoring owner-action transport command");
            }
            // The pinned panel belongs to the local Owner process, which
            // runs the request itself; a remote transport carries none.
            mbv_ctrl::TransportCommand::TogglePanel => {
                tracing::debug!(name: "remote.transport_toggle_panel.ignored", target: "remote", "ignoring pinned-panel toggle transport command");
            }
            // This machine's Snapclient belongs to the local Owner process,
            // which runs the toggle itself; a remote transport carries none.
            mbv_ctrl::TransportCommand::ToggleSnapclient => {
                tracing::debug!(name: "remote.transport_toggle_snapclient.ignored", target: "remote", "ignoring Snapclient toggle transport command");
            }
        }
    }

    #[must_use]
    pub fn send_command(&self, cmd: PlayerCommand) -> bool {
        let wire_cmd = match cmd {
            // Queue mutation has no legacy wire form; it crosses ctrl
            // exclusively as `CtrlCmd::UnifiedQueue*`. Callers use the unified
            // path (`RemotePlayer::send_queue_op`, `PlayerProxy::submit_queue_slots`).
            PlayerCommand::QueueAppend { .. }
            | PlayerCommand::QueueRemove(_)
            | PlayerCommand::QueueMove(..)
            | PlayerCommand::QueueReorder(_) => {
                tracing::warn!(name: "remote.command_send.refused", target: "remote", "queue mutation not sendable over legacy ctrl; use a unified queue command");
                return false;
            }
            cmd => match WireCommand::try_from_player_command(cmd) {
                Ok(wire) => wire,
                Err(refused) => {
                    tracing::warn!(name: "remote.command_send.refused", target: "remote", reason = ?refused, "command has no ctrl wire form; refused without delivery");
                    return false;
                }
            },
        };
        let sent = self.cmd_tx.send(CtrlCmd::PlayerCmd(wire_cmd)).is_ok();
        if !sent {
            tracing::warn!(
                name: "ctrl.command_send.failed",
                target: "ctrl",
                "player command dropped: the ctrl channel is closed"
            );
        }
        sent
    }

    #[must_use]
    pub fn play(
        &self,
        item: &EmbyItem,
        source: mbv_queue::QueueSource,
        _client: Arc<EmbyClient>,
        _initial_volume: u8,
    ) -> bool {
        let queue_item = QueueItem::Emby(Box::new(item.clone()));
        self.send_ctrl_cmd(CtrlCmd::unified_queue_replace(
            vec![mbv_ctrl::UnifiedQueueSlot {
                slot_id: 1,
                item: queue_item,
            }],
            Some(0),
            source,
        ))
    }

    #[must_use]
    pub fn play_queue(
        &self,
        items: Vec<EmbyItem>,
        start_idx: usize,
        source: mbv_queue::QueueSource,
        _client: Arc<EmbyClient>,
        _initial_volume: u8,
    ) -> bool {
        let slots: Vec<_> = items
            .into_iter()
            .enumerate()
            .map(|(index, item)| mbv_ctrl::UnifiedQueueSlot {
                slot_id: (index + 1) as u64,
                item: QueueItem::Emby(Box::new(item)),
            })
            .collect();
        self.send_ctrl_cmd(CtrlCmd::unified_queue_replace(
            slots,
            Some(start_idx),
            source,
        ))
    }

    pub fn stop(&self) {
        let _ = self
            .send_playback_intent(self.new_playback_intent(mbv_ctrl::PlaybackIntentAction::Stop));
    }

    /// Send the guarded `Stop` and wait, bounded, for the owner's
    /// correlated reply (queue-handoff-and-take review P1, row 8.1): a
    /// caller that tears this connection down right after needs the reply
    /// as the delivery proof — a `Stop` still queued on the writer thread
    /// loses the race against the socket shutdown. The wait is best-effort:
    /// past the bound, or on a connection lost mid-wait, the caller's
    /// teardown proceeds the same way.
    ///
    /// # Panics
    ///
    /// Panics if the `pending_playback` mutex is poisoned: a previous owner
    /// panicked while holding it.
    pub fn stop_and_await_ack(&self, bound: Duration) {
        let intent = self.new_playback_intent(mbv_ctrl::PlaybackIntentAction::Stop);
        let request_id = intent.request_id;
        if self.send_playback_intent(intent) {
            let _ = self.await_playback_intent(request_id, bound);
        }
    }

    /// Bounded wait until the owner answered the playback intent
    /// `request_id` — the reader thread drops the pending entry when the
    /// correlated `PlaybackIntent` reply arrives, which proves the writer
    /// thread delivered the command and the owner read it. The delivery
    /// proof a caller needs before it tears the connection down: a `Stop`
    /// enqueued just before `disconnect` is otherwise only a queued write,
    /// and the shutdown can eat it (queue-handoff-and-take review P1,
    /// row 8.1). `false` on timeout or a connection already lost.
    ///
    /// # Panics
    ///
    /// Panics if the `pending_playback` mutex is poisoned: a previous owner
    /// panicked while holding it.
    #[must_use]
    pub fn await_playback_intent(&self, request_id: u64, bound: Duration) -> bool {
        let deadline = Instant::now() + bound;
        while !self.is_disconnected() {
            if !self
                .pending_playback
                .lock()
                .unwrap()
                .contains_key(&request_id)
            {
                return true;
            }
            if Instant::now() >= deadline {
                return false;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        false
    }

    /// Actively tears down the control-socket connection (#233): shuts
    /// down the shared underlying socket so the reader thread's blocking
    /// `read()` (inside `reader.lines()` in `connect_endpoint`) observes
    /// EOF/an error and exits, instead of leaking forever the way it did
    /// when the only teardown was an implicit `Drop` of one fd duplicate.
    /// Idempotent: the stored handle is taken out on first use, so a
    /// second call is a no-op rather than a double `shutdown()`.
    ///
    /// # Panics
    ///
    /// Panics if the `control_stream` mutex is poisoned: a previous owner
    /// panicked while holding it.
    pub fn disconnect(&self) {
        if let Some(stream) = self.control_stream.lock().unwrap().take()
            && let Err(e) = stream.shutdown()
        {
            tracing::warn!(name: "remote.control_socket_shutdown.failed", target: "remote", error = %e, "control-socket shutdown failed");
        }
    }

    #[cfg(any(test, feature = "test"))]
    pub fn set_ctrl_compatibility_for_test(&mut self, compatibility: CtrlCompatibility) {
        self.ctrl_compatibility = compatibility;
    }

    /// The Owner's application version, build identity, and wire identity as
    /// its hello reported them on this connection.
    #[must_use]
    pub fn owner_build(&self) -> &BuildInfo {
        &self.owner_build
    }

    #[cfg(any(test, feature = "test"))]
    pub fn set_owner_build_for_test(&mut self, owner: BuildInfo) {
        self.owner_build = owner;
    }

    /// Whether the Owner advertised `capability` at the handshake. Every
    /// per-feature and per-Service answer is this one lookup in the negotiated
    /// list (#1114).
    #[must_use]
    pub fn supports(&self, capability: &str) -> bool {
        self.ctrl_compatibility.supports(capability)
    }

    /// Whether the Owner transports an item of `kind`: the negotiated ctrl
    /// transport for that Service, which is part of Owner admission
    /// (`CONTEXT.md`). A false answer means the Owner predates the capability:
    /// the Client sends it no item of that kind.
    #[must_use]
    pub fn admits_service(&self, kind: mbv_queue::ServiceKind) -> bool {
        self.ctrl_compatibility.admits_service(kind)
    }

    #[must_use]
    pub fn supports_queue_append(&self) -> bool {
        self.ctrl_compatibility.supports_queue_append()
    }

    #[must_use]
    pub fn supports_lifecycle_shutdown(&self) -> bool {
        self.supports(mbv_ctrl::CTRL_CAP_LIFECYCLE_SHUTDOWN)
    }

    #[must_use]
    pub fn supports_audio_only(&self) -> bool {
        self.supports(mbv_ctrl::CTRL_CAP_AUDIO_ONLY)
    }

    #[must_use]
    pub fn supports_owner_queue_source_update(&self) -> bool {
        self.supports(mbv_ctrl::CTRL_CAP_OWNER_QUEUE_SOURCE_UPDATE)
    }

    #[must_use]
    pub fn supports_answered_queue_ops(&self) -> bool {
        self.supports(mbv_ctrl::CTRL_CAP_ANSWERED_QUEUE_OPS)
    }

    #[must_use]
    pub fn supports_queue_shuffle(&self) -> bool {
        self.supports(mbv_ctrl::CTRL_CAP_QUEUE_SHUFFLE)
    }

    /// The owner accepts `CtrlCmd::UnifiedQueueMoveSlots`, the one-command
    /// move of several slot runs (gui-native-drag-and-drop design D15). A
    /// false answer sends a single-slot move as `MoveSlot` and refuses a
    /// group move instead.
    #[must_use]
    pub fn supports_queue_move_slots(&self) -> bool {
        self.supports(mbv_ctrl::CTRL_CAP_QUEUE_MOVE_SLOTS)
    }

    /// The owner honors the optional `start_position_secs` field on a
    /// whole-queue replacement (queue-handoff-and-take design D4).
    #[must_use]
    pub fn supports_queue_replace_start_position(&self) -> bool {
        self.supports(mbv_ctrl::CTRL_CAP_QUEUE_REPLACE_START_POSITION)
    }

    #[must_use]
    pub fn supports_playback_output(&self) -> bool {
        self.supports(mbv_ctrl::CTRL_CAP_PLAYBACK_OUTPUT)
    }

    #[must_use]
    pub fn supports_emby_session_output(&self) -> bool {
        self.supports(mbv_ctrl::CTRL_CAP_EMBY_SESSION_OUTPUT)
    }

    /// The owner accepts `CtrlCmd::SwitchPlaybackOutput`, which changes the
    /// playback output without handing playback off to it
    /// (switch-output-without-hand-off design D6).
    #[must_use]
    pub fn supports_output_switch(&self) -> bool {
        self.supports(mbv_ctrl::CTRL_CAP_OUTPUT_SWITCH)
    }

    /// The owner takes Queue credentials on a whole-queue replacement or an
    /// append (design D1 of `mbvd-queue-credentials`). Only packaged `mbvd`
    /// advertises it, so the Client attaches credentials only here.
    #[must_use]
    pub fn supports_queue_credentials(&self) -> bool {
        self.supports(mbv_ctrl::CTRL_CAP_QUEUE_CREDENTIALS)
    }

    /// Snapshot of the owner-reported playback state. Locks internally and
    /// returns an owned value; callers never touch the shared mutex.
    ///
    /// # Panics
    ///
    /// Panics if the `status` mutex is poisoned: a previous owner panicked
    /// while holding it.
    #[must_use]
    pub fn status_snapshot(&self) -> PlayerStatus {
        self.status.lock().unwrap().clone()
    }

    /// Replace the whole owner-reported playback state (used when an owner
    /// event carries a fresh full status).
    ///
    /// # Panics
    ///
    /// Panics if the `status` mutex is poisoned: a previous owner panicked
    /// while holding it.
    pub fn set_status(&self, status: PlayerStatus) {
        *self.status.lock().unwrap() = status;
    }

    /// In-place update of the owner-reported playback state.
    ///
    /// # Panics
    ///
    /// Panics if the `status` mutex is poisoned: a previous owner panicked
    /// while holding it.
    pub fn update_status(&self, apply: impl FnOnce(&mut PlayerStatus)) {
        apply(&mut self.status.lock().unwrap());
    }

    /// Snapshot of the negotiated subtitle/audio preferences. Locks
    /// internally and returns an owned value.
    ///
    /// # Panics
    ///
    /// Panics if the `subtitle_prefs` mutex is poisoned: a previous owner
    /// panicked while holding it.
    #[must_use]
    pub fn subtitle_prefs_snapshot(&self) -> mbv_ctrl::player::SubtitlePrefs {
        self.subtitle_prefs.lock().unwrap().clone()
    }

    /// Replace the stored subtitle/audio preferences (client-side sync path;
    /// the owner learns of the change through the next preference command).
    ///
    /// # Panics
    ///
    /// Panics if the `subtitle_prefs` mutex is poisoned: a previous owner
    /// panicked while holding it.
    pub fn set_subtitle_prefs(&self, prefs: mbv_ctrl::player::SubtitlePrefs) {
        *self.subtitle_prefs.lock().unwrap() = prefs;
    }

    /// In-place update of the stored subtitle/audio preferences.
    ///
    /// # Panics
    ///
    /// Panics if the `subtitle_prefs` mutex is poisoned: a previous owner
    /// panicked while holding it.
    pub fn update_subtitle_prefs(&self, apply: impl FnOnce(&mut mbv_ctrl::player::SubtitlePrefs)) {
        apply(&mut self.subtitle_prefs.lock().unwrap());
    }

    /// # Panics
    ///
    /// Panics if the `unified_queue` mutex is poisoned: a previous owner
    /// panicked while holding it.
    #[must_use]
    pub fn unified_queue_state(&self) -> Option<mbv_ctrl::UnifiedQueueStateData> {
        self.unified_queue.lock().unwrap().clone()
    }

    /// The item in the active slot of the queue state this connection
    /// mirrors. Clones that one item, not the queue.
    ///
    /// # Panics
    ///
    /// Panics if the `unified_queue` mutex is poisoned: a previous owner
    /// panicked while holding it.
    #[must_use]
    pub fn active_queue_item(&self) -> Option<mbv_queue::QueueItem> {
        let state = self.unified_queue.lock().unwrap();
        let state = state.as_ref()?;
        let active = state.active_slot?;
        let slot = state.slots.iter().find(|slot| slot.slot_id == active)?;
        Some(slot.item.clone())
    }

    /// The owner's active playback output as last reported on this
    /// connection, retained from the handshake cold seed and every
    /// `CtrlEvent::PlaybackOutput` since (cast-owner-output design D3).
    /// Per-connection like every other retained state: a new connection
    /// starts `None` until its own owner reports. The synchronous source
    /// for control decisions that cannot wait for the Client's event
    /// drain — launch auto-reconnect connects and connects again before
    /// any drain happens (cast-owner-output 8.2 fix).
    ///
    /// # Panics
    ///
    /// Panics if the mutex is poisoned: a previous owner panicked while
    /// holding it.
    #[must_use]
    pub fn playback_output_state(&self) -> Option<mbv_ctrl::OutputState> {
        self.playback_output.lock().unwrap().clone()
    }

    /// Test-support seam: set the retained playback output directly, for
    /// stubs that must present owner state the fake connection never
    /// delivers over ctrl.
    ///
    /// # Panics
    ///
    /// Panics if the mutex is poisoned: a previous owner panicked while
    /// holding it.
    #[cfg(any(test, feature = "test"))]
    pub fn update_playback_output_for_test(&self, state: mbv_ctrl::OutputState) {
        *self.playback_output.lock().unwrap() = Some(state);
    }

    /// Test-support seam: in-place edit of the cached unified queue state
    /// (`None` stays `None`), for stubs that must present owner state the
    /// fake connection never delivers over ctrl.
    ///
    /// # Panics
    ///
    /// Panics if the `unified_queue` mutex is poisoned: a previous owner
    /// panicked while holding it.
    #[cfg(any(test, feature = "test"))]
    pub fn update_unified_queue_state_for_test(
        &self,
        apply: impl FnOnce(&mut mbv_ctrl::UnifiedQueueStateData),
    ) {
        if let Some(state) = self.unified_queue.lock().unwrap().as_mut() {
            apply(state);
        }
    }
}
