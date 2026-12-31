//! The group album fetch's own tests (add-subsonic-service row 3.3): the event
//! one Emby fetch sends, which names the library and carries neutral rows.

use super::fetch::group_albums_event;
use crate::app::state::library_fetch_events::LibraryFetchEvent;
use mbv_emby_model::EmbyItem;
use mbv_emby_model::test_support::make_item;
use mbv_music_model::MusicService;
use mbv_music_model::{MusicAlbum, MusicLibraryRef};

mod filesystem;
mod shape;
mod subsonic;

fn music_library() -> MusicLibraryRef {
    MusicLibraryRef {
        service: MusicService::Emby,
        library_id: "lib-music".into(),
    }
}

fn album_item(id: &str, name: &str, artist: &str, year: u32) -> EmbyItem {
    let mut item = make_item(name, "MusicAlbum");
    item.id = id.into();
    item.artist = artist.into();
    item.production_year = year;
    item
}

fn landed_rows(event: LibraryFetchEvent) -> Vec<MusicAlbum> {
    match event {
        LibraryFetchEvent::GroupAlbums { result, .. } => {
            result.expect("the group album event carries its rows")
        }
        _ => panic!("the landed event is not a group album result"),
    }
}

#[test]
fn the_group_albums_event_names_the_library_and_its_slot() {
    let event = group_albums_event(2, music_library(), "grp-hiphop".into(), Ok(Vec::new()));

    assert!(matches!(
        event,
        LibraryFetchEvent::GroupAlbums { lib_idx: 2, ref library, ref group_id, .. }
            if *library == music_library() && group_id == "grp-hiphop"
    ));
}

#[test]
fn the_group_albums_event_maps_the_items_to_neutral_rows() {
    let event = group_albums_event(
        0,
        music_library(),
        "grp-hiphop".into(),
        Ok(vec![album_item("alb-1", "3 Feet High", "De La Soul", 1989)]),
    );

    assert_eq!(
        landed_rows(event),
        vec![MusicAlbum {
            id: "alb-1".into(),
            name: "3 Feet High".into(),
            artist: "De La Soul".into(),
            artist_refs: Vec::new(),
            year: 1989,
            child_count: None,
            cover_id: None,
        }]
    );
}
