//! The album-only override set keys each library by its Service and ID (change
//! `close-music-model-seam`, task 3.3, design D4). An override of a Subsonic
//! folder never reaches an Emby library with an equal ID, and clearing the
//! Subsonic catalog never ends an Emby library's override.

use crate::app::config::TestStateDirGuard;
use crate::app::tests::make_app_stub;
use crate::app::{App, LibraryTab};
use mbv_emby_model::test_support::make_item;
use mbv_music_model::{MusicLibraryRef, MusicService};
use mbv_subsonic::MusicFolder;

/// The ID an Emby library and a Subsonic folder share.
const SHARED_ID: &str = "shared-1";

/// The configured grouped shape the Emby library browses by.
const CONFIGURED: [&str; 2] = ["group", "album"];

fn emby_library(library_id: &str) -> MusicLibraryRef {
    MusicLibraryRef {
        service: MusicService::Emby,
        library_id: library_id.to_owned(),
    }
}

fn subsonic_folder(library_id: &str) -> MusicLibraryRef {
    MusicLibraryRef {
        service: MusicService::Subsonic,
        library_id: library_id.to_owned(),
    }
}

/// Hold one Emby library whose ID is `SHARED_ID` under the configured shape,
/// and return its library index.
fn app_with_shared_emby_library() -> (App, usize) {
    let mut app = make_app_stub();
    app.seed_music_levels_for_test(&CONFIGURED);
    let mut item = make_item("Music", "CollectionFolder");
    item.id = SHARED_ID.into();
    app.push_library_for_test(LibraryTab::new(item));
    (app, 0)
}

#[test]
fn an_album_only_subsonic_folder_leaves_an_emby_library_with_an_equal_id_in_its_shape() {
    let (mut app, lib_idx) = app_with_shared_emby_library();
    app.set_library_music_album_only(&subsonic_folder(SHARED_ID));

    assert_eq!(app.music_levels_for(lib_idx), CONFIGURED);
}

#[test]
fn clearing_the_subsonic_catalog_keeps_the_album_only_shape_of_an_emby_library_with_an_equal_id() {
    let _guard = TestStateDirGuard::new();
    let (mut app, lib_idx) = app_with_shared_emby_library();
    app.subsonic_runtime.folders = vec![MusicFolder {
        id: SHARED_ID.into(),
        name: None,
    }];
    app.set_library_music_album_only(&emby_library(SHARED_ID));
    app.set_library_music_album_only(&subsonic_folder(SHARED_ID));

    app.clear_subsonic_catalog();

    assert_eq!(app.music_levels_for(lib_idx), ["album"]);
}
