//! The view and header helpers of the window root (`window/app.rs`): the Mini
//! panel pick, the pinned and Mini column rules, the header's destination and
//! Playlists presses, and the header facts they read. Moved out of the root to
//! keep it under the push-time line cap; the root imports every name it uses.

use dioxus_native::prelude::*;

use crate::bridge::frame::library::GuiLibraryTabFrame;
use crate::window::arrangement::GuiArrangement;
use crate::window::components::library_top_bar::HOME_POSITION;
use crate::window::pin::state::{PinState, pinned_destination_view, pinned_playlists_view};
use crate::window::sections::Sections;

/// The panel the Mini arrangement shows (design D8): the Queue until a press
/// on a destination tab shows the Library in its place. Every other
/// arrangement shows both columns, so only Mini reads this value.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum MiniView {
    /// The Queue column alone, the mounted value.
    #[default]
    Queue,
    /// The Library panel in the Queue column's place.
    Library,
}

/// The view the Mini arrangement paints (design D8): the mounted pick, except
/// while the Playlists screen shows. That screen takes the Library panel's
/// slot, and Mini paints that slot on the Library pick only, so the screen
/// would open invisibly in the Queue view otherwise — its control and the
/// `playlists_open` action reach it in every arrangement, and the mounted pick
/// changes only on a destination press. The pick stays untouched, so closing
/// the screen returns to it.
#[must_use]
pub(crate) fn painted_view(view: MiniView, playlists_open: bool) -> MiniView {
    if playlists_open {
        MiniView::Library
    } else {
        view
    }
}

/// Whether the Queue column shows (design D8): every arrangement but Mini
/// shows it beside the Library panel, and Mini shows the view's pick.
#[must_use]
pub(crate) fn queue_column_shows(
    panel_shows: bool,
    arrangement: GuiArrangement,
    view: MiniView,
) -> bool {
    !panel_shows || arrangement != GuiArrangement::Mini || view == MiniView::Queue
}

/// Whether the Library panel shows (design D8): its content must be present,
/// and Mini shows it only while the view picks it.
#[must_use]
pub(crate) fn library_column_shows(
    panel_shows: bool,
    arrangement: GuiArrangement,
    view: MiniView,
) -> bool {
    panel_shows && (arrangement != GuiArrangement::Mini || view == MiniView::Library)
}

/// The window's answer to a header destination press (design D8): in Mini the
/// Library panel takes the Queue column's place. While the Library shows, a
/// press on the already active destination's own control — its tab, or the
/// Home icon while the Home content is present — puts the Queue back, so the
/// active destination's control is the Queue/Library toggle there. Every other
/// arrangement paints both columns, so the press leaves the view alone.
///
/// While the window is pinned, the press sets the pinned view instead and
/// leaves the Mini pick alone (design D7 *Header*), in every arrangement.
pub(crate) fn destination_pressed(
    arrangement: GuiArrangement,
    pin_state: &mut Signal<PinState>,
    view: &mut Signal<MiniView>,
    pressed: usize,
    current_tab: Option<usize>,
    home_active: bool,
) {
    let already_active = if pressed == HOME_POSITION {
        home_active
    } else {
        current_tab == Some(pressed)
    };
    let state = *pin_state.peek();
    if let PinState::Pinned { view: pinned } = state {
        pin_state.set(PinState::Pinned {
            view: pinned_destination_view(pinned, already_active),
        });
        return;
    }
    if arrangement != GuiArrangement::Mini {
        return;
    }
    let showing_library = *view.peek() == MiniView::Library;
    view.set(if showing_library && already_active {
        MiniView::Queue
    } else {
        MiniView::Library
    });
}

/// The window's answer to a Playlists icon press (design D7 *Playlists*). The
/// bar's toggle has already gone to the core; while the window is pinned, the
/// press sets the pinned view. `screen_shows` is the screen's state before the
/// press. An unpinned window changes nothing here: the Mini pick stays as it
/// was.
pub(crate) fn playlists_pressed(pin_state: &mut Signal<PinState>, screen_shows: bool) {
    let state = *pin_state.peek();
    if let PinState::Pinned { view } = state {
        pin_state.set(PinState::Pinned {
            view: pinned_playlists_view(view, screen_shows),
        });
    }
}

/// The global header's facts (design D7): the presented destination tabs, the
/// active one, and whether the Home content is present. The header paints the
/// same sections the Library panel narrows for its lists, so the two cannot
/// name different destinations.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct HeaderFacts {
    /// The presented destination tabs in catalog order.
    pub tabs: Vec<GuiLibraryTabFrame>,
    /// The active tab's position, or `None` while no tab is active.
    pub current_tab: Option<usize>,
    /// Whether the Home content is present, which the Home icon marks.
    pub home_active: bool,
}

/// Read the header's facts from the sections the frame carries.
#[must_use]
pub(crate) fn header_facts(sections: &Sections) -> HeaderFacts {
    let section = sections.library.cloned();
    HeaderFacts {
        tabs: section
            .as_ref()
            .map(|section| section.tabs.clone())
            .unwrap_or_default(),
        current_tab: section.as_ref().and_then(|section| section.current_tab),
        home_active: section.as_ref().is_some_and(|section| section.home_active),
    }
}
