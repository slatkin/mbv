//! Tests of the Playlists screen's neutral list frame
//! (`gui-component-architecture` design D6, task 2.10): the saved playlists and
//! the open playlist's items become one tree `GuiListFrame`, with a row per
//! role the screen emits — a playlist `Root`, an item `Leaf`, and the rename
//! draft's `Field` row — and the empty list's one notice. The tests read the
//! frame the projection mints from `App` data, so they guard the mapping and
//! not a hand-built frame.

use super::*;
use crate::bridge::frame::list::{
    GuiListFrame, GuiListNoticeKind, GuiListRowFrame, GuiListShape, GuiMetaKindFrame,
    GuiMetaSegmentFrame, GuiRowActionId, GuiRowRole,
};
use crate::bridge::frame::playlists::GuiPlaylistsFrame;

/// The screen's neutral list frame over `core`'s projection, as the window's
/// Playlists section carries it.
fn list_frame(core: &crate::gui_core::GuiCore) -> GuiListFrame {
    GuiPlaylistsFrame::build(core)
        .expect("the screen is open")
        .list_frame()
}

/// The row `key` names, in paint order.
fn row<'a>(frame: &'a GuiListFrame, key: &str) -> &'a GuiListRowFrame {
    frame
        .rows
        .iter()
        .find(|row| row.key.as_str() == key)
        .unwrap_or_else(|| panic!("the list holds no row {key}"))
}

/// The playlist a test expands, with the items it holds.
struct OpenPlaylist<'a> {
    id: &'a str,
    name: &'a str,
    items: &'a [(&'a str, &'a str)],
}

/// An open Playlists screen over a stub `App` holding the playlist `list`, with
/// `open` expanded to its items.
fn playlists_core(
    list: &[(&str, &str, u32)],
    open: Option<OpenPlaylist<'_>>,
) -> crate::gui_core::GuiCore {
    let mut app = make_app_stub();
    app.seed_playlists_for_test(
        list.iter()
            .map(|(id, name, count)| playlist_item(id, name, *count))
            .collect(),
    );
    if let Some(open) = open {
        app.seed_open_playlist_for_test(
            playlist_item(open.id, open.name, 0),
            open.items
                .iter()
                .map(|(item_id, item_name)| playlist_item(item_id, item_name, 0))
                .collect(),
        );
    }
    let mut core = crate::gui_core::GuiCore::new(app);
    core.open_gui_playlists();
    core
}

/// One Emby item of `id`, `name`, and `count` children: the shape the playlists
/// and their items arrive in.
fn playlist_item(id: &str, name: &str, count: u32) -> EmbyItem {
    let mut item = make_item(name, "Playlist");
    item.id = id.to_string();
    item.child_count = Some(count);
    item
}

/// A playlist row (design D6): the tree's top-level row, whose item count
/// paints the trailing cell as a count, which opens to show its items, and
/// whose hover offers Play, Enqueue, and Shuffle plus its own toggle.
#[test]
fn a_playlist_paints_a_root_row_with_its_count() {
    let core = playlists_core(&[("pl-1", "Road Trip", 12)], None);

    let frame = list_frame(&core);

    assert_eq!(frame.shape, GuiListShape::Tree);
    let playlist = row(&frame, "pl-1");
    assert_eq!(playlist.role, GuiRowRole::Root);
    assert_eq!(playlist.depth, 0);
    assert_eq!(playlist.cells.title, "Road Trip");
    assert_eq!(playlist.cells.subtitle, None);
    assert_eq!(
        playlist.cells.trailing,
        Some(GuiMetaSegmentFrame {
            text: "12".to_owned(),
            kind: GuiMetaKindFrame::Count,
        })
    );
    assert!(playlist.expandable, "a playlist opens to show its items");
    assert_eq!(
        playlist.hover_actions.actions,
        vec![
            GuiRowActionId::Play,
            GuiRowActionId::Enqueue,
            GuiRowActionId::Shuffle,
        ]
    );
    assert!(playlist.hover_actions.toggle);
    assert_eq!(playlist.play, None, "a playlist carries no play state");
    assert_eq!(playlist.art, None, "a playlist row paints no art");
}

/// An item of the open playlist (design D6): a `Leaf` at the first depth under
/// its playlist, keyed by the item's own Emby id, with no art, no play state,
/// and Play and Enqueue on hover.
#[test]
fn an_item_paints_a_leaf_row_under_the_open_playlist() {
    let core = playlists_core(
        &[("pl-1", "Road Trip", 2), ("pl-2", "Focus", 0)],
        Some(OpenPlaylist {
            id: "pl-1",
            name: "Road Trip",
            items: &[("it-1", "First"), ("it-2", "Second")],
        }),
    );

    let frame = list_frame(&core);

    let keys: Vec<&str> = frame.rows.iter().map(|row| row.key.as_str()).collect();
    let second = keys
        .iter()
        .position(|key| *key == "it-2")
        .expect("the open playlist's second item is a row");
    assert_eq!(
        keys[second - 1],
        "it-1",
        "the items follow one another under the open playlist"
    );
    let item = row(&frame, "it-2");
    assert_eq!(item.role, GuiRowRole::Leaf);
    assert_eq!(item.depth, 1);
    assert_eq!(item.cells.title, "Second");
    assert_eq!(item.cells.trailing, None);
    assert!(!item.expandable);
    assert_eq!(item.art, None);
    assert_eq!(item.play, None, "an item carries no play state");
    assert_eq!(
        item.hover_actions.actions,
        vec![GuiRowActionId::Play, GuiRowActionId::Enqueue],
        "an item's hover leaves out Shuffle"
    );
    assert!(!item.hover_actions.toggle);
}

/// The rename draft's row (design D6): a `Field` row at the item depth directly
/// under each playlist, keyed `playlist-rename:{id}`, which paints no cell, no
/// press, and no hover control. The draft's text and its open state are the
/// window's list state, so the row carries none.
#[test]
fn each_playlist_carries_the_rename_fields_row() {
    let core = playlists_core(&[("pl-1", "Road Trip", 0), ("pl-2", "Focus", 0)], None);

    let frame = list_frame(&core);

    let keys: Vec<&str> = frame.rows.iter().map(|row| row.key.as_str()).collect();
    assert_eq!(
        keys,
        [
            "pl-1",
            "playlist-rename:pl-1",
            "pl-2",
            "playlist-rename:pl-2"
        ]
    );
    let field = row(&frame, "playlist-rename:pl-2");
    assert_eq!(field.role, GuiRowRole::Field);
    assert_eq!(field.depth, 1);
    assert_eq!(field.cells.title, "");
    assert_eq!(field.cells.trailing, None);
    assert_eq!(field.art, None);
    assert!(!field.expandable);
    assert_eq!(field.hover_actions.actions, Vec::new());
}

/// A saved list holding no playlist paints the empty line, in place of the
/// rows, as the screen paints it today (design D6).
#[test]
fn an_empty_saved_list_paints_the_empty_notice() {
    let core = playlists_core(&[], None);

    let frame = list_frame(&core);

    assert!(frame.rows.is_empty());
    let notice = frame.notice.expect("an empty list paints a line");
    assert_eq!(notice.kind, GuiListNoticeKind::Empty);
    assert_eq!(notice.text, "No saved playlists");
}
