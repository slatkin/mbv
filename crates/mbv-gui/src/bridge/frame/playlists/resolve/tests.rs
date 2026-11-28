//! Tests of the Playlists screen's list-act resolution
//! (`gui-component-architecture` design D7, task 3.5): one case per act the
//! screen accepts, each asserting the `GuiPlaylistsCommand` the window's own
//! press, hover, and header paths send today, and the explicit no-op the acts
//! the window runs itself resolve to.

use rstest::rstest;

use crate::bridge::frame::list::{GuiChoiceId, GuiChoiceKey, GuiRowActionId, GuiRowKey};
use crate::bridge::frame::playlists::GuiOpenPlaylist;
use crate::bridge::intent::{GuiListAct, GuiListHeaderAct};
use crate::bridge::playlists::{GuiPlaylistAction, GuiPlaylistsCommand};
use crate::gui_core::GuiListSort;

use super::*;

/// One saved playlist's frame over `id`.
fn playlist(id: &str, name: &str, item_count: u32) -> GuiPlaylistRow {
    GuiPlaylistRow {
        id: id.to_owned(),
        name: name.to_owned(),
        item_count,
    }
}

/// One item of the open playlist over `id`.
fn item(id: &str, name: &str) -> GuiPlaylistItem {
    GuiPlaylistItem {
        id: id.to_owned(),
        name: name.to_owned(),
    }
}

/// The screen's frame: two saved playlists, and the first one open to its two
/// items while `open` holds.
fn frame(open: bool) -> GuiPlaylistsFrame {
    GuiPlaylistsFrame {
        playlists: vec![playlist("pl-1", "Chill", 2), playlist("pl-2", "Focus", 0)],
        open: open.then(|| GuiOpenPlaylist {
            id: "pl-1".to_owned(),
            name: "Chill".to_owned(),
            items: vec![item("it-1", "Song"), item("it-2", "Other")],
        }),
        loading: false,
        open_loading: false,
    }
}

/// A double-click runs the row's activate path: a closed playlist opens, the
/// open playlist collapses, an item plays, and a key the frame does not hold
/// runs nothing.
#[rstest]
#[case::closed_playlist(
    false,
    GuiRowKey::new("pl-2"),
    Some(GuiPlaylistsCommand::Open {
        id: "pl-2".to_owned(),
    })
)]
#[case::open_playlist(true, GuiRowKey::new("pl-1"), Some(GuiPlaylistsCommand::Collapse))]
#[case::item(
    true,
    GuiRowKey::new("it-1"),
    Some(GuiPlaylistsCommand::ItemAction {
        id: "pl-1".to_owned(),
        item_id: "it-1".to_owned(),
        action: GuiPlaylistAction::Play,
    })
)]
#[case::unknown_key(false, GuiRowKey::new("gone"), None)]
fn activating_a_row_runs_its_activate_path(
    #[case] open: bool,
    #[case] key: GuiRowKey,
    #[case] expected: Option<GuiPlaylistsCommand>,
) {
    let command = resolve(&frame(open), &GuiListAct::Activate(key));

    assert_eq!(command, expected);
}

/// The open control's press carries the state the window wants: an open asks
/// the core to expand the playlist and a close collapses the one it holds, and
/// an item row has no open control.
#[rstest]
#[case::open(true, true, GuiRowKey::new("pl-2"), Some(GuiPlaylistsCommand::Open {
    id: "pl-2".to_owned(),
}))]
#[case::close(
    true,
    false,
    GuiRowKey::new("pl-1"),
    Some(GuiPlaylistsCommand::Collapse)
)]
#[case::item(true, true, GuiRowKey::new("it-1"), None)]
#[case::unknown_key(false, true, GuiRowKey::new("gone"), None)]
fn a_toggle_runs_the_open_control(
    #[case] open: bool,
    #[case] wanted: bool,
    #[case] key: GuiRowKey,
    #[case] expected: Option<GuiPlaylistsCommand>,
) {
    let command = resolve(&frame(open), &GuiListAct::Toggle(key, wanted));

    assert_eq!(command, expected);
}

/// The rename draft's commit names the playlist its `Field` row hangs under, and
/// a key of any other shape or one naming no held playlist runs nothing.
#[rstest]
#[case::field_row(
    GuiRowKey::new("playlist-rename:pl-1"),
    "Road Trip",
    Some(GuiPlaylistsCommand::Rename {
        id: "pl-1".to_owned(),
        name: "Road Trip".to_owned(),
    })
)]
#[case::unknown_playlist(GuiRowKey::new("playlist-rename:gone"), "Road Trip", None)]
#[case::playlist_row(GuiRowKey::new("pl-1"), "Road Trip", None)]
fn a_rename_commit_names_the_playlists_field(
    #[case] key: GuiRowKey,
    #[case] name: &str,
    #[case] expected: Option<GuiPlaylistsCommand>,
) {
    let command = resolve(&frame(true), &GuiListAct::Rename(key, name.to_owned()));

    assert_eq!(command, expected);
}

/// A hover control's press runs the whole-playlist command on a playlist row —
/// Delete raises the screen's confirmation — and the item action on an item row,
/// which offers Play and Enqueue alone.
#[rstest]
#[case::playlist_play(
    GuiRowKey::new("pl-1"),
    GuiRowActionId::Play,
    Some(GuiPlaylistsCommand::Action {
        id: "pl-1".to_owned(),
        action: GuiPlaylistAction::Play,
    })
)]
#[case::playlist_shuffle(
    GuiRowKey::new("pl-1"),
    GuiRowActionId::Shuffle,
    Some(GuiPlaylistsCommand::Action {
        id: "pl-1".to_owned(),
        action: GuiPlaylistAction::Shuffle,
    })
)]
#[case::playlist_delete(
    GuiRowKey::new("pl-1"),
    GuiRowActionId::Delete,
    Some(GuiPlaylistsCommand::Delete {
        id: "pl-1".to_owned(),
    })
)]
#[case::item_play(
    GuiRowKey::new("it-1"),
    GuiRowActionId::Play,
    Some(GuiPlaylistsCommand::ItemAction {
        id: "pl-1".to_owned(),
        item_id: "it-1".to_owned(),
        action: GuiPlaylistAction::Play,
    })
)]
#[case::item_enqueue(
    GuiRowKey::new("it-2"),
    GuiRowActionId::Enqueue,
    Some(GuiPlaylistsCommand::ItemAction {
        id: "pl-1".to_owned(),
        item_id: "it-2".to_owned(),
        action: GuiPlaylistAction::Enqueue,
    })
)]
#[case::item_shuffle(GuiRowKey::new("it-1"), GuiRowActionId::Shuffle, None)]
#[case::item_delete(GuiRowKey::new("it-1"), GuiRowActionId::Delete, None)]
#[case::unknown_key(GuiRowKey::new("gone"), GuiRowActionId::Play, None)]
fn a_row_action_runs_the_rows_control(
    #[case] key: GuiRowKey,
    #[case] action: GuiRowActionId,
    #[case] expected: Option<GuiPlaylistsCommand>,
) {
    let command = resolve(&frame(true), &GuiListAct::RowAction(key, action));

    assert_eq!(command, expected);
}

/// The header's Refresh reloads the saved list in place, and the list paints no
/// sort control and no tree control.
#[rstest]
#[case::refresh(
    GuiListHeaderAct::Refresh,
    Some(GuiPlaylistsCommand::Refresh { id: None })
)]
#[case::sort(GuiListHeaderAct::Sort(GuiListSort::Title), None)]
#[case::expand_all(GuiListHeaderAct::ExpandAll, None)]
#[case::collapse_all(GuiListHeaderAct::CollapseAll, None)]
fn the_headers_presses_run_the_screens_controls(
    #[case] act: GuiListHeaderAct,
    #[case] expected: Option<GuiPlaylistsCommand>,
) {
    let command = resolve(&frame(true), &GuiListAct::Header(act));

    assert_eq!(command, expected);
}

/// The acts the window runs itself run nothing: the press picks the row, the
/// menu press opens the row's menu at the pointer, the screen paints no
/// dropdown, and the rows-in-view report belongs to LIST BASE (design D3).
#[rstest]
#[case::press(GuiListAct::Press(GuiRowKey::new("pl-1")))]
#[case::menu(GuiListAct::Menu(GuiRowKey::new("pl-1")))]
#[case::choose(GuiListAct::Choose(GuiChoiceId::new("view"), GuiChoiceKey::new("all")))]
#[case::rows_in_view(GuiListAct::RowsInView(vec![GuiRowKey::new("pl-1")]))]
fn the_window_acts_send_no_command(#[case] act: GuiListAct) {
    let command = resolve(&frame(true), &act);

    assert_eq!(command, None);
}
