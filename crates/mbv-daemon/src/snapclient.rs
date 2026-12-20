//! The daemon's Snapclient ownership: the supervisor seam the ctrl handler
//! drives, the real `ProcessHandle`-backed control, and the
//! `CtrlCmd::ApplySnapclientSetup` reread (add-snapcast-service design D12).
//!
//! Only the Stay-alive owner (the Local role) hosts a Snapclient output; the
//! role gate in `handle_ctrl_for_role` rejects every non-Local role before
//! this handler runs. Setup values never cross ctrl: the command carries
//! only a revision, and the reread happens from the on-disk config here.
//!
//! The Snapcast Service's enabled flag reaches the Supervisor the same way
//! (change `per-source-settings-pages`, design D9): every path here reads it
//! from the committed config, so a disable needs no ctrl message and the
//! saved `[snapcast]` record stays untouched for the next re-enable.

use mbv_config::SnapcastSetup;
use mbv_ctrl::{CtrlEvent, SnapclientSetupRejection, SnapclientTrayCell, SnapclientTrayState};
use mbv_snapcast::{PlayHereSetting, ProcessHandle};

use super::control::CtrlContext;
use super::send_to;

/// The supervisor seam the daemon drives and tests fake: apply one play-here
/// setting (reporting whether the `snapclient` program is missing), queue
/// one without waiting, stop the child and end the supervisor.
pub(crate) trait SnapclientControl {
    /// Apply a changed play-here setting and wait for the supervisor's
    /// report. Returns true when the program is missing
    /// (`io::ErrorKind::NotFound` on spawn). The wait is bounded, but it
    /// still blocks its caller, so only the ctrl reread — which owes the
    /// client the `ProgramMissing` answer — uses it.
    fn apply_setting(&self, setting: PlayHereSetting) -> bool;
    /// Queue a changed play-here setting and return at once: the setting is
    /// applied when the supervisor next reads its inbox, and a missing
    /// program is recorded by the supervisor's own log. The Tray toggle
    /// runs on the Owner's event loop, which must not wait out a supervisor
    /// inside its reconnect backoff sleep or a child stop.
    fn notify_setting(&self, setting: PlayHereSetting);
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

    fn notify_setting(&self, setting: PlayHereSetting) {
        if let Some(handle) = self.handle.as_ref() {
            handle.notify_setting(setting);
        }
    }

    fn shutdown(&mut self) {
        if let Some(handle) = self.handle.take() {
            handle.shutdown();
        }
    }
}

/// The Snapclient supervisor the role hosts (add-snapcast-service design
/// D11/D12): the Local role starts one from the saved play-here setting, and
/// the packaged `mbvd` role never starts one. A disabled Snapcast still gets
/// a supervisor, started play-here off, so no Snapclient child launches and
/// the reread that follows a re-enable has a handle to apply the saved
/// setting through.
pub(crate) fn start_for_role(
    role: crate::DaemonRole,
    setup: Option<&SnapcastSetup>,
) -> Option<Box<dyn SnapclientControl>> {
    let setting = startup_setting(role, setup, committed_enabled())?;
    Some(Box::new(RealSnapclientControl::start(setting)) as Box<dyn SnapclientControl>)
}

/// The play-here setting the Local role starts its supervisor with, or
/// `None` for a role that hosts none. This is the startup half of design D9:
/// a disabled Snapcast starts play-here off whatever the saved setup says,
/// so nothing launches.
pub(crate) fn startup_setting(
    role: crate::DaemonRole,
    setup: Option<&SnapcastSetup>,
    enabled: bool,
) -> Option<PlayHereSetting> {
    (role == crate::DaemonRole::Local).then(|| effective_setting(setup, enabled))
}

/// The play-here setting a committed setup and the committed Snapcast flag
/// imply (change `per-source-settings-pages`, design D9): a disabled
/// Snapcast is play-here off, whatever the saved setup says. The saved
/// record is only read, never changed, so re-enabling restores the saved
/// setting on the next reread.
fn effective_setting(setup: Option<&SnapcastSetup>, enabled: bool) -> PlayHereSetting {
    if enabled {
        play_here_setting(setup)
    } else {
        play_here_setting(None)
    }
}

/// The committed `[services]` Snapcast flag (change
/// `per-source-settings-pages`, design D9): every Snapclient decision here
/// starts from this one read. An unreadable config answers enabled: a file
/// that cannot be parsed is not evidence that the user disabled the Service,
/// and the reread's own setup read already answers that case
/// `StorageUnavailable`.
pub(crate) fn committed_enabled() -> bool {
    match mbv_config::committed_service_enabled(mbv_config::Service::Snapcast) {
        Ok(enabled) => enabled,
        Err(error) => {
            tracing::warn!(name: "daemon.snapclient_enabled_load.failed", target: "daemon", error = %error, "failed to read the committed Snapcast enabled flag; the Snapclient stays enabled");
            true
        }
    }
}

/// The Snapclient match the committed config implies (output-priority design
/// D7): the `on` of the setting every path here applies, for the Owner's output
/// worker. `None` when the config cannot be read, so the host keeps the match it
/// holds: an unreadable file is no evidence that the Snapclient stopped, and a
/// cleared match would reroute playback on a transient failure.
pub(crate) fn committed_match() -> Option<bool> {
    let setup = match mbv_config::committed_snapcast_setup() {
        Ok(setup) => setup,
        Err(error) => {
            tracing::warn!(name: "daemon.snapclient_match_config_load.failed", target = "daemon", error = %error, "failed to read the committed Snapcast setup for the output worker's Snapclient match");
            return None;
        }
    };
    Some(effective_setting(setup.as_ref(), committed_enabled()).on)
}

/// The play-here setting a saved Snapcast setup implies: play-here off with
/// no endpoint and no launch options when the `[snapcast]` table is absent.
/// The saved local options ride on the setting (change
/// `snapclient-local-options`, design D3), so the supervisor's whole-setting
/// comparison restarts the child when only an option changes.
pub(crate) fn play_here_setting(setup: Option<&SnapcastSetup>) -> PlayHereSetting {
    match setup {
        Some(setup) => PlayHereSetting {
            on: setup.play_here,
            address: setup.snapclient_address(),
            player: player(setup.snapclient_player),
            mixer: setup.snapclient_mixer.map(mixer),
            soundcard: setup.snapclient_soundcard.clone(),
            latency_ms: setup.snapclient_latency_ms,
            tls: setup.tls.as_ref().map(tls_options),
        },
        None => PlayHereSetting {
            on: false,
            address: String::new(),
            player: mbv_snapcast::Player::Pulse,
            mixer: None,
            soundcard: None,
            latency_ms: None,
            tls: None,
        },
    }
}

/// The supervisor-layer `Player` a saved `snapclient_player` value names. The
/// two layers each own a closed set, so the conversion is explicit rather
/// than a cross-crate dependency.
fn player(player: mbv_config::Player) -> mbv_snapcast::Player {
    match player {
        mbv_config::Player::Pulse => mbv_snapcast::Player::Pulse,
        mbv_config::Player::Alsa => mbv_snapcast::Player::Alsa,
    }
}

/// The supervisor-layer `Mixer` a saved `snapclient_mixer` value names. The
/// two layers each own a closed set, so the conversion is explicit rather
/// than a cross-crate dependency.
fn mixer(mixer: mbv_config::Mixer) -> mbv_snapcast::Mixer {
    match mixer {
        mbv_config::Mixer::Software => mbv_snapcast::Mixer::Software,
        mbv_config::Mixer::Hardware => mbv_snapcast::Mixer::Hardware,
        mbv_config::Mixer::Script => mbv_snapcast::Mixer::Script,
        mbv_config::Mixer::None => mbv_snapcast::Mixer::None,
    }
}

/// The supervisor-layer TLS options a saved setup's TLS names (change
/// `add-snapcast-wss`), converted explicitly as [`mixer`] is.
fn tls_options(tls: &mbv_config::SnapcastTls) -> mbv_snapcast::TlsOptions {
    mbv_snapcast::TlsOptions {
        ca_file: tls.ca_file.clone(),
        client_cert: tls
            .client_cert
            .as_ref()
            .map(|client| mbv_snapcast::ClientCert {
                cert_file: client.cert_file.clone(),
                key_file: client.key_file.clone(),
            }),
    }
}

/// What the Tray's Snapclient item reads from a saved setup and the
/// committed flag: whether one exists and whether it is playing here. A
/// disabled Snapcast reads off, so the item never claims a Snapclient plays
/// while the flag holds it stopped.
pub(crate) fn tray_state(setup: Option<&SnapcastSetup>, enabled: bool) -> SnapclientTrayState {
    SnapclientTrayState {
        configured: setup.is_some(),
        enabled: enabled && setup.is_some_and(|setup| setup.play_here),
    }
}

/// The Tray's Connect and Disconnect Snapclient items (change
/// `add-snapcast-service`): flip the saved play-here setting, save it, and
/// reconcile the supervisor. The flip runs as one serialized update — the
/// committed record is read and flipped under the Snapcast save lock, so a
/// concurrent preference save from the GUI lands on top of it instead of
/// one reverting the other — and the lock is taken without waiting: a lock
/// held open by a slow or hung process refuses the toggle instead of
/// blocking the Owner's event loop for as long as it stays. The supervisor
/// is queued the new setting fire-and-forget, so the event loop never
/// waits out its reconnect backoff or a child stop either; the missing-
/// program fact is the supervisor's own log. A disabled Snapcast connects
/// nothing (design D9): the toggle answers without saving or queueing, so
/// the saved record stays as it was for the next re-enable. Returns the
/// state to publish, or `None` when the Service is disabled, there is no
/// saved setup, or the update fails (the Tray keeps its last state).
pub(super) fn toggle_play_here(
    snapclient: Option<&dyn SnapclientControl>,
) -> Option<SnapclientTrayState> {
    let snapclient = snapclient?;
    let enabled = committed_enabled();
    if !enabled {
        tracing::debug!(name: "daemon.snapclient_toggle.disabled", target: "daemon", "the Snapcast Service is disabled; the tray toggle starts nothing");
        return None;
    }
    let persisted = match mbv_config::try_update_snapcast_setup(|committed| {
        committed.map(|mut next| {
            next.play_here = !next.play_here;
            next
        })
    }) {
        Ok(Some(persisted)) => persisted,
        Ok(None) => return None,
        Err(error) => {
            tracing::warn!(name: "daemon.snapclient_toggle_save.refused", target: "daemon", error = %error, "Snapclient toggle refused; the Tray keeps its last state");
            return None;
        }
    };
    snapclient.notify_setting(effective_setting(Some(&persisted), enabled));
    Some(tray_state(Some(&persisted), enabled))
}

/// Republish the Tray's Snapclient state from the saved config, after a ctrl
/// reread or a startup change. The read is the committed `[snapcast]`
/// record, the same read the reread reconciles from: a file that cannot be
/// read or parsed is an error, not "no setup" — an unreadable config must
/// not read as not configured and take the Tray's only Connect/Disconnect
/// item away exactly in the failure case, so the last published state
/// stays in place.
pub(super) fn publish_saved_state(cell: &SnapclientTrayCell) {
    let setup = match mbv_config::committed_snapcast_setup() {
        Ok(setup) => setup,
        Err(error) => {
            tracing::warn!(name: "daemon.snapclient_tray_config_load.failed", target: "daemon", error = %error, "failed to read the committed Snapcast setup for the Snapclient Tray item");
            return;
        }
    };
    cell.publish(tray_state(setup.as_ref(), committed_enabled()));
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
/// - A disabled Snapcast applies play-here off whatever the committed setup
///   says (design D9): disabling stops the Snapclient, and the saved record
///   is untouched, so re-enabling restores it on the next reread.
///
/// A config that cannot be read or parsed rejects `StorageUnavailable`: the
/// reread cannot run, and the hosted Snapclient keeps its current setting.
/// An unreadable file is not evidence that the setup was removed — a corrupt
/// unrelated section must not stop a Snapclient whose `[snapcast]` table is
/// still valid.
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
    let setup = match mbv_config::committed_snapcast_setup() {
        Ok(setup) => setup,
        Err(error) => {
            tracing::warn!(name: "daemon.snapclient_config_load.failed", target: "daemon", error = %error, "failed to read the committed Snapcast setup during the reread");
            send_to(
                ctx.reply_tx,
                &CtrlEvent::SnapclientSetupRejected {
                    revision,
                    reason: SnapclientSetupRejection::StorageUnavailable,
                },
            );
            return;
        }
    };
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
    if snapclient.apply_setting(effective_setting(Some(&setup), committed_enabled())) {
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
