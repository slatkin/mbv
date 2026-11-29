use super::{BrowseLevel, LibraryTab, TabSelection};
use crate::app::state::app_struct::LevelFillState;
use crate::app::state::events::LibEvent;
use crate::app::tests::make_app_stub;
use mbv_emby_model::EmbyItem;
use mbv_emby_model::test_support::make_item;
use mbv_ui_model::browse::BrowseResting;
use mbv_ui_model::browse::ServerRows;
use std::time::Duration;

fn make_music_album_level(albums: Vec<EmbyItem>) -> BrowseLevel {
    BrowseLevel {
        rows: ServerRows::complete(0),
        parent_id: "group-0".into(),
        title: "Alpha".into(),
        items: albums,

        resting: BrowseResting::new(0, 0),
        item_types: None,
        unplayed_only: false,
        sort_by: "SortName".into(),
        sort_order: "Ascending".into(),
        loading: false,
        all_items: None,
        letter_filter: None,
        tv_content_mode: None,
        music_grouping: None,
    }
}

fn make_group_level() -> BrowseLevel {
    let mut group = make_item("Alpha", "MusicArtist");
    group.id = "group-0".into();
    group.is_folder = true;
    BrowseLevel {
        rows: ServerRows::new(1),
        parent_id: "lib-music".into(),
        title: "Music".into(),
        items: vec![group],

        resting: BrowseResting::new(0, 0),
        item_types: None,
        unplayed_only: false,
        sort_by: "SortName".into(),
        sort_order: "Ascending".into(),
        loading: false,
        all_items: None,
        letter_filter: None,
        tv_content_mode: None,
        music_grouping: None,
    }
}
fn make_music_library_tab() -> LibraryTab {
    let mut library = make_item("Music", "CollectionFolder");
    library.id = "lib-music".into();
    library.is_folder = true;
    library.collection_type = "music".into();
    LibraryTab::new(library)
}

fn make_untagged_album(id: &str) -> EmbyItem {
    let mut album = make_item("Unknown Album", "MusicAlbum");
    album.id = id.into();
    album
}

fn make_music_app(albums: Vec<EmbyItem>) -> super::App {
    let mut app = make_app_stub();
    app.tab = TabSelection::EmbyLibrary(0);
    app.music_levels = vec!["group".into(), "album".into()];

    app.libs.push(LibraryTab {
        nav_stack: vec![make_group_level(), make_music_album_level(albums)],
        ..make_music_library_tab()
    });
    app
}

fn effective_levels(app: &super::App, lib_idx: usize) -> Vec<&str> {
    app.music_levels_for(lib_idx)
        .iter()
        .map(String::as_str)
        .collect()
}

mod candidate_state;

#[test]
fn an_album_only_override_ignores_a_configured_group_level() {
    let mut app = make_music_app(vec![make_untagged_album("alb-1")]);
    app.set_library_music_album_only("lib-music");

    assert_eq!(effective_levels(&app, 0), ["album"]);
    assert!(app.is_grouped_music_library(0));
    assert_eq!(
        crate::app::dispatch::music::grouped_music_depth(app.music_levels_for(0)),
        2
    );
    assert_eq!(
        app.implicit_music_group(0).map(|group| group.id),
        Some("lib-music".into())
    );
}

#[test]
fn an_unset_library_keeps_its_configured_shape() {
    let app = make_music_app(vec![make_untagged_album("alb-1")]);

    assert_eq!(effective_levels(&app, 0), ["group", "album"]);
    assert!(app.is_grouped_music_library(0));
    assert!(app.implicit_music_group(0).is_none());
}

#[test]
fn album_only_levels_present_the_library_as_one_implicit_group() {
    let mut app = make_app_stub();
    app.seed_music_levels_for_test(&["album"]);
    app.push_library_for_test(make_music_library_tab());
    assert!(app.is_grouped_music_library(0));

    let mut root = make_music_album_level(vec![make_item("Some Album", "MusicAlbum")]);
    root.parent_id = "lib-music".into();
    app.install_implicit_music_group_root(0, &mut root);
    assert_eq!(root.items.len(), 1);
    assert_eq!(root.items[0].id, "lib-music");
    assert_eq!(root.items[0].name, "Music");

    let mut album_level = make_music_album_level(vec![make_item("Some Album", "MusicAlbum")]);
    album_level.parent_id = "lib-music".into();
    app.libs[0].nav_stack = vec![root, album_level];
    assert!(app.is_music_group_view(0));
}

#[test]
fn an_album_only_override_disables_recursive_album_search() {
    let mut app = make_music_app(vec![make_untagged_album("alb-1")]);
    assert!(app.recursive_album_search_enabled(0));

    app.set_library_music_album_only("lib-music");

    assert!(!app.recursive_album_search_enabled(0));
}

#[test]
fn an_album_only_override_reads_the_album_level_at_the_implicit_group_depth() {
    let mut app = make_music_app(vec![make_untagged_album("alb-1")]);
    app.music_levels = vec!["group".into(), "group".into(), "album".into()];
    assert!(!app.is_viewing_album_folders(0));

    app.set_library_music_album_only("lib-music");

    assert!(app.is_viewing_album_folders(0));
}

#[test]
fn the_by_id_resolver_applies_an_album_only_override() {
    let mut app = make_music_app(vec![make_untagged_album("alb-1")]);
    app.set_library_music_album_only("lib-music");

    let levels: Vec<&str> = app
        .music_levels_for_library("lib-music")
        .iter()
        .map(String::as_str)
        .collect();

    assert_eq!(levels, ["album"]);
}
