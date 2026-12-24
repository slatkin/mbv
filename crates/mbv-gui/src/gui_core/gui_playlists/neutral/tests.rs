//! Tests of the Playlists screen's neutral list frame (design D6): the tree's
//! identity, the row keys and roles that name a playlist, its items, and its
//! rename field, and the one notice's state. The fixtures build the projection
//! directly, so no Service, worker, or transport runs.

use super::*;
use crate::gui_core::GuiOpenPlaylistProjection;
use rstest::rstest;

/// One fixture item: its id and name.
type PlaylistItem<'a> = (&'a str, &'a str);

/// One fixture open playlist: its id, name, and items.
type OpenPlaylist<'a> = (&'a str, &'a str, &'a [PlaylistItem<'a>]);

/// The neutral frame over `playlists`, the optional open playlist and its
/// items, and the saved list's loading fact.
fn frame_of(
    playlists: &[(&str, &str, u32)],
    open: Option<OpenPlaylist<'_>>,
    loading: bool,
) -> GuiListFrame {
    let projection = GuiPlaylistsProjection {
        playlists: playlists
            .iter()
            .map(|(id, name, item_count)| GuiPlaylistRowProjection {
                id: (*id).to_owned(),
                name: (*name).to_owned(),
                item_count: *item_count,
            })
            .collect(),
        open: open.map(|(id, name, items)| GuiOpenPlaylistProjection {
            id: id.to_owned(),
            name: name.to_owned(),
            items: items
                .iter()
                .map(|(id, name)| GuiPlaylistItemProjection {
                    id: (*id).to_owned(),
                    name: (*name).to_owned(),
                })
                .collect(),
        }),
        selected: None,
        loading,
        open_loading: false,
    };
    list_frame(&projection, None)
}

/// Contract (design D6): the frame is one tree keyed by the screen's list id;
/// each saved playlist is a `Root` row keyed by its stable id, the open
/// playlist's items are `Leaf` rows at depth one keyed by their stable item id
/// beneath it, and each playlist carries the rename `Field` row keyed by its
/// id.
#[test]
fn the_tree_keys_the_playlists_their_items_and_their_rename_fields_by_id() {
    let frame = frame_of(
        &[("p1", "Road trip", 2), ("p2", "Quiet", 0)],
        Some(("p1", "Road trip", &[("i1", "First"), ("i2", "Second")])),
        false,
    );

    assert_eq!(frame.id, list_id());
    assert_eq!(frame.shape, GuiListShape::Tree);
    let rows: Vec<(&str, GuiRowRole, usize)> = frame
        .rows
        .iter()
        .map(|row| (row.key.as_str(), row.role, row.depth))
        .collect();
    assert_eq!(
        rows,
        [
            ("p1", GuiRowRole::Root, 0),
            (rename_field_key("p1").as_str(), GuiRowRole::Field, 1),
            ("i1", GuiRowRole::Leaf, 1),
            ("i2", GuiRowRole::Leaf, 1),
            ("p2", GuiRowRole::Root, 0),
            (rename_field_key("p2").as_str(), GuiRowRole::Field, 1),
        ]
    );
}

/// Contract (design D6): item rows hang only under a saved playlist row, so an
/// open playlist the saved list no longer holds contributes no row.
#[test]
fn an_open_playlist_the_saved_list_does_not_hold_contributes_no_item_row() {
    let frame = frame_of(
        &[("p2", "Quiet", 0)],
        Some(("gone", "Gone", &[("i1", "First")])),
        false,
    );

    assert!(
        !frame.rows.iter().any(|row| row.key.as_str() == "i1"),
        "no item row paints without the saved playlist row it hangs under"
    );
}

/// Contract (design D6): a list holding no row paints the loading notice while
/// its saved fetch is out, else the empty notice.
#[rstest]
#[case::loading(true, GuiListNoticeKind::Loading)]
#[case::empty(false, GuiListNoticeKind::Empty)]
fn a_list_holding_no_row_paints_its_notice(#[case] loading: bool, #[case] kind: GuiListNoticeKind) {
    let frame = frame_of(&[], None, loading);

    assert!(frame.rows.is_empty());
    assert_eq!(frame.notice.map(|notice| notice.kind), Some(kind));
}
