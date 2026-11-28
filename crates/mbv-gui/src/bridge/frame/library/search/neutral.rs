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
//! | no heading line, no sort, no selector, no refresh, no tree control | the header carries an empty `Title` with every control off |
//! | no art, no play state, no hover control | `art: None`, `play: None`, and empty hover actions |

use std::sync::Arc;

use crate::bridge::frame::list::{
    GuiListFrame, GuiListHeaderFrame, GuiListHeadingFrame, GuiListId, GuiListNoticeFrame,
    GuiListNoticeKind, GuiListRefreshFrame, GuiListRowFrame, GuiListShape, GuiRowActionsFrame,
    GuiRowCellsFrame, GuiRowKey, GuiRowRole,
};

use super::{GuiSearchFrame, GuiSearchRowFrame};

/// The list's identity (design D6): the window paints one results list, and its
/// scroll survives a new query.
const LIST_ID: &str = "search";

/// The word the list paints while the query's fetch is out.
const LOADING_TEXT: &str = "Searching…";

/// The word the list paints while the query failed.
const FAILED_TEXT: &str = "Search failed";

/// The word the list paints while the query landed holding no row.
const EMPTY_TEXT: &str = "No results";

impl GuiSearchFrame {
    /// The results' list identity (design D6): the window paints one results
    /// list, and the act it sends names that list.
    #[must_use]
    pub fn list_id(&self) -> GuiListId {
        GuiListId::new(LIST_ID)
    }

    /// The results' neutral list frame (design D6): the found rows as one flat
    /// list, the header facts, and the one notice.
    #[must_use]
    pub fn list_frame(&self) -> GuiListFrame {
        GuiListFrame {
            id: self.list_id(),
            shape: GuiListShape::Flat,
            header: Box::new(list_header()),
            rows: Arc::from(self.results.iter().map(result_row).collect::<Vec<_>>()),
            letters: None,
            notice: list_notice(self),
        }
    }
}

/// The list header's facts (design D6): the results paint no heading line and
/// no control, so the heading carries no text and every control is off.
fn list_header() -> GuiListHeaderFrame {
    GuiListHeaderFrame {
        heading: GuiListHeadingFrame::Title(String::new()),
        sort: None,
        choices: Vec::new(),
        filter: None,
        refresh: GuiListRefreshFrame::None,
        expand_all: false,
        collapse_all: false,
    }
}

/// One found row (design D6): a flat `Leaf` at depth zero, whose title and
/// subtitle paint the two labels and which carries no art, no play state, and
/// no hover control.
fn result_row(row: &GuiSearchRowFrame) -> GuiListRowFrame {
    GuiListRowFrame {
        key: GuiRowKey::new(row.id.clone()),
        role: GuiRowRole::Leaf,
        depth: 0,
        cells: GuiRowCellsFrame {
            number: None,
            title: row.title.clone(),
            subtitle: (!row.subtitle.is_empty()).then(|| row.subtitle.clone()),
            facts: Vec::new(),
            trailing: None,
        },
        play: None,
        playing: false,
        span: None,
        art: None,
        expandable: false,
        hover_actions: GuiRowActionsFrame {
            actions: Vec::new(),
            toggle: false,
        },
    }
}

/// The one notice the list paints (design D6): the load line while the query is
/// out, else the failure line, else the empty line over a landed result holding
/// no row. The painter draws these in place of the rows, in this order.
fn list_notice(frame: &GuiSearchFrame) -> Option<GuiListNoticeFrame> {
    let (kind, text) = if frame.loading {
        (GuiListNoticeKind::Loading, LOADING_TEXT)
    } else if frame.failed {
        (GuiListNoticeKind::Failed, FAILED_TEXT)
    } else if frame.results.is_empty() {
        (GuiListNoticeKind::Empty, EMPTY_TEXT)
    } else {
        return None;
    };
    Some(GuiListNoticeFrame {
        kind,
        text: text.to_owned(),
    })
}
