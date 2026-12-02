//! One-shot restricted-role requests to this machine's running Local Owner:
//! the service-setup signal and the owner action. Each call opens its own
//! connection, handshakes with its restricted role, sends one command, and
//! awaits one reply. Split out of `connect.rs` so each file stays under the
//! size bar.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::Duration;

use mbv_ctrl::{CtrlCmd, CtrlEvent, OwnerAction};
use mbv_net::stream::SocketStream;

use super::handshake::{
    HandshakeRole, PeerBuild, perform_service_setup_admin_handshake, read_initial_state,
    read_server_hello, send_client_hello,
};

/// Best-effort signal to a running same-user Local daemon to reread its own
/// owner-local Service storage. A single non-blocking connect attempt is made;
/// when no Local daemon is reachable the call returns `Ok(())` so a bare-mode
/// commit proceeds without a daemon. When a daemon is reachable, the
/// control-auth handshake runs — the build gate refuses a stale Owner before
/// the Control credential leaves — `ApplyServiceSetup` is sent, and the
/// applied/rejected acknowledgement is awaited. Any failure after the connect
/// reports a restart requirement; the caller's durable commit is untouched.
pub fn signal_local_daemon_service_setup(
    kind: mbv_queue::ServiceKind,
    revision: u64,
) -> Result<(), crate::RemotePlayerError> {
    let path = PathBuf::from(mbv_config::control_socket_path());
    let Ok(stream) = UnixStream::connect(&path) else {
        return Ok(());
    };
    stream
        .set_read_timeout(Some(Duration::from_secs(6)))
        .map_err(|error| {
            crate::RemotePlayerError::restart_required(format!(
                "restart required (cannot read local daemon ctrl): {error}"
            ))
        })?;
    let (mut reader, _state, _compatibility, _owner_build) =
        perform_service_setup_admin_handshake(SocketStream::Unix(stream), || {
            Ok(mbv_config::load_or_create_control_credential()?)
        })
        .map_err(|error| {
            crate::RemotePlayerError::restart_required(format!(
                "restart required (local daemon handshake failed): {error}"
            ))
        })?;
    let request =
        serde_json::to_string(&CtrlCmd::ApplyServiceSetup { kind, revision }).map_err(|error| {
            crate::RemotePlayerError::restart_required(format!(
                "restart required (cannot serialize setup request): {error}"
            ))
        })?;
    writeln!(reader.get_mut(), "{request}")
        .and_then(|()| reader.get_mut().flush())
        .map_err(|error| {
            crate::RemotePlayerError::restart_required(format!(
                "restart required (cannot send setup request): {error}"
            ))
        })?;
    await_service_setup_acknowledgement(&mut reader)
}

fn await_service_setup_acknowledgement(
    reader: &mut BufReader<SocketStream>,
) -> Result<(), crate::RemotePlayerError> {
    for next in reader.lines() {
        let line = next.map_err(|_error| {
            crate::RemotePlayerError::restart_required(
                "restart required (setup acknowledgement unavailable)",
            )
        })?;
        let event = serde_json::from_str::<CtrlEvent>(&line).map_err(|_error| {
            crate::RemotePlayerError::restart_required(
                "restart required (invalid setup acknowledgement)",
            )
        })?;
        match event {
            CtrlEvent::ServiceSetupApplied { .. } => return Ok(()),
            CtrlEvent::ServiceSetupRejected { reason, .. } => {
                return Err(crate::RemotePlayerError::restart_required(format!(
                    "restart required (live setup rejected: {reason:?})"
                )));
            }
            _ => {}
        }
    }
    Err(crate::RemotePlayerError::restart_required(
        "restart required (setup acknowledgement unavailable)",
    ))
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
    let path = PathBuf::from(mbv_config::control_socket_path());
    let Ok(stream) = UnixStream::connect(&path) else {
        return Ok(());
    };
    stream
        .set_read_timeout(Some(Duration::from_secs(6)))
        .map_err(|error| {
            crate::RemotePlayerError::restart_required(format!(
                "restart required (cannot read local daemon ctrl): {error}"
            ))
        })?;
    let (mut reader, _state, compatibility, _owner_build) =
        perform_service_setup_admin_handshake(SocketStream::Unix(stream), || {
            Ok(mbv_config::load_or_create_control_credential()?)
        })
        .map_err(|error| {
            crate::RemotePlayerError::restart_required(format!(
                "restart required (local daemon handshake failed): {error}"
            ))
        })?;
    if !compatibility.supports_snapclient_host {
        return Err(crate::RemotePlayerError::restart_required(
            "the running mbv does not host a Snapclient; restart it",
        ));
    }
    let request =
        serde_json::to_string(&CtrlCmd::ApplySnapclientSetup { revision }).map_err(|error| {
            crate::RemotePlayerError::restart_required(format!(
                "restart required (cannot serialize snapclient setup request): {error}"
            ))
        })?;
    writeln!(reader.get_mut(), "{request}")
        .and_then(|()| reader.get_mut().flush())
        .map_err(|error| {
            crate::RemotePlayerError::restart_required(format!(
                "restart required (cannot send snapclient setup request): {error}"
            ))
        })?;
    await_snapclient_setup_acknowledgement(&mut reader)
}

fn await_snapclient_setup_acknowledgement(
    reader: &mut BufReader<SocketStream>,
) -> Result<(), crate::RemotePlayerError> {
    for next in reader.lines() {
        let line = next.map_err(|_error| {
            crate::RemotePlayerError::restart_required(
                "restart required (snapclient setup acknowledgement unavailable)",
            )
        })?;
        let event = serde_json::from_str::<CtrlEvent>(&line).map_err(|_error| {
            crate::RemotePlayerError::restart_required(
                "restart required (invalid snapclient setup acknowledgement)",
            )
        })?;
        match event {
            CtrlEvent::SnapclientSetupApplied { .. } => return Ok(()),
            CtrlEvent::SnapclientSetupRejected { reason, .. } => {
                return Err(crate::RemotePlayerError::restart_required(format!(
                    "live snapclient setup rejected: {reason:?}"
                )));
            }
            _ => {}
        }
    }
    Err(crate::RemotePlayerError::restart_required(
        "restart required (snapclient setup acknowledgement unavailable)",
    ))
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

/// The Owner-action handshake: reads the server Hello, refuses an Owner of
/// a different build (invariant 15: the connection is local-socket only, so
/// the same gate the Client attach runs applies) or one without the
/// `owner-action` capability, before anything is sent, then sends the Client
/// Hello with the [`HandshakeRole::OwnerAction`] role and consumes the
/// initial state event the Owner sends on admission.
pub(super) fn run_owner_action_handshake<F>(
    reader: &mut BufReader<SocketStream>,
    action: OwnerAction,
    load_control_token: F,
) -> Result<(), crate::RemotePlayerError>
where
    F: FnOnce() -> Result<String, crate::RemotePlayerError>,
{
    let compatibility = read_server_hello(reader, PeerBuild::MustMatch)?.compatibility;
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
