//! The shared Music flow's group album landing (add-subsonic-service row 3.3):
//! a landed list replaces the held one, and a failed fetch keeps the list the
//! store already holds. The rule names no Service, so the same landing holds
//! for each Service's own failure (row 9.2).

use mbv_client_core::{GroupAlbumsLanding, MusicFetchError, music_group_albums_landing};
use mbv_emby::EmbyError;
use mbv_music_model::MusicAlbum;
use mbv_subsonic::SubsonicError;

fn album(id: &str, name: &str) -> MusicAlbum {
    MusicAlbum {
        id: id.into(),
        name: name.into(),
        artist: "De La Soul".into(),
        artist_refs: Vec::new(),
        year: 1989,
        child_count: None,
        cover_id: None,
    }
}

fn emby_failure() -> MusicFetchError {
    MusicFetchError::Emby(EmbyError::resolve("offline"))
}

fn subsonic_failure() -> MusicFetchError {
    MusicFetchError::Subsonic(SubsonicError::Unreachable)
}

#[test]
fn a_failed_refetch_keeps_the_held_list() {
    let held = [album("alb-1", "3 Feet High")];

    let landing = music_group_albums_landing(Some(&held), Err(emby_failure()));

    assert!(matches!(landing, GroupAlbumsLanding::KeepHeld(_)));
}

#[test]
fn a_failed_first_fetch_holds_no_list() {
    let landing = music_group_albums_landing(None, Err(emby_failure()));

    assert!(matches!(landing, GroupAlbumsLanding::Failed(_)));
}

/// Contract (spec `subsonic-music-library`, *Refresh reloads the shown
/// content*): a failed Subsonic listing keeps the album list the destination
/// already shows, exactly as a failed Emby listing does.
#[test]
fn a_failed_subsonic_listing_keeps_the_held_list() {
    let held = [album("alb-1", "3 Feet High")];

    let landing = music_group_albums_landing(Some(&held), Err(subsonic_failure()));

    assert!(matches!(landing, GroupAlbumsLanding::KeepHeld(_)));
}
