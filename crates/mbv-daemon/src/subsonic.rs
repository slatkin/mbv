use super::SubsonicOwnerContext;
use mbv_player::Player;
use std::sync::mpsc;

/// The hook a rejected Subsonic credential reaches on the local playback route
/// (design D5a of `mbvd-queue-credentials`): it reports the kind to the owner's
/// event loop, which reports it to the Clients and drops that runtime. The Cast
/// route uses the same hook (`cast/progress.rs`), and the Local role's handler
/// ignores the event, so a Local owner installs it too.
pub(crate) fn rejection_hook(
    merged_tx: &mpsc::Sender<crate::DaemonEvent>,
) -> mbv_player::ScrobbleRejectionHook {
    let rejection_tx = merged_tx.clone();
    std::sync::Arc::new(move || {
        crate::send_credential_rejection(&rejection_tx, mbv_queue::ServiceKind::Subsonic);
    })
}

/// Install (or clear) the daemon player's Subsonic context from the owner
/// runtime, so an admitted track's stream request is built from the owner's
/// setup and credential when its slot is prepared (change
/// `add-subsonic-service`, design D11). The runtime's carried auth is the one
/// credential the player sees (design D5). A missing runtime or an incomplete
/// setup clears the context, which makes a track slot fail preparation instead
/// of loading a stream with a stale setup.
///
/// The installed context also carries the rejection hook, so a track that the
/// Service rejects during local playback reaches the owner instead of only the
/// player's log (design D5a).
pub(super) fn install_daemon_subsonic_context(
    player: &Player,
    runtime: Option<&SubsonicOwnerContext>,
    merged_tx: &mpsc::Sender<crate::DaemonEvent>,
) {
    let Some(runtime) = runtime else {
        player.update_subsonic_context(None);
        return;
    };
    let Some(context) = mbv_player::SubsonicPlayerContext::new(
        runtime.generation,
        runtime.setup.clone(),
        runtime.auth.clone(),
        Some(rejection_hook(merged_tx)),
    ) else {
        player.update_subsonic_context(None);
        return;
    };
    player.update_subsonic_context(Some(context));
}
