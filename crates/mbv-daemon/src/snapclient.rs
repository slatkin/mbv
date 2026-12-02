//! The daemon's Snapclient ownership: the supervisor seam the ctrl handler
//! drives, the real `ProcessHandle`-backed control, and the
//! `CtrlCmd::ApplySnapclientSetup` reread (add-snapcast-service design D12).
//!
//! Only the Stay-alive owner (the Local role) hosts a Snapclient output; the
//! role gate in `handle_ctrl_for_role` rejects every non-Local role before
//! this handler runs. Setup values never cross ctrl: the command carries
//! only a revision, and the reread happens from the on-disk config here.

use mbv_config::SnapcastSetup;
use mbv_ctrl::{CtrlEvent, SnapclientSetupRejection};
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
