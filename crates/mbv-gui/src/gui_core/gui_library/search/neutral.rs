//! The Library Search results' neutral list frame (design D6 of
//! `gui-component-architecture`; change `expand-global-search-services` design
//! D2): the hits as one flat [`GuiListFrame`], each Service's Group under its
//! own heading. The window paints the frame and sends a `GuiListAct` back
//! (design D7); the core resolves each act to the `GuiLibraryCommand` the
//! results run today.
//!
//! The frame carries every hit the projection holds, in the canonical Service
//! order, with a `Spacer` between two Groups and `Heading` rows no press lands
//! on. The window's highlight, its field text, and its scroll pick what it
//! paints (design D11), so the frame carries no highlight.
//!
//! ## The old per-destination frame's facts, and the neutral field each one
//! ## goes to
//!
//! [`GuiSearchFrame`] → [`GuiListFrame`]:
//!
//! | old fact | neutral field |
//! | --- | --- |
//! | `query` | no neutral field: the field's text is window list state (design D11) and the core keeps the live query |
//! | `loading` | the list's one notice, `Loading`, `Searching…`, carried only while no Service has a hit yet |
//! | `failed` | the notice, `Failed`, `Search failed`, over every queried Service failing |
//! | a landed result holding no row | the notice, `Empty`, `No results` |
//! | one Service's answer | its `Heading` row, then its rows, with a `Spacer` before each Group but the first: a Service holding no hit paints neither |
//! | `results[].id` | the row's key: the hit's own Service-qualified key the activate command names, and the id the highlight compares |
//! | `results[].item_type` | no neutral field: the hit's `target` is the whole activation, and the core's store holds it beside the key, so the resolver reads it there |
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
use crate::gui_core::GuiSearchProjection;
use crate::gui_core::gui_library::list_layout::{GuiLayoutList, offered_layout};
use crate::gui_core::gui_library::list_notice::{NoticeTexts, list_notice as notice};
use crate::gui_core::gui_library::neutral_common::spacer_row;
use mbv_ui_model::search_sidebar::{GlobalSearchHit, SearchService};

/// The list's identity (design D6): the window paints one results list, and its
/// scroll survives a new query.
const LIST_ID: &str = "search";

/// The word the list paints while the query's fetch is out and no Service has
/// answered with a hit yet.
const LOADING_TEXT: &str = "Searching…";

/// The word the list paints while every queried Service failed.
const FAILED_TEXT: &str = "Search failed";

/// The word the list paints while the query landed holding no hit.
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

/// The results' neutral list frame (design D6, design D2 of
/// `expand-global-search-services`): each Service's Group under its heading, the
/// header facts, and the one notice.
pub(crate) fn list_frame(projection: &GuiSearchProjection) -> GuiListFrame {
    GuiListFrame {
        id: list_id(),
        shape: GuiListShape::Flat,
        // The results' pick is the window's own: the Search field's highlight
        // walks the rows while the field holds the keyboard (design D3, D9).
        selected: None,
        header: Box::new(list_header()),
        rows: Arc::from(result_rows(projection)),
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

/// Every row the frame carries (design D2): each Service's heading, then its
/// hits, with a `Spacer` before every Group but the first. A Service that found
/// no hit holds no Group, so it paints no heading.
fn result_rows(projection: &GuiSearchProjection) -> Vec<GuiListRowFrame> {
    let mut rows: Vec<GuiListRowFrame> = Vec::new();
    for group in &projection.groups {
        if !rows.is_empty() {
            rows.push(spacer_row(section_key("spacer", group.service)));
        }
        rows.push(heading_row(group.service));
        rows.extend(group.rows.iter().map(result_row));
    }
    rows
}

/// One Service's Group heading (design D2): a flat `Heading` at depth zero that
/// paints no press and opens nothing.
fn heading_row(service: SearchService) -> GuiListRowFrame {
    GuiListRowFrame {
        key: GuiRowKey::new(section_key("heading", service)),
        role: GuiRowRole::Heading,
        depth: 0,
        cells: GuiRowCellsFrame {
            number: None,
            title: service.display_name().to_owned(),
            subtitle: None,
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

/// A Group heading's or a spacer's key (design D2): the `pair` names the row
/// kind and the Service's own slug follows, so no key collides with a hit's.
fn section_key(pair: &str, service: SearchService) -> String {
    format!("{pair}:{}", service.display_name().to_lowercase())
}

/// One found hit (design D6): a flat `Leaf` at depth zero, keyed by the hit's own
/// Service-qualified key, whose title and subtitle paint the two labels and
/// which carries no art, no play state, and no hover control.
fn result_row(hit: &GlobalSearchHit) -> GuiListRowFrame {
    GuiListRowFrame {
        key: GuiRowKey::new(hit.key.clone()),
        role: GuiRowRole::Leaf,
        depth: 0,
        cells: GuiRowCellsFrame {
            number: None,
            title: hit.title.clone(),
            subtitle: hit.subtitle.clone(),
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

/// The one notice the list paints (design D6, design D2): the load line while
/// the query is out and no Service has a hit, else the failure line over every
/// queried Service failing, else the empty line over a landing holding no hit.
/// The painter draws these in place of the rows, in this order.
fn list_notice(frame: &GuiSearchProjection) -> Option<GuiListNoticeFrame> {
    notice(frame.loading, frame.failed, frame.groups.is_empty(), &TEXTS)
}

#[cfg(test)]
mod tests;
