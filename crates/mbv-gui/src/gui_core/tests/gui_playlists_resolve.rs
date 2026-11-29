//! Tests of the Playlists screen's neutral list acts (gui-component-architecture
//! design D7, task 13.15): the core resolves an act keyed by a row's stable
//! identity to the command the screen's own press, hover, and field paths send.
//! The stub `App` holds the saved playlists and the open playlist, so no
//! request leaves the process.

use super::*;
use crate::bridge::frame::list::{GuiRowActionId, GuiRowKey};
use crate::bridge::intent::GuiListAct;
use crate::gui_core::rename_field_key;
use rstest::rstest;

/// The command the Playlists screen resolves `act` to, over a stub `App` whose
/// saved list holds two playlists and whose open playlist is `pl-fav` with one
/// item.
fn resolved(act: &GuiListAct) -> Option<GuiPlaylistsCommand> {
    let mut app = make_app_stub();
    app.seed_playlists_for_test(vec![
        saved_playlist("pl-fav", "Favourites"),
        saved_playlist("pl-mix", "Road Mix"),
    ]);
    app.seed_open_playlist_for_test(
        saved_playlist("pl-fav", "Favourites"),
        vec![saved_item("trk-1", "Shake Your Rump")],
    );
    with_stub_gui(&mut app, |core| {
        core.open_gui_playlists();
        core.resolve_playlists_list(act)
    })
}

fn saved_playlist(id: &str, name: &str) -> EmbyItem {
    let mut item = make_item(name, "Playlist");
    item.id = id.to_string();
    item
}

fn saved_item(id: &str, name: &str) -> EmbyItem {
    let mut item = make_item(name, "Audio");
    item.id = id.to_string();
    item
}

/// Contract (design D7): the open control expands a closed playlist and
/// collapses the one the core holds open; a double-click on an item row plays
/// that item through the open playlist; and a rename field's commit renames the
/// playlist the field hangs under.
#[rstest]
#[case::toggle_closed_playlist(
    GuiListAct::Toggle(GuiRowKey::new("pl-mix"), true),
    Some(GuiPlaylistsCommand::Open {
        id: "pl-mix".to_string(),
    }),
)]
#[case::toggle_open_playlist(
    GuiListAct::Toggle(GuiRowKey::new("pl-fav"), false),
    Some(GuiPlaylistsCommand::Collapse)
)]
#[case::activate_open_playlist(
    GuiListAct::Activate(GuiRowKey::new("pl-fav")),
    Some(GuiPlaylistsCommand::Collapse)
)]
#[case::activate_item(
    GuiListAct::Activate(GuiRowKey::new("trk-1")),
    Some(GuiPlaylistsCommand::ItemAction {
        id: "pl-fav".to_string(),
        item_id: "trk-1".to_string(),
        action: mbv_ui_msg::MusicTreeAction::Play,
    }),
)]
#[case::rename_commit(
    GuiListAct::Rename(rename_field_key("pl-mix"), "Night Drive".to_string()),
    Some(GuiPlaylistsCommand::Rename {
        id: "pl-mix".to_string(),
        name: "Night Drive".to_string(),
    }),
)]
fn playlists_list_acts_resolve_to_the_commands_their_rows_run(
    #[case] act: GuiListAct,
    #[case] expected: Option<GuiPlaylistsCommand>,
) {
    assert_eq!(resolved(&act), expected);
}

/// Contract (design D7): an act that names no row the carried frame holds, or a
/// control the row does not offer, runs nothing.
#[rstest]
#[case::activate_missing_row(GuiListAct::Activate(GuiRowKey::new("pl-gone")))]
#[case::delete_item_row(GuiListAct::RowAction(GuiRowKey::new("trk-1"), GuiRowActionId::Delete))]
#[case::sort_header(GuiListAct::Header(crate::bridge::intent::GuiListHeaderAct::Sort(
    crate::gui_core::GuiListSort::Title
)))]
fn playlists_list_acts_naming_no_run_resolve_to_nothing(#[case] act: GuiListAct) {
    assert_eq!(resolved(&act), None);
}
