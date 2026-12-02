//! The daemon's Snapclient ownership: the supervisor seam the ctrl handler
//! drives, the real `ProcessHandle`-backed control, and the
//! `CtrlCmd::ApplySnapclientSetup` reread (add-snapcast-service design D12).
//!
//! Only the Stay-alive owner (the Local role) hosts a Snapclient output; the
//! role gate in `handle_ctrl_for_role` rejects every non-Local role before
//! this handler runs. Setup values never cross ctrl: the command carries
//! only a revision, and the reread happens from the on-disk config here.

use mbv_config::SnapcastSetup;
use mbv_ctrl::{CtrlEvent, SnapclientSetupRejection, SnapclientTrayCell, SnapclientTrayState};
use mbv_snapcast::{PlayHereSetting, ProcessHandle};

use super::control::CtrlContext;
use super::send_to;

/// The supervisor seam the daemon drives and tests fake: apply one play-here
/// setting (reporting whether the `snapclient` program is missing), stop the
/// child and end the supervisor.
pub(crate) trait SnapclientControl {
    /// Apply a changed play-here setting. Returns true when the program is
    /// missing (`io::ErrorKind::NotFound` on spawn).
    fn apply_setting(&self, setting: PlayHereSetting) -> bool;
    /// Clean stop, bounded: SIGTERM the child with a SIGKILL escalation,
    /// and end the supervisor without outwaiting its reconnect backoff
    /// sleep.
    fn shutdown(&mut self);
}

/// The production control, wrapping the snapclient supervisor thread's
/// handle. `shutdown` consumes the handle once; a later call is a no-op.
/// Both the child stop and the supervisor-thread join are bounded, so a
/// child ignoring SIGTERM or a supervisor inside its backoff sleep cannot
/// hold the Owner's shutdown open.
pub(crate) struct RealSnapclientControl {
    handle: Option<ProcessHandle>,
}

impl RealSnapclientControl {
    /// Start the supervisor thread with the initial play-here setting.
    pub(crate) fn start(setting: PlayHereSetting) -> Self {
        Self {
            handle: Some(ProcessHandle::start(setting)),
        }
    }
}

impl SnapclientControl for RealSnapclientControl {
    fn apply_setting(&self, setting: PlayHereSetting) -> bool {
        self.handle
            .as_ref()
            .is_some_and(|handle| handle.apply_setting(setting))
    }

    fn shutdown(&mut self) {
        if let Some(handle) = self.handle.take() {
            handle.shutdown();
        }
    }
}

/// The Snapclient supervisor the role hosts (add-snapcast-service design
/// D11/D12): the Local role starts one from the saved play-here setting, and
/// the packaged `mbvd` role never starts one.
pub(crate) fn start_for_role(
    role: crate::DaemonRole,
    setup: Option<&SnapcastSetup>,
) -> Option<Box<dyn SnapclientControl>> {
    (role == crate::DaemonRole::Local).then(|| {
        Box::new(RealSnapclientControl::start(play_here_setting(setup)))
            as Box<dyn SnapclientControl>
    })
}

/// The play-here setting a saved Snapcast setup implies: play-here off with
/// no endpoint when the `[snapcast]` table is absent.
pub(crate) fn play_here_setting(setup: Option<&SnapcastSetup>) -> PlayHereSetting {
    match setup {
        Some(setup) => PlayHereSetting {
            on: setup.play_here,
            address: setup.snapclient_address(),
        },
        None => PlayHereSetting {
            on: false,
            address: String::new(),
        },
    }
}

/// What the Tray's Snapclient item reads from a saved setup: whether one
/// exists and whether its play-here setting is on.
pub(crate) fn tray_state(setup: Option<&SnapcastSetup>) -> SnapclientTrayState {
    SnapclientTrayState {
        configured: setup.is_some(),
        enabled: setup.is_some_and(|setup| setup.play_here),
    }
}

/// The Tray's Connect and Disconnect Snapclient items (change
/// `add-snapcast-service`): flip the saved play-here setting, save it, and
/// reconcile the supervisor. Returns the state to publish, or `None` when the
/// saved setup cannot be read or written (the Tray keeps its last state).
pub(super) fn toggle_play_here(
    snapclient: Option<&dyn SnapclientControl>,
) -> Option<SnapclientTrayState> {
    let snapclient = snapclient?;
    let saved = match mbv_config::load_config() {
        Ok(config) => config.snapcast_setup?,
        Err(error) => {
            tracing::warn!(name: "daemon.snapclient_toggle_config_load.failed", target: "daemon", error = %error, "failed to load owner config for the Snapclient toggle");
            return None;
        }
    };
    let mut next = saved.clone();
    next.play_here = !saved.play_here;
    let persisted = match mbv_config::save_snapcast_setup(&next) {
        Ok(persisted) => persisted,
        Err(error) => {
            tracing::warn!(name: "daemon.snapclient_toggle_save.failed", target: "daemon", error = %error, "failed to save the Snapclient toggle");
            return None;
        }
    };
    if snapclient.apply_setting(play_here_setting(Some(&persisted))) {
        tracing::warn!(name: "daemon.snapclient_toggle_program_missing", target: "daemon", "the snapclient program is missing; the saved play-here setting stays on");
    }
    Some(tray_state(Some(&persisted)))
}

/// Republish the Tray's Snapclient state from the saved config, after a ctrl
/// reread or a startup change. A config that cannot be read leaves the last
/// published state in place.
pub(super) fn publish_saved_state(cell: &SnapclientTrayCell) {
    let setup = match mbv_config::load_config() {
        Ok(config) => config.snapcast_setup,
        Err(error) => {
            tracing::warn!(name: "daemon.snapclient_tray_config_load.failed", target: "daemon", error = %error, "failed to load owner config for the Snapclient Tray item");
            return;
        }
    };
    cell.publish(tray_state(setup.as_ref()));
}

/// `CtrlCmd::ApplySnapclientSetup` (design D12): reread the committed setup
/// from disk and reconcile the supervisor with it.
///
/// - An absent `[snapcast]` table is play-here off: the Snapclient stops and
///   the command is applied whatever revision it carried.
/// - A committed revision other than the command's is a stale reread and is
///   rejected `RevisionMismatch`; the supervisor is not touched.
/// - Otherwise the committed play-here setting applies through the
///   supervisor; a missing `snapclient` program is rejected `ProgramMissing`.
///
/// A config that fails to load reads as an absent table: an unreadable setup
/// cannot justify a running Snapclient.
pub(super) fn handle_apply_snapclient_setup(ctx: &CtrlContext<'_>, revision: u64) {
    let Some(snapclient) = ctx.snapclient else {
        send_to(
            ctx.reply_tx,
            &CtrlEvent::SnapclientSetupRejected {
                revision,
                reason: SnapclientSetupRejection::Unsupported,
            },
        );
        return;
    };
    let setup = mbv_config::load_config()
        .inspect_err(|error| {
            tracing::warn!(name: "daemon.snapclient_config_load.failed", target: "daemon", error = %error, "failed to load owner config during the Snapclient setup reread");
        })
        .ok()
        .and_then(|config| config.snapcast_setup);
    let Some(setup) = setup else {
        snapclient.apply_setting(play_here_setting(None));
        send_to(
            ctx.reply_tx,
            &CtrlEvent::SnapclientSetupApplied { revision },
        );
        return;
    };
    if setup.revision != revision {
        send_to(
            ctx.reply_tx,
            &CtrlEvent::SnapclientSetupRejected {
                revision,
                reason: SnapclientSetupRejection::RevisionMismatch,
            },
        );
        return;
    }
    if snapclient.apply_setting(play_here_setting(Some(&setup))) {
        send_to(
            ctx.reply_tx,
            &CtrlEvent::SnapclientSetupRejected {
                revision,
                reason: SnapclientSetupRejection::ProgramMissing,
            },
        );
    } else {
        send_to(
            ctx.reply_tx,
            &CtrlEvent::SnapclientSetupApplied { revision },
        );
    }
}
