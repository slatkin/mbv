use super::SubsonicOwnerContext;
use mbv_player::Player;

/// Install (or clear) the daemon player's Subsonic context from the owner
/// runtime, so an admitted track's stream request is built from the owner's
/// setup and credential when its slot is prepared (change
/// `add-subsonic-service`, design D11). A missing runtime, a missing Service
/// secret, or an incomplete setup clears the context, which makes a track slot
/// fail preparation instead of loading a stream with a stale setup.
pub(super) fn install_daemon_subsonic_context(
    player: &Player,
    runtime: Option<&SubsonicOwnerContext>,
) {
    let Some(runtime) = runtime else {
        player.update_subsonic_context(None);
        return;
    };
    let Some(credential) = mbv_config::load_service_secret(mbv_queue::ServiceKind::Subsonic) else {
        player.update_subsonic_context(None);
        return;
    };
    let Some(context) = mbv_player::SubsonicPlayerContext::new(
        runtime.generation,
        runtime.setup.clone(),
        mbv_subsonic::SubsonicAuth::Password(credential),
    ) else {
        player.update_subsonic_context(None);
        return;
    };
    player.update_subsonic_context(Some(context));
}
