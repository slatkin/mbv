//! The Favourites view's neutral frames (design D6 and D5 of
//! `gui-component-architecture`): the list a destination paints while its view
//! is Favourites as one [`GuiListFrame`], the picked row's Hero as one
//! [`GuiHeroFrame`], and the Status bar's location line. One projection serves
//! the Shows and plain Emby destinations, whose own projections carry it. The
//! window paints these frames and sends a `GuiListAct` or a `GuiHeroAct` back
//! (design D7); the core resolves each act to the command the destination runs
//! today.
//!
//! The frame carries every row the list projects. The window's filter text
//! picks the rows it paints (design D11), so the frame carries no filtered
//! subset.
//!
//! ## The projection's facts, and the neutral field each one goes to
//!
//! [`GuiFavouritesProjection`] → [`GuiListFrame`]:
//!
//! | projection fact | neutral field |
//! | --- | --- |
//! | `loading` | the list's one notice, `Loading` |
//! | `rows` | flat `Leaf` rows at depth zero, keyed by each row's stable Service id, through the plain library's one row mapping and its `Year, Runtime, Genre` Fact columns |
//! | `selected` | the list frame's `selected` key, which the window fills the picked row from; the Hero carries the picked row's own facts |
//! | `hero` | the Hero frame this module mints, through the plain library's own band mapping |
//! | a landed list holding no row | the notice, `Empty` with `No favourites` |
//! | the library the list belongs to | the list's `GuiListId`, `favourites:{lib_idx}` |
//! | the header's Emby mark | the header's `Mark(Emby)` heading |
//! | the header's view dropdown | the header's one view `GuiChoiceFrame` (id `view`, `Favourites` as its label, and the destination's choices with their checked flags) |
//! | the header's Refresh control | the header's `refresh` |
//! | the destination's Fact columns (design D8) | the header's `columns`: `Year, Runtime, Genre`, the order the plain library names too |
//! | the collection selector, the sort control, the tree controls (the view paints none) | no `GuiChoiceFrame`, no `sort`, no Expand all and Collapse all |
//! | the List layout | the header's `layout`, present on every Favourites view |
//! | the A to Z rail (the view paints none) | `letters: None` |
//!
//! The location line is the destination's tab label, the view's own label, and
//! the list's picked row title (design D10).

use std::sync::Arc;

use crate::bridge::frame::library::GuiLibrarySection;
use crate::bridge::frame::list::{
    GuiListFilterFrame, GuiListFrame, GuiListHeaderFrame, GuiListId, GuiListNoticeFrame,
    GuiListNoticeKind, GuiListRefreshFrame, GuiListShape, GuiRowKey, GuiServiceMarkFrame,
};
use crate::gui_core::{GuiDestinationKind, GuiFavouritesProjection, GuiLibraryView, GuiListLayout};

use super::super::emby_projection::neutral::{
    PLAIN_COLUMNS, emby_hero_frame, item_row, view_choice,
};
use super::super::neutral_common::heading_mark;

/// The word the list paints while its rows have not landed.
const LOADING_TEXT: &str = "Loading…";

/// The word the list paints while it landed holding no row.
const EMPTY_TEXT: &str = "No favourites";

/// The Favourites view's section frames (design D6, D5): the list, the picked
/// row's Hero, and the Status bar's location segments. `lib_idx` is the library
/// the list belongs to, `destination` is the destination its view dropdown
/// names, and `layout` is the List layout its destination's store holds — every
/// Favourites view offers one (gui-library-first-layout design D7). `None`
/// while the destination carries no Favourites list at all. The section's
/// chrome is the Library's, not one destination's, so the caller fills it.
pub(in crate::gui_core::gui_library) fn section(
    favourites: Option<&GuiFavouritesProjection>,
    lib_idx: usize,
    destination: GuiDestinationKind,
    layout: Option<GuiListLayout>,
    label: Option<&str>,
) -> Option<GuiLibrarySection> {
    let projection = favourites?;
    Some(GuiLibrarySection {
        list: list_frame(projection, lib_idx, destination, layout, label),
        hero: projection.hero.as_ref().map(emby_hero_frame),
        tabs: Vec::new(),
        current_tab: None,
        home_active: false,
        location: location(projection, label),
    })
}

/// The Favourites list's neutral frame (design D6): the destination's
/// favourites rows under the Emby mark, the view dropdown, and the refresh
/// control.
fn list_frame(
    projection: &GuiFavouritesProjection,
    lib_idx: usize,
    destination: GuiDestinationKind,
    layout: Option<GuiListLayout>,
    label: Option<&str>,
) -> GuiListFrame {
    GuiListFrame {
        id: GuiListId::new(format!("favourites:{lib_idx}")),
        shape: GuiListShape::Flat,
        selected: projection.selected.as_deref().map(GuiRowKey::new),
        header: Box::new(list_header(destination, layout, label)),
        rows: Arc::from(
            projection
                .rows
                .iter()
                .map(|row| item_row(row, &PLAIN_COLUMNS))
                .collect::<Vec<_>>(),
        ),
        letters: None,
        notice: list_notice(projection),
    }
}

/// The Status bar's location segments (design D10): the destination's tab
/// label, the view's own label, and the list's picked row title.
fn location(projection: &GuiFavouritesProjection, label: Option<&str>) -> Vec<String> {
    let mut segments = Vec::new();
    segments.extend(label.map(ToOwned::to_owned));
    segments.push(GuiLibraryView::Favourites.label().to_owned());
    if let Some(title) = picked_title(projection) {
        segments.push(title);
    }
    segments
}

/// The list's picked row title (emby-favourites design D6): the title of the
/// row the list picked, which its Hero shows. `None` while no row is picked.
pub(in crate::gui_core::gui_library) fn picked_title(
    projection: &GuiFavouritesProjection,
) -> Option<String> {
    let selected = projection.selected.as_deref()?;
    projection
        .rows
        .iter()
        .find(|row| row.id == selected)
        .map(|row| row.title.clone())
}

/// The list header's facts (design D6): the Emby mark, the view dropdown with
/// Favourites checked, the refresh control, and the `/` filter field, which
/// names the favourites it narrows. The list paints no collection selector, no
/// sort control, and no tree control.
fn list_header(
    destination: GuiDestinationKind,
    layout: Option<GuiListLayout>,
    label: Option<&str>,
) -> GuiListHeaderFrame {
    GuiListHeaderFrame {
        heading: heading_mark(GuiServiceMarkFrame::Emby, label),
        sort: None,
        layout,
        columns: PLAIN_COLUMNS.to_vec(),
        choices: vec![view_choice(destination, GuiLibraryView::Favourites)],
        filter: Some(GuiListFilterFrame {
            placeholder: "Filter favourites".to_owned(),
            label: "Filter favourites".to_owned(),
        }),
        refresh: GuiListRefreshFrame::Idle,
        expand_all: false,
        collapse_all: false,
    }
}

/// The one notice the list paints (design D6): the load line while the list has
/// not landed, else the empty line over a landed list holding no row. A failed
/// first load lands an empty list, so the list paints no failure line.
fn list_notice(projection: &GuiFavouritesProjection) -> Option<GuiListNoticeFrame> {
    let (kind, text) = if projection.loading {
        (GuiListNoticeKind::Loading, LOADING_TEXT)
    } else if projection.rows.is_empty() {
        (GuiListNoticeKind::Empty, EMPTY_TEXT)
    } else {
        return None;
    };
    Some(GuiListNoticeFrame {
        kind,
        text: text.to_owned(),
    })
}

#[cfg(test)]
mod tests;
