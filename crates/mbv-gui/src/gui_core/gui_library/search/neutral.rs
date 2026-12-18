//! The Library Search results' neutral list frame (design D6 of
//! `gui-component-architecture`): the inline results as one flat
//! [`GuiListFrame`]. The window paints the frame and sends a `GuiListAct` back
//! (design D7); the core resolves each act to the `GuiLibraryCommand` the
//! results run today.
//!
//! The frame carries every row the projection holds, in the provider's order.
//! The window's highlight, its field text, and its scroll pick what it paints
//! (design D11), so the frame carries no highlight.
//!
//! ## The old per-destination frame's facts, and the neutral field each one
//! ## goes to
//!
//! [`GuiSearchFrame`] → [`GuiListFrame`]:
//!
//! | old fact | neutral field |
//! | --- | --- |
//! | `query` | no neutral field: the field's text is window list state (design D11) and the core keeps the live query |
//! | `loading` | the list's one notice, `Loading`, `Searching…` |
//! | `failed` | the notice, `Failed`, `Search failed` |
//! | a landed result holding no row | the notice, `Empty`, `No results` |
//! | `results[].id` | the row's key: the Emby item id the activate command names, and the id the highlight compares |
//! | `results[].item_type` | no neutral field: it is the second half of the activate identity, and the core's store holds it beside the id, so the resolver reads it there |
//! | `results[].title` | the row's title cell |
//! | `results[].subtitle` | the row's subtitle cell; the frame's empty string is `None`, which paints one line |
//! | the results' card, its row look, its highlight | the window's paint and its list state (design D11) |
//! | no heading line, no sort, no List layout, no selector, no refresh, no tree control | the header carries an empty `Title` with every control off |
//! | no art, no play state, no hover control | `art: None`, `play: None`, and empty hover actions |

use std::sync::Arc;

use crate::bridge::frame::list::{
    GuiListFrame, GuiListHeaderFrame, GuiListHeadingFrame, GuiListId, GuiListNoticeFrame,
    GuiListRefreshFrame, GuiListRowFrame, GuiListShape, GuiRowActionsFrame, GuiRowCellsFrame,
    GuiRowKey, GuiRowRole,
};
use crate::gui_core::gui_library::list_layout::{GuiLayoutList, offered_layout};
use crate::gui_core::gui_library::list_notice::{NoticeTexts, list_notice as notice};
use crate::gui_core::{GuiSearchProjection, GuiSearchRow};

/// The list's identity (design D6): the window paints one results list, and its
/// scroll survives a new query.
const LIST_ID: &str = "search";

/// The word the list paints while the query's fetch is out.
const LOADING_TEXT: &str = "Searching…";

/// The word the list paints while the query failed.
const FAILED_TEXT: &str = "Search failed";

/// The word the list paints while the query landed holding no row.
const EMPTY_TEXT: &str = "No results";

const TEXTS: NoticeTexts = NoticeTexts {
    loading: LOADING_TEXT,
    failed: FAILED_TEXT,
    empty: EMPTY_TEXT,
};

/// The results' list identity (design D6): the window paints one results list,
/// and the act it sends names that list.
pub(crate) fn list_id() -> GuiListId {
    GuiListId::new(LIST_ID)
}

/// The results' neutral list frame (design D6): the found rows as one flat
/// list, the header facts, and the one notice.
pub(crate) fn list_frame(projection: &GuiSearchProjection) -> GuiListFrame {
    GuiListFrame {
        id: list_id(),
        shape: GuiListShape::Flat,
        // The results' pick is the window's own: the Search field's highlight
        // walks the rows while the field holds the keyboard (design D3, D9).
        selected: None,
        header: Box::new(list_header()),
        rows: Arc::from(projection.rows.iter().map(result_row).collect::<Vec<_>>()),
        letters: None,
        notice: list_notice(projection),
        open_seed: None,
        reveal: None,
    }
}

/// The list header's facts (design D6): the results paint no heading line and
/// no control, so the heading carries no text and every control is off.
fn list_header() -> GuiListHeaderFrame {
    GuiListHeaderFrame {
        heading: GuiListHeadingFrame::Title(String::new()),
        sort: None,
        layout: offered_layout(GuiLayoutList::Search),
        columns: Vec::new(),
        choices: Vec::new(),
        filter: None,
        refresh: GuiListRefreshFrame::None,
        view_switch: None,
    }
}

/// One found row (design D6): a flat `Leaf` at depth zero, whose title and
/// subtitle paint the two labels and which carries no art, no play state, and
/// no hover control.
fn result_row(row: &GuiSearchRow) -> GuiListRowFrame {
    GuiListRowFrame {
        key: GuiRowKey::new(row.id.clone()),
        role: GuiRowRole::Leaf,
        depth: 0,
        cells: GuiRowCellsFrame {
            number: None,
            title: row.title.clone(),
            subtitle: row.subtitle.clone(),
            facts: Vec::new(),
            trailing: None,
        },
        columns: Vec::new(),
        description: None,
        play: None,
        playing: false,
        span: None,
        art: None,
        expandable: false,
        date_added: None,
        hover_actions: GuiRowActionsFrame {
            actions: Vec::new(),
            toggle: false,
        },
    }
}

/// The one notice the list paints (design D6): the load line while the query is
/// out, else the failure line, else the empty line over a landed result holding
/// no row. The painter draws these in place of the rows, in this order.
fn list_notice(frame: &GuiSearchProjection) -> Option<GuiListNoticeFrame> {
    notice(frame.loading, frame.failed, frame.rows.is_empty(), &TEXTS)
}

#[cfg(test)]
mod tests;
