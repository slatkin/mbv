//! Control-protocol handshake with a daemon: server hello validation, role
//! selection, client hello, and the initial state read. Split out of
//! `connect.rs` so each file stays under the size bar.

use std::io::{BufRead, BufReader, ErrorKind, Write};
use std::time::{Duration, Instant};

use mbv_ctrl::{BuildInfo, CtrlCmd, CtrlCompatibility, CtrlEvent, CtrlHello, DisconnectReason};
use mbv_net::stream::SocketStream;

// Hard wall-clock bound on the post-connect protocol handshake (hello
// exchange + initial state), independent of `endpoint::DAEMON_TCP_CONNECT_TIMEOUT`
// -- that constant only bounds the initial TCP-level connect, not the
// blocking `read_line` calls that follow it (issue #191 fix #5). A stalled
// daemon on localhost/LAN (user-configured, not a public/flaky server) is a
// rarer and more clearly-broken scenario than a slow Emby server, so this is
// tighter than `EmbyClient::AUTHENTICATE_HARD_BOUND`.
pub(super) const DAEMON_HANDSHAKE_HARD_BOUND: Duration = Duration::from_secs(5);

/// Which role a handshake plays, mirroring the daemon's
/// `CtrlConnectionRole` (`mbv-daemon/src/ctrl.rs`): a Client connects as a
/// full control peer; the two restricted roles each allow only their own
/// command (`ApplyServiceSetup` / `RunOwnerAction`) and are never counted as
/// a Client by the Owner (tray-pin-swap design D7); a Follower follows the
/// Owner's playback with transport commands only and holds no Client place
/// (`owner-publishes-remote-mpris` design D9).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum HandshakeRole {
    Client,
    ServiceSetupAdmin,
    OwnerAction,
    Follower,
}

impl HandshakeRole {
    /// Whether this role's Hello claims `playback-output`, so the Owner seeds
    /// the connection with its output right after the initial state.
    pub(super) fn claims_playback_output(self) -> bool {
        self == Self::Client
    }
}

/// Test-only entry point to the handshake, on `stream`. Production goes
/// through `connect_endpoint`, which runs [`perform_handshake_with_role`]
/// on a worker thread bounded by `DAEMON_HANDSHAKE_HARD_BOUND` (issue #191
/// fix #5).
#[cfg(test)]
pub(super) fn perform_handshake<F>(
    stream: SocketStream,
    load_control_token: F,
) -> Result<Handshaken, crate::RemotePlayerError>
where
    F: FnOnce() -> Result<String, crate::RemotePlayerError>,
{
    perform_handshake_with_role(
        stream,
        load_control_token,
        HandshakeRole::Client,
        &crate::ClientHelloClaims::default(),
    )
}

pub(super) fn perform_service_setup_admin_handshake<F>(
    stream: SocketStream,
    load_control_token: F,
) -> Result<Handshaken, crate::RemotePlayerError>
where
    F: FnOnce() -> Result<String, crate::RemotePlayerError>,
{
    perform_handshake_with_role(
        stream,
        load_control_token,
        HandshakeRole::ServiceSetupAdmin,
        &crate::ClientHelloClaims::default(),
    )
}

/// A completed handshake: the reader positioned after the initial state, the
/// initial state event, the negotiated compatibility, and the Owner's
/// identity from its hello (kept for Settings, `RemotePlayer::owner_build`).
pub(super) type Handshaken = (
    BufReader<SocketStream>,
    CtrlEvent,
    CtrlCompatibility,
    BuildInfo,
);

/// The server hello, once validated: the negotiated compatibility and the
/// Owner's identity.
pub(super) struct ServerHello {
    pub(super) compatibility: CtrlCompatibility,
    pub(super) owner_build: BuildInfo,
}

pub(super) fn perform_handshake_with_role<F>(
    stream: SocketStream,
    load_control_token: F,
    role: HandshakeRole,
    claims: &crate::ClientHelloClaims,
) -> Result<Handshaken, crate::RemotePlayerError>
where
    F: FnOnce() -> Result<String, crate::RemotePlayerError>,
{
    let mut reader = BufReader::new(stream);
    let ServerHello {
        compatibility: ctrl_compatibility,
        owner_build,
    } = read_server_hello(&mut reader)?;
    send_client_hello(
        &mut reader,
        &ctrl_compatibility,
        load_control_token,
        role,
        claims,
    )?;
    let state_event = read_initial_state(&mut reader)?;

    Ok((reader, state_event, ctrl_compatibility, owner_build))
}

pub(super) fn read_server_hello(
    reader: &mut BufReader<SocketStream>,
) -> Result<ServerHello, crate::RemotePlayerError> {
    let mut first_line = String::new();
    reader.read_line(&mut first_line).map_err(|e| {
        crate::RemotePlayerError::protocol(format!("failed to read daemon protocol hello: {e}"))
    })?;
    if first_line.trim().is_empty() {
        return Err(crate::RemotePlayerError::protocol(
            "daemon closed connection before protocol hello",
        ));
    }
    let hello = serde_json::from_str::<CtrlEvent>(first_line.trim_end()).map_err(|e| {
        crate::RemotePlayerError::protocol(format!("invalid daemon protocol hello: {e}"))
    })?;
    let CtrlEvent::Hello(info) = hello else {
        return Err(crate::RemotePlayerError::protocol(
            "daemon did not send protocol hello",
        ));
    };
    // The Owner's identity is a reported fact, never a refusal: `validate_peer`
    // checks the protocol version and the required capabilities, and that check
    // is the whole wire contract.
    let owner_build = info.build_info();
    info.validate_peer()?;
    let compatibility = info.compatibility()?;
    tracing::info!(name: "remote.daemon_protocol_validation.succeeded", target: "remote", protocol_version = info.protocol_version, app_version = %info.app_version, capabilities = ?info.capabilities, "daemon protocol validated");
    Ok(ServerHello {
        compatibility,
        owner_build,
    })
}

pub(super) fn send_client_hello<F>(
    reader: &mut BufReader<SocketStream>,
    compatibility: &CtrlCompatibility,
    load_control_token: F,
    role: HandshakeRole,
    claims: &crate::ClientHelloClaims,
) -> Result<(), crate::RemotePlayerError>
where
    F: FnOnce() -> Result<String, crate::RemotePlayerError>,
{
    let control_token = compatibility
        .supports(mbv_ctrl::CTRL_CAP_CONTROL_AUTH)
        .then(load_control_token)
        .transpose()?;
    // The window-launch token belongs to a Client connection only; the
    // restricted-role handshakes stay plain.
    let mut client_hello = match role {
        HandshakeRole::ServiceSetupAdmin => CtrlHello::current_service_setup_admin(control_token),
        HandshakeRole::OwnerAction => {
            CtrlHello::current_owner_action(control_token.ok_or_else(|| {
                crate::RemotePlayerError::protocol(
                    "owner-action handshake requires a Control credential",
                )
            })?)
        }
        HandshakeRole::Client | HandshakeRole::Follower => {
            let hello = match control_token {
                Some(control_token) => CtrlHello::current_control_client(control_token),
                None => CtrlHello::current(),
            };
            // A follower opens the plain Client hello — which already carries
            // the queue-transport capabilities, so every item kind arrives —
            // plus `playback-follower` (design D9 of
            // `owner-publishes-remote-mpris`). It claims no window and no
            // launch token: it has neither.
            if role == HandshakeRole::Follower {
                hello.with_playback_follower()
            } else {
                hello.with_swap_token(claims.swap_token.clone())
            }
        }
    };
    // A Client connection negotiates `playback-output` (cast-owner-output
    // design D3): the claim is what tells the Owner to cold-seed this
    // connection with `CtrlEvent::PlaybackOutput` right after the initial
    // state and include it in every output broadcast. It also negotiates
    // `emby-session-output`: without that claim the Owner masks an Emby
    // Session output to `Local` for this Client (design D3), so a selected
    // Session appears to do nothing. `named-queues` is a claim the Client's
    // kind decides (gui-named-queues design D7): the Owner sends the queue
    // list and the shown resting queue's snapshots only to a Client that
    // advertises it. Restricted-role hellos stay plain, so the Owner never
    // seeds them an unread line and never publishes Named queues to them.
    if role.claims_playback_output() {
        client_hello
            .capabilities
            .push(mbv_ctrl::CTRL_CAP_PLAYBACK_OUTPUT.to_string());
        client_hello
            .capabilities
            .push(mbv_ctrl::CTRL_CAP_EMBY_SESSION_OUTPUT.to_string());
        if claims.named_queues {
            client_hello
                .capabilities
                .push(mbv_ctrl::CTRL_CAP_NAMED_QUEUES.to_string());
        }
        // `pinned-window` (add-gui-pin-window D12): only a Client that owns a
        // pinned window claims it, so the Owner can toggle that window.
        if claims.window.pinned {
            client_hello = client_hello.with_pinned_window();
        }
        // `window-video-route` (add-gui-inline-video D6, D7): only a Client
        // whose window can host the mpv core of a video run advertises it, so
        // the Owner offers that window the route and keeps spawning its own
        // mpv child everywhere else.
        if claims.window.video_route {
            client_hello = client_hello.with_window_video_route();
        }
        // `output-devices` (output-priority D6, D9): only a Client's link to
        // the local Owner claims it, so the Owner sends this machine's sinks
        // there and never a peer's.
        if claims.output_devices {
            client_hello = client_hello.with_output_devices();
        }
        // `single-gui-window` (add-gui-inline-video D16): only the Client that
        // is the one GUI window claims it, so the Owner refuses a second one
        // over it. Its hello also carries the launch's activation token, so
        // the Owner can bring the attached window forward instead.
        if let crate::GuiWindowClaim::Single(activation_token) = &claims.gui_window {
            client_hello = client_hello.with_single_gui_window();
            client_hello.activation_token.clone_from(activation_token);
        }
    }
    client_hello.protocol_version = compatibility.client_protocol_version;
    let client_hello = serde_json::to_string(&CtrlCmd::Hello(client_hello))
        .map_err(|e| crate::RemotePlayerError::protocol(e.to_string()))?;
    // Write via the same handle the `BufReader` wraps (`get_mut()`) rather
    // than a second `try_clone()`'d handle -- the handshake is strictly
    // sequential (read hello -> write client hello -> read state) with no
    // concurrent access from another thread during this phase, so there's
    // nothing a second handle buys here beyond an extra fallible call.
    writeln!(reader.get_mut(), "{client_hello}").map_err(|e| {
        crate::RemotePlayerError::protocol(format!("failed to send daemon protocol hello: {e}"))
    })
}

pub(super) fn read_initial_state(
    reader: &mut BufReader<SocketStream>,
) -> Result<CtrlEvent, crate::RemotePlayerError> {
    let mut state_line = String::new();
    reader.read_line(&mut state_line).map_err(|e| {
        crate::RemotePlayerError::protocol(format!("failed to read daemon initial state: {e}"))
    })?;
    if state_line.trim().is_empty() {
        return Err(crate::RemotePlayerError::protocol(
            "daemon closed connection before initial state",
        ));
    }
    let event = serde_json::from_str::<CtrlEvent>(state_line.trim_end()).map_err(|e| {
        crate::RemotePlayerError::protocol(format!("invalid daemon initial state: {e}"))
    })?;
    match event {
        CtrlEvent::Disconnected {
            reason: DisconnectReason::ExclusiveOwner { pid },
        } => Err(crate::RemotePlayerError::exclusive_owner(pid)),
        CtrlEvent::Disconnected {
            reason: DisconnectReason::OwnerShuttingDown,
        } => Err(crate::RemotePlayerError::owner_shutting_down()),
        event => Ok(event),
    }
}

/// How long the handshake will wait, past the initial state, for the
/// Owner's cold-seed playback-output event. An Owner that advertises
/// `playback-output` writes it immediately after the initial state, before
/// its command loop (`core_ctrl_spawn` order: state first, then the seed),
/// so under normal conditions the line is already in the socket buffer.
/// The timeout exists only so an absent or late seed can never hang the
/// connect: if it fires, the seed (or any line arriving late) simply
/// becomes the reader thread's first event instead.
pub(super) const PLAYBACK_OUTPUT_SEED_READ_TIMEOUT: Duration = Duration::from_millis(500);

/// Read the Owner's cold-seed playback-output event, tolerantly. Runs
/// inside the handshake's hard bound, under its own short deadline: a
/// timeout, an EOF, or an unparseable line all yield no event without
/// failing the connect — an absent or late seed simply becomes the reader
/// thread's first event instead, which is the pre-fix behavior and costs
/// nothing but an event beat. A line that IS read is returned whole for
/// the caller to apply, so a consumed line is never silently lost.
///
/// A partial line is never lost. The wait accumulates the bytes it reads
/// and stops consuming exactly at the first `'\n'`; when the deadline
/// expires before the line completes, whatever was consumed comes back in
/// [`SeedLineRead::consumed`] and the caller replays it to the reader
/// thread ahead of the live stream — so the reader thread still reads the
/// whole line exactly as the daemon sent it, one event beat late. (A
/// plain `read_line` under a read timeout would consume the prefix of a
/// line split across two arrivals and lose it when the second half times
/// out: `BufRead::read_line` consumes each buffered chunk as it goes, and
/// the partial `String` is discarded on the error.) The read timeout is
/// always cleared again before the reader thread takes the stream over,
/// so no lingering timeout can ever end the event loop early.
pub(super) fn read_playback_output_seed(
    reader: &mut BufReader<SocketStream>,
    timeout: Duration,
) -> SeedLineRead {
    if reader.get_mut().set_read_timeout(Some(timeout)).is_err() {
        // Can't bound the wait on this stream: don't risk hanging the
        // connect. The seed stays the reader thread's problem.
        return SeedLineRead::default();
    }
    let seed = wait_for_seed_line(reader, timeout);
    // Always clear the timeout before the reader thread takes over: a
    // lingering one would end the event loop on its first quiet moment.
    let _ = reader.get_mut().set_read_timeout(None);
    seed
}

/// What the tolerant seed wait took from the stream. `event` is set when a
/// full line arrived in time; `consumed` holds bytes taken from the stream
/// that the caller must replay to the reader thread (empty otherwise — on
/// success every consumed byte belongs to the returned line).
#[derive(Default)]
pub(super) struct SeedLineRead {
    pub(super) event: Option<CtrlEvent>,
    pub(super) consumed: Vec<u8>,
}

/// Waits, up to `timeout`, for a
/// `'\n'`-terminated line, consuming as it goes and stopping exactly at
/// the newline. See [`read_playback_output_seed`] for the contract.
fn wait_for_seed_line(reader: &mut BufReader<SocketStream>, timeout: Duration) -> SeedLineRead {
    let deadline = Instant::now() + timeout;
    // Bytes consumed so far. On the happy path they all belong to the
    // returned line; on a give-up they are replayed to the reader thread.
    let mut taken: Vec<u8> = Vec::new();
    loop {
        let Some(remaining) = deadline.checked_duration_since(Instant::now()) else {
            return SeedLineRead {
                event: None,
                consumed: taken,
            };
        };
        let _ = reader.get_mut().set_read_timeout(Some(remaining));
        match reader.fill_buf() {
            // EOF: hand back what was taken (replayed), then the reader
            // thread observes the ending itself.
            Ok([]) => {
                return SeedLineRead {
                    event: None,
                    consumed: taken,
                };
            }
            Ok(chunk) => {
                if let Some(end) = chunk.iter().position(|&byte| byte == b'\n') {
                    // The line completes inside this chunk: take exactly up
                    // to and including the newline, leave the rest buffered
                    // for the reader thread, and the line is whole in
                    // `taken`.
                    taken.extend_from_slice(&chunk[..=end]);
                    reader.consume(end + 1);
                    return SeedLineRead {
                        event: parse_seed_line(&taken),
                        consumed: Vec::new(),
                    };
                }
                // No newline in this chunk: consume all of it and keep
                // waiting — the next `fill_buf` goes to the socket under
                // the remaining timeout.
                taken.extend_from_slice(chunk);
                let taken_so_far = chunk.len();
                reader.consume(taken_so_far);
            }
            Err(error) if error.kind() == ErrorKind::Interrupted => {}
            // Timed out or the stream errored: nothing more arrived in
            // time; what was taken is replayed, nothing is lost.
            Err(_) => {
                return SeedLineRead {
                    event: None,
                    consumed: taken,
                };
            }
        }
    }
}

/// Parses one whole seed line (newline included in `line`).
fn parse_seed_line(line: &[u8]) -> Option<CtrlEvent> {
    serde_json::from_slice::<CtrlEvent>(line.trim_ascii_end()).ok()
}
