//! The shared summary builder's Hide played rule (change `library-summary-panel`
//! design D4): one play state decides what every destination's tab hides, the
//! tab's count is the rows it paints, and the toggle the active tab does not
//! offer filters nothing. The fixtures are neutral rows and categories, so no
//! destination, `App`, or client state runs.

use super::*;
use crate::bridge::frame::list::{GuiRowActionsFrame, GuiRowCellsFrame, GuiRowRole};

/// One panel row carrying `play` and nothing else the rule reads.
fn row(key: &str, play: Option<GuiHomeRowStateFrame>) -> GuiListRowFrame {
    GuiListRowFrame {
        key: GuiRowKey::new(key),
        role: GuiRowRole::Leaf,
        depth: 0,
        cells: GuiRowCellsFrame {
            number: None,
            title: key.to_owned(),
            subtitle: None,
            facts: Vec::new(),
            trailing: None,
        },
        columns: Vec::new(),
        description: None,
        play,
        playing: false,
        span: None,
        art: None,
        expandable: false,
        letter_group: false,
        date_added: None,
        hover_actions: GuiRowActionsFrame {
            actions: Vec::new(),
            toggle: false,
        },
    }
}

/// A tab that offers Hide played: a played row, a resume in progress, and an
/// unplayed row.
fn hidable_tab(tab: GuiSummaryTab) -> Category {
    Category {
        tab,
        art_shape: GuiSummaryArtShape::Portrait,
        supports_hide_played: true,
        rows: vec![
            row("played", Some(GuiHomeRowStateFrame::Played)),
            row(
                "resumed",
                Some(GuiHomeRowStateFrame::Active { progress: Some(40) }),
            ),
            row("unplayed", Some(GuiHomeRowStateFrame::Ordinary)),
        ],
    }
}

/// A display-only tab that offers no Hide played: a played row alone.
fn display_only_tab(tab: GuiSummaryTab) -> Category {
    Category {
        tab,
        art_shape: GuiSummaryArtShape::Landscape,
        supports_hide_played: false,
        rows: vec![row("played", Some(GuiHomeRowStateFrame::Played))],
    }
}

/// The stub's two tabs: one that offers Hide played and one that offers none.
fn tabs() -> Vec<Category> {
    vec![
        hidable_tab(GuiSummaryTab::Recent),
        display_only_tab(GuiSummaryTab::Upcoming),
    ]
}

/// The destination's stored panel state, on `tab`, with Hide played on.
fn panel_state(tab: GuiSummaryTab) -> State {
    State {
        tab,
        mode: GuiSummaryMode::Carousel,
        hide_played: true,
    }
}

/// The keys of `frame`'s painted rows, in paint order.
fn painted(frame: &GuiSummaryFrame) -> Vec<&str> {
    frame.rows.iter().map(|row| row.key.as_str()).collect()
}

/// The count `tab` carries in `frame`'s tab bar.
fn count_of(frame: &GuiSummaryFrame, tab: GuiSummaryTab) -> Option<usize> {
    frame
        .tabs
        .iter()
        .find(|painted| painted.tab == tab)
        .map(|painted| painted.count)
}

/// Contract (change `library-summary-panel` design D4): with Hide played on, the
/// shared builder drops a played row and keeps a resume in progress, the tab's
/// count is the rows it paints, and a tab that offers no Hide played toggle
/// paints its played rows untouched.
#[test]
fn hide_played_drops_a_played_row_and_counts_the_rows_it_paints() {
    let id = GuiListId::new("summary:test:0");

    let hide = frame(id.clone(), panel_state(GuiSummaryTab::Recent), tabs(), None);
    assert_eq!(hide.hide_played, Some(true));
    assert_eq!(painted(&hide), ["resumed", "unplayed"]);
    assert_eq!(
        count_of(&hide, GuiSummaryTab::Recent),
        Some(hide.rows.len())
    );
    assert_eq!(
        count_of(&hide, GuiSummaryTab::Upcoming),
        Some(1),
        "a tab without the toggle counts its unfiltered rows"
    );

    let display_only = frame(id, panel_state(GuiSummaryTab::Upcoming), tabs(), None);
    assert_eq!(display_only.hide_played, None);
    assert_eq!(painted(&display_only), ["played"]);
}
