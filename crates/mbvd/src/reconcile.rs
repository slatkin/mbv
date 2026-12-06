//! Live reconcile of a running packaged owner after a durable Service
//! administration change.
//!
//! The administrative command writes the owner's storage itself, then asks the
//! running owner to reread it. Setup values and credentials never cross ctrl: a
//! request names only the Service kind and the committed revision, and a
//! revision of `0` means the setup was removed.

use crate::DaemonError;
use mbv_config as config;
use std::io::{self, BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::time::Duration;

pub(crate) fn reconcile_event_outcome(
    event: &mbv_ctrl::CtrlEvent,
) -> Option<Result<(), DaemonError>> {
    match event {
        mbv_ctrl::CtrlEvent::ServiceSetupApplied { .. } => Some(Ok(())),
        mbv_ctrl::CtrlEvent::ServiceSetupRejected { reason, .. } => {
            Some(Err(DaemonError::restart_required(format!(
                "mbvd: restart required (live setup rejected: {reason:?})"
            ))))
        }
        _ => None,
    }
}

pub(crate) fn wait_for_reconcile_outcome(reader: impl BufRead) -> Result<(), DaemonError> {
    for next in reader.lines() {
        let line = next.map_err(|error| {
            DaemonError::restart_context(
                "mbvd: restart required (setup acknowledgement unavailable)",
                error,
            )
        })?;
        let event = serde_json::from_str::<mbv_ctrl::CtrlEvent>(&line).map_err(|error| {
            DaemonError::restart_context(
                "mbvd: restart required (invalid setup acknowledgement)",
                error,
            )
        })?;
        if let Some(outcome) = reconcile_event_outcome(&event) {
            return outcome;
        }
    }
    Err(DaemonError::restart_required(
        "mbvd: restart required (setup acknowledgement unavailable)",
    ))
}

fn connect_running_owner() -> Result<(UnixStream, BufReader<UnixStream>), DaemonError> {
    let stream = UnixStream::connect(config::control_socket_path()).map_err(|error| {
        DaemonError::restart_context(
            "mbvd: restart required (packaged daemon ctrl unavailable)",
            error,
        )
    })?;
    stream
        .set_read_timeout(Some(Duration::from_secs(6)))
        .map_err(|error| {
            DaemonError::restart_context(
                "mbvd: restart required (cannot read packaged daemon ctrl)",
                error,
            )
        })?;
    let writer = stream.try_clone().map_err(|error| {
        DaemonError::restart_context(
            "mbvd: restart required (cannot write packaged daemon ctrl)",
            error,
        )
    })?;
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line).map_err(|error| {
        DaemonError::restart_context(
            "mbvd: restart required (packaged daemon did not acknowledge)",
            error,
        )
    })?;
    match serde_json::from_str::<mbv_ctrl::CtrlEvent>(&line) {
        Ok(mbv_ctrl::CtrlEvent::Hello(hello)) => hello.validate_peer().map_err(|error| {
            DaemonError::restart_context("mbvd: restart required (ctrl protocol mismatch)", error)
        })?,
        _ => {
            return Err(DaemonError::restart_required(
                "mbvd: restart required (invalid packaged daemon ctrl hello)",
            ));
        }
    }
    Ok((writer, reader))
}

pub(crate) fn send_reconcile_request(
    writer: &mut UnixStream,
    kind: mbv_queue::ServiceKind,
    revision: u64,
) -> Result<(), DaemonError> {
    let hello = serde_json::to_string(&mbv_ctrl::CtrlCmd::Hello(mbv_ctrl::CtrlHello::current()))
        .map_err(|error| {
            DaemonError::restart_context(
                "mbvd: restart required (cannot serialize ctrl hello)",
                error,
            )
        })?;
    writeln!(writer, "{hello}")
        .and_then(|()| {
            serde_json::to_string(&mbv_ctrl::CtrlCmd::ApplyServiceSetup { kind, revision })
                .map_err(|error| {
                    io::Error::other(format!("cannot serialize setup request: {error}"))
                })
                .and_then(|request| writeln!(writer, "{request}"))
        })
        .map_err(|error| {
            DaemonError::restart_context(
                "mbvd: restart required (cannot send setup request)",
                error,
            )
        })?;
    writer.flush().map_err(|error| {
        DaemonError::restart_required(format!(
            "mbvd: restart required (cannot flush setup request): {error}"
        ))
    })
}

/// Ask a running packaged owner to reread its own storage for `kind`, at
/// `revision` (`0` for a removal), and wait for its acknowledgement.
pub(crate) fn reconcile_running_owner(
    kind: mbv_queue::ServiceKind,
    revision: u64,
) -> Result<(), DaemonError> {
    let (mut writer, reader) = connect_running_owner()?;
    send_reconcile_request(&mut writer, kind, revision)?;
    wait_for_reconcile_outcome(reader)
}
