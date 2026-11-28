//! The Favourites view's neutral frames (design D6 and D5 of
//! `gui-component-architecture`): the list one destination paints while its
//! view is Favourites as one [`GuiListFrame`], and the picked row's Hero as one
//! [`GuiHeroFrame`]. The list rides the Shows, Music, and plain Emby list parts
//! (`GuiFavouritesList`), and its rows are the plain library's own row frame,
//! so one projection serves all three. The window paints these frames and
//! sends a `GuiListAct` or a `GuiHeroAct` back (design D7); the core resolves
//! each act to the command the destination runs today.
//!
//! The frame carries every row the list projects. The window's filter text
//! picks the rows it paints (design D11), so the frame carries no filtered
//! subset.
//!
//! ## The old per-destination frame's facts, and the neutral field each one
//! ## goes to
//!
//! [`GuiFavouritesList`] → [`GuiListFrame`]:
//!
//! | old fact | neutral field |
//! | --- | --- |
//! | `loading` | the list's one notice, `Loading` |
//! | `rows` | flat `Leaf` rows at depth zero, keyed by each row's stable Service id, through the plain library's one row mapping |
//! | `selected` | no neutral field: the Hero carries the picked row's own facts, and the window's selection is list state (design D11) |
//! | `hero` | the Hero frame this module mints |
//! | a landed list holding no row | the notice, `Empty` with `No favourites` |
//! | the library the list belongs to | the list's `GuiListId`, `favourites:{lib_idx}` |
//! | the header's Emby mark | the header's `Mark(Emby)` heading |
//! | the header's view dropdown | the header's one view `GuiChoiceFrame` (id `view`, `Favourites` as its label, and the destination's choices with their checked flags) |
//! | the header's Refresh control | the header's `refresh` |
//! | the collection selector, the sort control, the tree controls (the view paints none) | no `GuiChoiceFrame`, no `sort`, no Expand all and Collapse all |
//! | the A to Z rail (the view paints none) | `letters: None` |
//!
//! [`GuiEmbyRowFrame`](super::super::GuiEmbyRowFrame) → one flat `Leaf` row: the
//! plain library's own mapping, which carries the row's title and subtitle
//! cells, its date as typed trailing text, its shared Emby play state, its art
//! thumb, and its kind's hover controls.
//!
//! [`GuiEmbyHeroFrame`](super::super::GuiEmbyHeroFrame) → the Hero's bands: the
//! plain library's own mapping, whose body band is `None`.

use std::sync::Arc;

use crate::bridge::frame::hero::GuiHeroFrame;
use crate::bridge::frame::list::{
    GuiListFilterFrame, GuiListFrame, GuiListHeaderFrame, GuiListHeadingFrame, GuiListId,
    GuiListNoticeFrame, GuiListNoticeKind, GuiListRefreshFrame, GuiListShape, GuiServiceMarkFrame,
};
use crate::gui_core::{GuiDestinationKind, GuiLibraryView};

use super::super::emby::neutral::{emby_hero_frame, item_row, view_choice};
use super::GuiFavouritesList;

/// The word the list paints while its rows have not landed.
const LOADING_TEXT: &str = "Loading…";

/// The word the list paints while it landed holding no row.
const EMPTY_TEXT: &str = "No favourites";

impl GuiFavouritesList {
    /// The Favourites list's neutral frame (design D6): the destination's
    /// favourites rows under the Emby mark, the view dropdown, and the refresh
    /// control. `lib_idx` is the library the list belongs to and
    /// `destination` is the destination its view dropdown names, which is what
    /// the window's site carries today.
    #[must_use]
    pub fn list_frame(&self, lib_idx: usize, destination: GuiDestinationKind) -> GuiListFrame {
        GuiListFrame {
            id: GuiListId::new(format!("favourites:{lib_idx}")),
            shape: GuiListShape::Flat,
            header: Box::new(list_header(destination)),
            rows: Arc::from(self.rows.iter().map(item_row).collect::<Vec<_>>()),
            letters: None,
            notice: list_notice(self),
        }
    }

    /// The Favourites Hero's neutral frame (design D5): the picked row's Hero,
    /// with no body band. `None` while no row is picked.
    #[must_use]
    pub fn hero_frame(&self) -> Option<GuiHeroFrame> {
        self.hero.as_ref().map(emby_hero_frame)
    }
}

/// The list header's facts (design D6): the Emby mark, the view dropdown with
/// Favourites checked, the refresh control, and the `/` filter field, which
/// names the favourites it narrows. The list paints no collection selector, no
/// sort control, and no tree control.
fn list_header(destination: GuiDestinationKind) -> GuiListHeaderFrame {
    GuiListHeaderFrame {
        heading: GuiListHeadingFrame::Mark(GuiServiceMarkFrame::Emby),
        sort: None,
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
fn list_notice(list: &GuiFavouritesList) -> Option<GuiListNoticeFrame> {
    let (kind, text) = if list.loading {
        (GuiListNoticeKind::Loading, LOADING_TEXT)
    } else if list.rows.is_empty() {
        (GuiListNoticeKind::Empty, EMPTY_TEXT)
    } else {
        return None;
    };
    Some(GuiListNoticeFrame {
        kind,
        text: text.to_owned(),
    })
}
