//! Tests of the Home destination's list-act resolution
//! (`gui-component-architecture` design D7, task 3.3): one case per act the
//! destination accepts, each asserting the command the window's own press, key,
//! hover, and header paths send today, and the explicit no-op the acts the
//! window runs itself resolve to.

use mbv_queue::QueueItemContentId;
use rstest::rstest;

use crate::bridge::frame::library::{GuiRowArtFrame, GuiRowMediaKindFrame};
use crate::bridge::frame::list::{GuiChoiceId, GuiChoiceKey, GuiHomeRowStateFrame};
use crate::gui_core::GuiListSort;

use super::*;

/// One item row of the fixture list.
fn item(id: GuiHomeRowIdFrame, kind: GuiHomeRowKindFrame) -> GuiHomeRowFrame {
    GuiHomeRowFrame::Item(GuiHomeItemRowFrame {
        id,
        title: "A title".to_owned(),
        subtitle: None,
        trailing: None,
        kind,
        state: GuiHomeRowStateFrame::Ordinary,
        art: GuiRowArtFrame::NoSource,
        media: GuiRowMediaKindFrame::Video,
    })
}

/// The Home list the cases resolve over: two sections, the spacer between
/// them, a playable row, a collection row, and a second playable row.
fn list() -> GuiHomeList {
    GuiHomeList {
        loading: false,
        rows: vec![
            GuiHomeRowFrame::Heading {
                text: "Continue watching".to_owned(),
            },
            item(
                GuiHomeRowIdFrame::Continue("e1".to_owned()),
                GuiHomeRowKindFrame::Media,
            ),
            item(
                GuiHomeRowIdFrame::Continue("c1".to_owned()),
                GuiHomeRowKindFrame::Collection,
            ),
            GuiHomeRowFrame::Spacer,
            GuiHomeRowFrame::Heading {
                text: "Recently added".to_owned(),
            },
            item(
                GuiHomeRowIdFrame::Recent(QueueItemContentId::Feed("f1".to_owned())),
                GuiHomeRowKindFrame::Media,
            ),
        ],
    }
}

/// The key the `Continue` watching row paints.
fn continue_key(item_id: &str) -> GuiRowKey {
    GuiRowKey::new(home_row_key(&GuiHomeRowIdFrame::Continue(
        item_id.to_owned(),
    )))
}

/// The key the `Recently added` row paints.
fn recent_key() -> GuiRowKey {
    GuiRowKey::new(home_row_key(&GuiHomeRowIdFrame::Recent(
        QueueItemContentId::Feed("f1".to_owned()),
    )))
}

/// The Home identity the `Continue` watching row's commands carry.
fn continue_id(item_id: &str) -> GuiHomeRowId {
    GuiHomeRowId::Continue(item_id.to_owned())
}

/// The Home identity the `Recently added` row's commands carry.
fn recent_id() -> GuiHomeRowId {
    GuiHomeRowId::Recent(QueueItemContentId::Feed("f1".to_owned()))
}

/// The core Home identity the `Continue` watching row's menu command carries.
fn continue_menu_id(item_id: &str) -> crate::gui_core::GuiHomeRowId {
    crate::gui_core::GuiHomeRowId::Continue(item_id.to_owned())
}

/// The core Home identity the `Recently added` row's menu command carries.
fn recent_menu_id() -> crate::gui_core::GuiHomeRowId {
    crate::gui_core::GuiHomeRowId::Recent(QueueItemContentId::Feed("f1".to_owned()))
}

/// A press selects the item row (design D12). A section heading, the spacer,
/// and the row-art encoding — which is not the row key — name no row.
#[rstest]
#[case::continue_row(
    continue_key("e1"),
    Some(GuiLibraryCommand::HomeSelect { row: continue_id("e1") })
)]
#[case::recent_row(
    recent_key(),
    Some(GuiLibraryCommand::HomeSelect { row: recent_id() })
)]
#[case::heading(GuiRowKey::new("home-heading:Continue watching"), None)]
#[case::spacer(GuiRowKey::new("home-spacer:Recently added"), None)]
#[case::row_art_encoding(GuiRowKey::new("continue:e1"), None)]
#[case::stale_row(continue_key("gone"), None)]
fn a_press_sends_the_rows_pick(
    #[case] key: GuiRowKey,
    #[case] expected: Option<GuiLibraryCommand>,
) {
    let command = resolve(&list(), &GuiListAct::Press(key));

    assert_eq!(command, expected);
}

/// A double-click plays the item row (design D12); a heading and the spacer
/// play nothing.
#[rstest]
#[case::continue_row(
    continue_key("e1"),
    Some(GuiLibraryCommand::HomePlay { row: continue_id("e1") })
)]
#[case::recent_row(recent_key(), Some(GuiLibraryCommand::HomePlay { row: recent_id() }))]
#[case::heading(GuiRowKey::new("home-heading:Recently added"), None)]
#[case::spacer(GuiRowKey::new("home-spacer:Recently added"), None)]
fn activating_a_row_plays_it(#[case] key: GuiRowKey, #[case] expected: Option<GuiLibraryCommand>) {
    let command = resolve(&list(), &GuiListAct::Activate(key));

    assert_eq!(command, expected);
}

/// The context menu's press names the row's Home identity (design D8, D15); a
/// heading and the spacer name no row.
#[rstest]
#[case::continue_row(
    continue_key("e1"),
    Some(GuiLibraryCommand::RowMenu {
        row: GuiLibraryMenuRow::Home(continue_menu_id("e1")),
    })
)]
#[case::recent_row(
    recent_key(),
    Some(GuiLibraryCommand::RowMenu {
        row: GuiLibraryMenuRow::Home(recent_menu_id()),
    })
)]
#[case::heading(GuiRowKey::new("home-heading:Continue watching"), None)]
#[case::spacer(GuiRowKey::new("home-spacer:Recently added"), None)]
fn a_menu_press_names_the_rows_home_identity(
    #[case] key: GuiRowKey,
    #[case] expected: Option<GuiLibraryCommand>,
) {
    let command = resolve(&list(), &GuiListAct::Menu(key));

    assert_eq!(command, expected);
}

/// A hover control's press runs the command the row's keys run
/// (gui-row-hover-actions design D3, D4), and Shuffle runs the row's own menu
/// entry — which only a `Collection` row's menu carries.
#[rstest]
#[case::play(
    continue_key("e1"),
    GuiRowActionId::Play,
    Some(GuiLibraryCommand::HomePlay { row: continue_id("e1") })
)]
#[case::enqueue(
    recent_key(),
    GuiRowActionId::Enqueue,
    Some(GuiLibraryCommand::HomeQueue { row: recent_id() })
)]
#[case::collection_shuffle(
    continue_key("c1"),
    GuiRowActionId::Shuffle,
    Some(GuiLibraryCommand::Shuffle {
        row: GuiLibraryMenuRow::Home(continue_menu_id("c1")),
    })
)]
#[case::media_shuffle(continue_key("e1"), GuiRowActionId::Shuffle, None)]
#[case::heading_play(
    GuiRowKey::new("home-heading:Continue watching"),
    GuiRowActionId::Play,
    None
)]
fn a_row_action_runs_the_rows_control(
    #[case] key: GuiRowKey,
    #[case] action: GuiRowActionId,
    #[case] expected: Option<GuiLibraryCommand>,
) {
    let command = resolve(&list(), &GuiListAct::RowAction(key, action));

    assert_eq!(command, expected);
}

/// The header's Refresh reloads Home in place (design D7).
#[test]
fn the_header_refresh_reloads_home_in_place() {
    let command = resolve(&list(), &GuiListAct::Header(GuiListHeaderAct::Refresh));

    assert_eq!(
        command,
        Some(GuiLibraryCommand::Refresh {
            album_ids: Vec::new(),
        })
    );
}

/// Home carries no sort control and no tree control, so those header acts run
/// nothing.
#[rstest]
#[case::sort(GuiListHeaderAct::Sort(GuiListSort::Title))]
#[case::expand_all(GuiListHeaderAct::ExpandAll)]
#[case::collapse_all(GuiListHeaderAct::CollapseAll)]
fn the_headers_other_acts_send_no_command(#[case] act: GuiListHeaderAct) {
    let command = resolve(&list(), &GuiListAct::Header(act));

    assert_eq!(command, None);
}

/// The acts Home does not accept run nothing: it carries no open control, no
/// rename draft, and no dropdown, and the rows-in-view report belongs to LIST
/// BASE (design D3).
#[rstest]
#[case::toggle(GuiListAct::Toggle(continue_key("e1"), true))]
#[case::rename(GuiListAct::Rename(continue_key("e1"), "New".to_owned()))]
#[case::choose(GuiListAct::Choose(GuiChoiceId::new("view"), GuiChoiceKey::new("all")))]
#[case::rows_in_view(GuiListAct::RowsInView(vec![continue_key("e1")]))]
fn an_act_home_does_not_accept_runs_nothing(#[case] act: GuiListAct) {
    let command = resolve(&list(), &act);

    assert_eq!(command, None);
}
