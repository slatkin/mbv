//! The Shows list and its rows (designs D6 and D5 of
//! `gui-component-architecture`): the All series tree and the flat New and
//! Upcoming lists as one [`GuiListFrame`], with the list's header facts, its
//! letter rail, and the one notice it paints.

use std::sync::Arc;

use crate::bridge::frame::library::collections::collections_choice;
use crate::bridge::frame::list::{
    GuiChoiceEntryFrame, GuiChoiceFrame, GuiChoiceId, GuiChoiceKey, GuiChoiceMarkFrame,
    GuiFactColumn, GuiListFilterFrame, GuiListFrame, GuiListHeaderFrame, GuiListId,
    GuiListNoticeFrame, GuiListRefreshFrame, GuiListShape, GuiRowKey, GuiServiceMarkFrame,
};
use crate::gui_core::gui_library::list_notice::list_notice as notice;
use crate::gui_core::gui_library::neutral_common::heading_mark;
use crate::gui_core::{GuiDestinationKind, GuiLibraryView, GuiListLayout, GuiShowsProjection};

use super::rows::{flat_letters, flat_row, series_letters, series_rows};
use super::{COLLECTIONS_CHOICE_ID, TEXTS, VIEW_CHOICE_ID};

/// The Fact columns the New view names (gui-library-first-layout design D8):
/// the row's date alone. The All tree and the Upcoming list name no column, so
/// an Upcoming row keeps its date as its trailing text.
const NEW_COLUMNS: [GuiFactColumn; 1] = [GuiFactColumn::Date];

/// The Fact columns the active view names (design D8).
fn flat_columns(view: GuiLibraryView) -> &'static [GuiFactColumn] {
    match view {
        GuiLibraryView::New => &NEW_COLUMNS,
        GuiLibraryView::All
        | GuiLibraryView::Upcoming
        | GuiLibraryView::Favourites
        | GuiLibraryView::FavouriteShows
        | GuiLibraryView::FavouriteEpisodes => &[],
    }
}

/// The Shows list's neutral frame (design D6): the All series tree or the flat
/// New and Upcoming list, with its header facts, its letter rail, and its one
/// notice.
pub(super) fn list_frame(
    lib_idx: usize,
    projection: &GuiShowsProjection,
    layout: Option<GuiListLayout>,
    label: Option<&str>,
) -> GuiListFrame {
    let (shape, rows, letters) = match projection.view {
        GuiLibraryView::All => (
            GuiListShape::Tree,
            series_rows(&projection.series),
            series_letters(&projection.series),
        ),
        GuiLibraryView::New | GuiLibraryView::Upcoming => (
            GuiListShape::Flat,
            projection
                .rows
                .iter()
                .map(|row| flat_row(row, flat_columns(projection.view)))
                .collect(),
            flat_letters(&projection.rows),
        ),
        GuiLibraryView::Favourites
        | GuiLibraryView::FavouriteShows
        | GuiLibraryView::FavouriteEpisodes => (GuiListShape::Flat, Vec::new(), None),
    };
    // The frame carries the core's pick where the list paints it: the All
    // tree's series and the New list's row. An Upcoming row is display-only,
    // so the core picks no row there and the press's own fill stands.
    let selected = match projection.view {
        GuiLibraryView::All | GuiLibraryView::New => {
            projection.selected.as_deref().map(GuiRowKey::new)
        }
        GuiLibraryView::Upcoming
        | GuiLibraryView::Favourites
        | GuiLibraryView::FavouriteShows
        | GuiLibraryView::FavouriteEpisodes => None,
    };
    GuiListFrame {
        id: GuiListId::new(format!("shows:{lib_idx}:{}", projection.view.key())),
        shape,
        selected,
        header: Box::new(list_header(lib_idx, projection, layout, label)),
        rows: Arc::from(rows),
        letters,
        notice: list_notice(projection),
    }
}

/// The list header's facts (design D6): the Emby mark, the view dropdown and —
/// on an aggregate destination's All list — the member-library selector beside
/// it, the New view's sort control, the refresh control, the All tree's Expand
/// all and Collapse all controls, and the `/` filter field.
fn list_header(
    lib_idx: usize,
    projection: &GuiShowsProjection,
    layout: Option<GuiListLayout>,
    label: Option<&str>,
) -> GuiListHeaderFrame {
    let tree = projection.view == GuiLibraryView::All;
    GuiListHeaderFrame {
        heading: heading_mark(GuiServiceMarkFrame::Emby, label),
        sort: projection.sort.clone(),
        layout,
        columns: flat_columns(projection.view).to_vec(),
        choices: header_choices(lib_idx, projection),
        filter: Some(GuiListFilterFrame {
            placeholder: "Filter shows".to_owned(),
            label: "Filter series".to_owned(),
        }),
        refresh: GuiListRefreshFrame::Idle,
        expand_all: tree,
        collapse_all: tree,
    }
}

/// The header's dropdowns (design D6, D7; change `aggregate-libraries` design
/// D4): the view dropdown every Shows list paints, and the member-library
/// selector an aggregate All list paints beside it.
fn header_choices(lib_idx: usize, projection: &GuiShowsProjection) -> Vec<GuiChoiceFrame> {
    let mut choices = vec![view_choice(lib_idx, projection)];
    if let Some(collections) = projection.collections.as_ref() {
        choices.push(collections_choice(COLLECTIONS_CHOICE_ID, collections));
    }
    choices
}

/// The view dropdown's data (design D6, D7): the active view's own label as
/// the trigger, every choice the destination offers with its checked flag, the
/// radio mark its single choice paints, and no filter row.
fn view_choice(lib_idx: usize, projection: &GuiShowsProjection) -> GuiChoiceFrame {
    let destination = GuiDestinationKind::Shows { lib_idx };
    GuiChoiceFrame {
        id: GuiChoiceId::new(VIEW_CHOICE_ID),
        label: projection.view.label().to_owned(),
        mark: GuiChoiceMarkFrame::Radio,
        filter: None,
        entries: GuiLibraryView::choices(destination)
            .iter()
            .map(|view| GuiChoiceEntryFrame {
                key: GuiChoiceKey::new(view.key()),
                label: view.label().to_owned(),
                checked: *view == projection.view,
            })
            .collect(),
    }
}

/// The one notice the list paints (design D6): the load line while the list
/// has not landed. The empty state paints no line, as today, and the
/// projection carries no failure fact, so the load line is the only one this
/// list can paint.
fn list_notice(projection: &GuiShowsProjection) -> Option<GuiListNoticeFrame> {
    notice(projection.loading, false, false, &TEXTS)
}
