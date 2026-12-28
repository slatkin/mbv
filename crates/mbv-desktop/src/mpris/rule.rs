//! The publishing rule for the followed player (design D3): whether the local
//! Owner publishes the Player owner it follows under its own MPRIS bus name.
//!
//! Kept pure and free of D-Bus so it is unit-tested without a bus: test builds
//! must never claim an MPRIS name on the real session bus (issue #757).

use mbv_ctrl::player::PlayerStatus;

/// Whether the local Owner publishes the followed player.
///
/// The followed player is published while it is loaded and the local player is
/// not playing: a playing local player wins, and a paused local player yields
/// to the followed one. `None` -- no live link to a Player owner -- publishes
/// nothing.
#[must_use]
pub fn remote_publishes(remote: Option<&PlayerStatus>, local: &PlayerStatus) -> bool {
    let Some(remote) = remote else {
        return false;
    };
    remote.active && !is_playing(local)
}

/// Whether the status reports playback that is running, not merely loaded.
fn is_playing(status: &PlayerStatus) -> bool {
    status.active && !status.paused
}
