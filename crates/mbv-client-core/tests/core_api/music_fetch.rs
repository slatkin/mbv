//! The shared Music flow's group album landing (add-subsonic-service row 3.3):
//! a landed list replaces the held one, and a failed fetch keeps the list the
//! store already holds.

use mbv_client_core::{GroupAlbumsLanding, music_group_albums_landing};
use mbv_emby::EmbyError;
use mbv_music_model::MusicAlbum;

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

#[test]
fn a_failed_refetch_keeps_the_held_list() {
    let held = [album("alb-1", "3 Feet High")];

    let landing = music_group_albums_landing(Some(&held), Err(EmbyError::resolve("offline")));

    assert!(matches!(landing, GroupAlbumsLanding::KeepHeld(_)));
}

#[test]
fn a_failed_first_fetch_holds_no_list() {
    let landing = music_group_albums_landing(None, Err(EmbyError::resolve("offline")));

    assert!(matches!(landing, GroupAlbumsLanding::Failed(_)));
}
