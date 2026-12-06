//! One-shot restricted-role requests to this machine's running Local Owner:
//! the service-setup signal and the owner action. Each call opens its own
//! connection, handshakes with its restricted role, sends one command, and
//! awaits one reply. Split out of `connect.rs` so each file stays under the
//! size bar.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::Duration;

use mbv_ctrl::{CtrlCmd, CtrlCompatibility, CtrlEvent, OwnerAction};
use mbv_net::stream::SocketStream;

use super::handshake::{
    HandshakeRole, perform_service_setup_admin_handshake, read_initial_state, read_server_hello,
    send_client_hello,
};

/// The bound on one signal's reply wait: the Owner answers the setup signal
/// within it, or the caller reports a restart requirement.
const SIGNAL_READ_TIMEOUT: Duration = Duration::from_secs(6);

/// Open the local Owner's control socket and complete the service-setup
/// handshake, `Ok(None)` when no Owner is reachable: a bare-mode commit then
/// proceeds without one. The negotiated compatibility comes back so a caller
/// can refuse an Owner that cannot read the command it is about to send.
fn open_setup_control()
-> Result<Option<(BufReader<SocketStream>, CtrlCompatibility)>, crate::RemotePlayerError> {
    let path = PathBuf::from(mbv_config::control_socket_path());
    let Ok(stream) = UnixStream::connect(&path) else {
        return Ok(None);
    };
    stream
        .set_read_timeout(Some(SIGNAL_READ_TIMEOUT))
        .map_err(|error| {
            crate::RemotePlayerError::restart_required(format!(
                "restart required (cannot read local daemon ctrl): {error}"
            ))
        })?;
    let (reader, _state, compatibility, _owner_build) =
        perform_service_setup_admin_handshake(SocketStream::Unix(stream), || {
            Ok(mbv_config::load_or_create_control_credential()?)
        })
        .map_err(|error| {
            crate::RemotePlayerError::restart_required(format!(
                "restart required (local daemon handshake failed): {error}"
            ))
        })?;
    Ok(Some((reader, compatibility)))
}

/// Send one setup signal over the handshaken socket. `what` names it in the
/// error text (`setup`, `snapclient setup`).
fn send_setup_command(
    reader: &mut BufReader<SocketStream>,
    command: &CtrlCmd,
    what: &str,
) -> Result<(), crate::RemotePlayerError> {
    let request = serde_json::to_string(command).map_err(|error| {
        crate::RemotePlayerError::restart_required(format!(
            "restart required (cannot serialize {what} request): {error}"
        ))
    })?;
    writeln!(reader.get_mut(), "{request}")
        .and_then(|()| reader.get_mut().flush())
        .map_err(|error| {
            crate::RemotePlayerError::restart_required(format!(
                "restart required (cannot send {what} request): {error}"
            ))
        })
}

/// Read the Owner's events until the one that answers the signal. `answer`
/// maps an event to the signal's answer — `Some(Ok(()))` applied,
/// `Some(Err(reason))` rejected, `None` for every other event — and `what`
/// names the signal in the error text.
fn await_setup_answer(
    reader: &mut BufReader<SocketStream>,
    what: &str,
    answer: impl Fn(CtrlEvent) -> Option<Result<(), String>>,
) -> Result<(), crate::RemotePlayerError> {
    for next in reader.lines() {
        let line = next.map_err(|_error| {
            crate::RemotePlayerError::restart_required(format!(
                "restart required ({what} acknowledgement unavailable)"
            ))
        })?;
        let event = serde_json::from_str::<CtrlEvent>(&line).map_err(|_error| {
            crate::RemotePlayerError::restart_required(format!(
                "restart required (invalid {what} acknowledgement)"
            ))
        })?;
        match answer(event) {
            Some(Ok(())) => return Ok(()),
            Some(Err(reason)) => {
                return Err(crate::RemotePlayerError::restart_required(format!(
                    "restart required (live {what} rejected: {reason})"
                )));
            }
            None => {}
        }
    }
    Err(crate::RemotePlayerError::restart_required(format!(
        "restart required ({what} acknowledgement unavailable)"
    )))
}

/// The reason a local Owner cannot receive one kind's setup signal, if its
/// Hello lacks the capability that signal depends on. `ApplyServiceSetup`
/// itself carries no optional field, so only Subsonic gates on one
/// (add-subsonic-service design D10): a peer that does not decode
/// `subsonic-queue` cannot hold Subsonic items, so it receives no command it
/// would only reject. Emby and Audiobookshelf negotiate no such bit.
pub(super) fn missing_setup_capability(
    kind: mbv_queue::ServiceKind,
    compatibility: &CtrlCompatibility,
) -> Option<&'static str> {
    match kind {
        mbv_queue::ServiceKind::Subsonic if !compatibility.supports_subsonic_queue => {
            Some("the running mbv cannot hold Subsonic items; restart it")
        }
        mbv_queue::ServiceKind::Emby
        | mbv_queue::ServiceKind::Audiobookshelf
        | mbv_queue::ServiceKind::Subsonic => None,
    }
}

/// Best-effort signal to a running same-user Local daemon to reread its own
/// owner-local Service storage. A single non-blocking connect attempt is made;
/// when no Local daemon is reachable the call returns `Ok(())` so a bare-mode
/// commit proceeds without a daemon. When a daemon is reachable, the
/// control-auth handshake runs, `ApplyServiceSetup` is sent, and the
/// applied/rejected acknowledgement is awaited. Any failure after the connect
/// reports a restart requirement; the caller's durable commit is untouched.
///
/// The gate is the capability the kind's command depends on
/// ([`missing_setup_capability`]): an Owner that never advertised it reports
/// a restart requirement before anything is sent.
pub fn signal_local_daemon_service_setup(
    kind: mbv_queue::ServiceKind,
    revision: u64,
) -> Result<(), crate::RemotePlayerError> {
    let Some((mut reader, compatibility)) = open_setup_control()? else {
        return Ok(());
    };
    if let Some(reason) = missing_setup_capability(kind, &compatibility) {
        return Err(crate::RemotePlayerError::restart_required(reason));
    }
    send_setup_command(
        &mut reader,
        &CtrlCmd::ApplyServiceSetup { kind, revision },
        "setup",
    )?;
    await_setup_answer(&mut reader, "setup", |event| match event {
        CtrlEvent::ServiceSetupApplied { .. } => Some(Ok(())),
        CtrlEvent::ServiceSetupRejected { reason, .. } => Some(Err(format!("{reason:?}"))),
        _ => None,
    })
}

/// Best-effort signal to this machine's running Local Owner to reread its
/// committed Snapclient setup, mirroring [`signal_local_daemon_service_setup`]
/// (add-snapcast-service design D12): one non-blocking connect attempt —
/// `Ok(())` when no Owner is reachable, so a bare-mode commit proceeds —
/// then the service-setup admin handshake, `ApplySnapclientSetup`, and the
/// applied/rejected acknowledgement. The gate is the `snapclient-host`
/// capability in the local hello: an Owner without it (a build that
/// predates the Snapclient host, or the packaged `mbvd`, which never hosts
/// a Snapclient) reports a restart requirement before anything is sent, so
/// it receives no command it cannot read. A rejection answer carries the
/// Owner's `SnapclientSetupRejection` in the error text for the caller to
/// flash. The signal reaches the local Owner whatever Playback target is
/// attached, because the local control socket is the Stay-alive owner's.
pub fn signal_local_snapclient_setup(revision: u64) -> Result<(), crate::RemotePlayerError> {
    let Some((mut reader, compatibility)) = open_setup_control()? else {
        return Ok(());
    };
    if !compatibility.supports_snapclient_host {
        return Err(crate::RemotePlayerError::restart_required(
            "the running mbv does not host a Snapclient; restart it",
        ));
    }
    send_setup_command(
        &mut reader,
        &CtrlCmd::ApplySnapclientSetup { revision },
        "snapclient setup",
    )?;
    await_setup_answer(&mut reader, "snapclient setup", |event| match event {
        CtrlEvent::SnapclientSetupApplied { .. } => Some(Ok(())),
        CtrlEvent::SnapclientSetupRejected { reason, .. } => Some(Err(format!("{reason:?}"))),
        _ => None,
    })
}

/// Runs one Owner action on this machine's running Local Owner process
/// (tray-pin-swap design D7): the same path the Tray uses. Connects to
/// `control_socket_path()`, handshakes with the [`HandshakeRole::OwnerAction`
/// role][HandshakeRole], sends `RunOwnerAction`, and awaits the reply under a
/// 6 s read timeout. No socket reports that no mbv runs; a server Hello
/// without the `owner-action` capability reports a restart requirement before
/// anything is sent, so an Owner that predates Owner actions receives no
/// action.
pub fn run_local_owner_action(action: OwnerAction) -> Result<(), crate::RemotePlayerError> {
    let path = PathBuf::from(mbv_config::control_socket_path());
    let Ok(stream) = UnixStream::connect(&path) else {
        return Err(crate::RemotePlayerError::connection("no running mbv"));
    };
    stream
        .set_read_timeout(Some(Duration::from_secs(6)))
        .map_err(|error| {
            crate::RemotePlayerError::connection(format!(
                "cannot set the local daemon read timeout: {error}"
            ))
        })?;
    let mut reader = BufReader::new(SocketStream::Unix(stream));
    run_owner_action_handshake(&mut reader, action, || {
        Ok(mbv_config::load_or_create_control_credential()?)
    })?;
    send_owner_action(&mut reader, action)
}

/// The restart error for an Owner that cannot run `action`: the pre-send
/// capability check and the post-send `CommandRejected` reply share this text
/// (spec owner-actions "Owner does not support this action").
fn restart_required_too_old(action: OwnerAction) -> crate::RemotePlayerError {
    crate::RemotePlayerError::restart_required(format!(
        "the running mbv is too old for {}; restart it",
        action.cli_flag()
    ))
}

/// The Owner-action handshake: reads the server Hello, refuses an Owner
/// without the `owner-action` capability before anything is sent, then sends
/// the Client Hello with the [`HandshakeRole::OwnerAction`] role and consumes
/// the initial state event the Owner sends on admission.
pub(super) fn run_owner_action_handshake<F>(
    reader: &mut BufReader<SocketStream>,
    action: OwnerAction,
    load_control_token: F,
) -> Result<(), crate::RemotePlayerError>
where
    F: FnOnce() -> Result<String, crate::RemotePlayerError>,
{
    let compatibility = read_server_hello(reader)?.compatibility;
    if !compatibility.supports_owner_action {
        return Err(restart_required_too_old(action));
    }
    send_client_hello(
        reader,
        &compatibility,
        load_control_token,
        HandshakeRole::OwnerAction,
        &crate::ClientHelloClaims::default(),
    )?;
    read_initial_state(reader).map(|_| ())
}

pub(super) fn send_owner_action(
    reader: &mut BufReader<SocketStream>,
    action: OwnerAction,
) -> Result<(), crate::RemotePlayerError> {
    let request = serde_json::to_string(&CtrlCmd::RunOwnerAction(action))
        .map_err(|error| crate::RemotePlayerError::protocol(error.to_string()))?;
    writeln!(reader.get_mut(), "{request}")
        .and_then(|()| reader.get_mut().flush())
        .map_err(|error| {
            crate::RemotePlayerError::connection(format!("cannot send the owner action: {error}"))
        })?;
    await_owner_action_reply(reader, action)
}

/// Awaits `OwnerActionAccepted` / `OwnerActionRefused` on the reply path,
/// under the 6 s read timeout `run_local_owner_action` set on the stream.
/// Other events (an Owner pushing state between the handshake and the reply)
/// are skipped, mirroring `await_service_setup_acknowledgement`. An
/// `OwnerAction` connection can send only `RunOwnerAction`, so a
/// `CommandRejected` there means the Owner cannot run the action (it predates
/// it); that reports the same restart requirement as the capability check
/// (spec owner-actions "Owner does not support this action").
fn await_owner_action_reply(
    reader: &mut BufReader<SocketStream>,
    action: OwnerAction,
) -> Result<(), crate::RemotePlayerError> {
    for next in reader.lines() {
        let line = next.map_err(|_error| {
            crate::RemotePlayerError::connection("owner-action reply unavailable")
        })?;
        let event = serde_json::from_str::<CtrlEvent>(&line)
            .map_err(|_error| crate::RemotePlayerError::connection("invalid owner-action reply"))?;
        match event {
            CtrlEvent::OwnerActionAccepted => return Ok(()),
            CtrlEvent::OwnerActionRefused { reason } => {
                return Err(crate::RemotePlayerError::connection(format!(
                    "the Owner refused the action: {reason}"
                )));
            }
            CtrlEvent::CommandRejected(_) => return Err(restart_required_too_old(action)),
            _ => {}
        }
    }
    Err(crate::RemotePlayerError::connection(
        "owner-action reply unavailable",
    ))
}
