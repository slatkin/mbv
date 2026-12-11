//! The Emby page's Library layout pick (change
//! `unify-service-setup-lifecycle`, design D9): the layout a Save carries lands
//! in `[emby.music]` levels, and the Emby Music libraries browse in the shape
//! it names with no restart.

use crate::app::AlbumIndexState;
use crate::app::config::TestStateDirGuard;
use crate::app::tests::render_fixtures::make_music_group_app;
use crate::forms::{LAYOUT_ALBUM_ONLY, levels_for_layout};

/// Contract (change `unify-service-setup-lifecycle` design D9; spec
/// `service-library-config` *Emby library settings live under the emby table*):
/// the layout a Save carries becomes the shape the Music libraries browse by,
/// and the browse levels and album index the old shape built go with it. The
/// shape outlives the process.
#[test]
fn a_layout_save_writes_the_emby_levels_and_drops_the_old_shape() {
    let _guard = TestStateDirGuard::new();
    let mut app = make_music_group_app();
    app.album_indexes
        .insert("lib-music".to_owned(), AlbumIndexState::Unavailable);

    app.commit_emby_layout(levels_for_layout(LAYOUT_ALBUM_ONLY));

    let album_only = vec!["album".to_owned()];
    assert_eq!(app.config.lock().unwrap().music_levels, album_only);
    assert_eq!(
        mbv_config::load_config()
            .expect("the saved configuration parses")
            .music_levels,
        album_only,
        "the layout outlives the process"
    );
    assert_eq!(
        app.music_levels, album_only,
        "the Music libraries list into the new shape with no restart"
    );
    assert!(
        app.libs[0].nav_stack.is_empty(),
        "the browse levels of the old shape are dropped"
    );
    assert!(
        !app.album_indexes.contains_key("lib-music"),
        "the album index of the old shape is dropped"
    );
}

/// Contract (change `unify-service-setup-lifecycle` design D9): a Save that
/// names the layout already in force writes nothing it can lose, so the browse
/// levels and the album index the libraries hold stay.
#[test]
fn a_layout_save_of_the_shape_in_force_keeps_the_listings() {
    let _guard = TestStateDirGuard::new();
    let mut app = make_music_group_app();
    app.album_indexes
        .insert("lib-music".to_owned(), AlbumIndexState::Unavailable);
    app.config.lock().unwrap().music_levels = app.music_levels.clone();

    app.commit_emby_layout(levels_for_layout("group,album"));

    assert_eq!(
        app.libs[0].nav_stack.len(),
        2,
        "the browse levels of the shape in force stay"
    );
    assert!(
        app.album_indexes.contains_key("lib-music"),
        "the album index of the shape in force stays"
    );
}
