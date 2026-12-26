//! The Library panel's own state (`add-gui-library-panel` design D1, the port
//! of `lib/library/state.ts`): what the window content owns and the core never
//! reads there. Two kinds stay apart — the content the `library` window
//! section carries, and the interaction state the panel's keys and controls
//! move.
//!
//! The core owns the data selection (which collections are selected, the picked
//! item), so nothing here mirrors it: a press on a neutral header dropdown's
//! entry sends the command the frame names, and the frame carries the choice
//! back. A neutral dropdown's open fact and filter text live in the window's
//! list map (`ListStates::choice`).

use dioxus_native::prelude::*;

use crate::bridge::frame::library::GuiLibrarySection;
use crate::bridge::frame::list::GuiRowKey;
use crate::bridge::library::GuiLibraryCommand;
use crate::window::arrangement::GuiArrangement;
use crate::window::channel::CoreLink;
use crate::window::clock::Clock;
use crate::window::list_states::ListStates;
use crate::window::sections::Sections;

use std::sync::Arc;

/// The right-click item menu's facts (`state.ts`'s `rowMenu`): the row a row
/// right-press named, with the pointer position it opened at. The menu paints
/// only while the frame carries that row's entries, so a stale open state
/// paints nothing.
#[derive(Debug, Clone, PartialEq)]
pub struct RowMenu {
    /// The row the right-press named, by its destination identity.
    pub row: crate::gui_core::GuiLibraryMenuRow,
    /// The pointer's client x when the menu opened.
    pub x: f32,
    /// The pointer's client y when the menu opened.
    pub y: f32,
}

/// The Library panel's interaction state (`state.ts`'s `LibraryUiState`).
#[derive(Debug, Clone, PartialEq)]
pub struct LibraryUiState {
    /// The navigation rail's set index (design D4 of
    /// `add-miniview-navigation-rail`): which of the rail's sets paints, held
    /// here because the rail unmounts when the Queue and a library swap. A pin
    /// change and Reset UI State set it to 0, and the paint holds it within the
    /// set count the rail resolved.
    pub rail_set_index: usize,
    /// Whether the top bar's Search control is expanded (user request
    /// 2026-11-30): `false` paints the Search icon, `true` paints the field
    /// inline in the bar.
    pub search_expanded: bool,
    /// Whether the Narrow arrangement's Hero overlay is dismissed (design D4,
    /// D3): only the row menu's View Detail paints it again — a press or a pick
    /// never does — and Esc or a press on its backdrop closes it.
    pub hero_dismissed: bool,
    /// Whether the Wide Hero pane is collapsed to its rail (user request
    /// 2026-12-08): the Hero footer's chevron toggles it, the same toggle in
    /// both directions. The Narrow overlay and the Mini view paint no pane,
    /// so the fact rides unused there.
    pub hero_collapsed: bool,
    /// The item whose Hero overview paints in full (`gui-library-first-layout`
    /// design D4): the expanded fact names the item on show, so the overview
    /// of any other item stays cut. `None` while every overview is cut.
    pub overview_expanded: Option<GuiRowKey>,
    /// The right-click item menu (the row-menu command), `None` while no
    /// right-click menu is up.
    pub row_menu: Option<RowMenu>,
}

impl LibraryUiState {
    /// The state a freshly mounted window content starts with
    /// (`state.ts`'s `initialLibraryUi`).
    #[must_use]
    pub fn initial() -> Self {
        Self {
            // The rail paints its first set until a press advances it.
            rail_set_index: 0,
            search_expanded: false,
            // No View Detail has happened yet: the Narrow arrangement shows
            // the list, not an overlay Hero for the core's default row.
            hero_dismissed: true,
            // The pane paints at its full width: no collapse has happened.
            hero_collapsed: false,
            // No overview has been expanded yet: every Hero shows its cut.
            overview_expanded: None,
            row_menu: None,
        }
    }
}

/// The window's Library interaction store (D15): the port of `state.ts`'s
/// module-level stores as one context-provided struct. The root creates it
/// once and provides it as context; the key router and the painters read and
/// write it. A clone shares every field's storage, so the key router's closure
/// and the painters see one state.
#[derive(Clone)]
pub struct LibraryState {
    /// The panel's interaction state (`state.ts`'s `libraryUi`).
    pub ui: Signal<LibraryUiState>,
    /// The Search field's state (`search.ts`'s `librarySearch`).
    pub search: Signal<super::search::LibrarySearchState>,
    /// The pending query send's timer (D10), or `None` while none is armed.
    pub search_send: Signal<Option<crate::window::clock::TimerId>>,
    /// Whether a press on the Search control's scope trigger is under way
    /// (change `expand-global-search-services` design D5). The trigger's press
    /// blurs the input before the menu opens, so the blur alone would collapse
    /// the combo under the press that opens it: the trigger arms this guard on
    /// its own press, and the blur, the toggle, and the pick consume it.
    pub scope_press: Signal<bool>,
    /// Whether the top bar's "+N" menu is open (`gui-library-tab-bar`): it lists
    /// the destinations that do not fit the row. Escape and a press outside it
    /// close it, and a pick closes it.
    pub tabs_menu_open: Signal<bool>,
    /// The playhead's predicted position, in ticks (design D5): the
    /// Audiobooks chapter Workspace reads it to mark the playing chapter row.
    /// The playhead's own memo, shared — never a second prediction.
    pub playhead_position: Memo<f64>,
    /// The section reads the interaction state resolves against
    /// (`parts.ts`'s readers over the `libraryList` and `libraryDetail`
    /// stores).
    pub sections: Sections,
    /// The core link the Library commands go through
    /// (`lib/bridge/library.ts`'s `sendLibraryCommand`).
    pub link: CoreLink,
    /// The clock the Search query's debounce arms (D10).
    pub clock: Arc<dyn Clock>,
    /// The active tab the carried Library list section last named (design D2
    /// of `gui-pointer-target-interaction`), `None` before the first carried
    /// section. The destination reset rides a change of this value, so the
    /// reset does not depend on which surface opened the destination.
    pub last_destination_tab: Signal<Option<Option<usize>>>,
    /// The Find in Library clear id the panel last answered (change
    /// `expand-global-search-services` design D5), 0 before the first id it
    /// saw. The root holds it, not the panel: a find that settles while
    /// another surface covers the Library column bumps the id before the panel
    /// mounts, and the `/` filter the bump must clear lives in the root's list
    /// state, so it outlives the panel too (PR 1165 review).
    pub last_clear_filter_id: Signal<u64>,
}

impl std::fmt::Debug for LibraryState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LibraryState")
            .field("ui", &self.ui.peek().clone())
            .finish_non_exhaustive()
    }
}

impl LibraryState {
    /// The store a window start builds: the freshly mounted interaction
    /// state over the current sections, core link, and the playhead's
    /// predicted position (the Audiobooks chapter Workspace's marked row reads
    /// it).
    #[must_use]
    pub fn new(
        sections: Sections,
        link: CoreLink,
        playhead_position: Memo<f64>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            ui: Signal::new(LibraryUiState::initial()),
            search: Signal::new(super::search::initial_library_search()),
            search_send: Signal::new(None),
            scope_press: Signal::new(false),
            tabs_menu_open: Signal::new(false),
            playhead_position,
            sections,
            link,
            clock,
            last_destination_tab: Signal::new(None),
            last_clear_filter_id: Signal::new(0),
        }
    }

    /// Whether the Library panel shows (design D2, D10, D12): the Library
    /// section's value names an active destination to paint. The window mounts
    /// the panel on this one fact and the key router gates on it, so no Library
    /// key acts while the panel paints nothing.
    #[must_use]
    pub fn library_shown(section: Option<&GuiLibrarySection>) -> bool {
        section.is_some()
    }

    /// Whether the active destination paints a Hero (design D4, D12;
    /// emby-favourites design D6): every destination's detail carries a `hero`,
    /// `None` while none is picked, and the Favourites view carries its picked
    /// favourite's Hero on the list part instead — the same fact the panel's
    /// paint side reads, so the key side opens and closes the overlay the pane
    /// paints.
    #[must_use]
    fn library_paints_hero(&self) -> bool {
        self.sections
            .library
            .peek()
            .as_deref()
            .is_some_and(|section| section.hero.is_some())
    }

    /// Return the navigation rail to its first set (design D4 of
    /// `add-miniview-navigation-rail`): a pin change lands here, so the sections
    /// the change made fill the rail's first set. A write while the index is
    /// already 0 changes nothing.
    pub fn reset_rail_set(&self) {
        if self.ui.peek().rail_set_index == 0 {
            return;
        }
        let mut ui = self.ui;
        ui.with_mut(|ui| ui.rail_set_index = 0);
    }

    /// Advance the navigation rail by one set, wrapping past the last (design
    /// D4 of `add-miniview-navigation-rail`): `sets` is the set count the paint
    /// resolved, so the index stays within it and the first set follows the
    /// last. No set at all leaves the index where it is.
    ///
    /// The press starts from the set the paint shows, which is the stored index
    /// held within `sets` (PR 1164 review): a stored index above the set count,
    /// left there by a window that grew taller and lost sets, would otherwise
    /// advance to the very set it already shows.
    pub fn advance_rail_set(&self, sets: usize) {
        if sets == 0 {
            return;
        }
        let mut ui = self.ui;
        ui.with_mut(|ui| {
            let shown = ui.rail_set_index.min(sets - 1);
            ui.rail_set_index = (shown + 1) % sets;
        });
    }

    /// Expand the top bar's Search control (user request 2026-11-30): the
    /// icon's press and the `Ctrl+K` chord land here. The field mounts on the
    /// fact, and the focus fact the caller arms follows into DOM focus then. An
    /// expand while already expanded is a no-op.
    pub fn expand_search(&self) {
        if self.search_expanded() {
            return;
        }
        let mut ui = self.ui;
        ui.with_mut(|ui| ui.search_expanded = true);
    }

    /// Collapse the top bar's Search control back to its icon (user request
    /// 2026-11-30): Esc (`close_library_search`), a result activation, and a
    /// blur while the query is empty land here. A collapse while already
    /// collapsed is a no-op.
    pub fn collapse_search(&self) {
        if !self.search_expanded() {
            return;
        }
        let mut ui = self.ui;
        ui.with_mut(|ui| ui.search_expanded = false);
    }

    /// Whether the top bar's Search control is expanded (user request
    /// 2026-11-30). The control paints the field inline on this fact, and the
    /// field's mount fact follows it.
    #[must_use]
    pub fn search_expanded(&self) -> bool {
        self.ui.peek().search_expanded
    }

    /// Whether the top bar's "+N" menu is open (`gui-library-tab-bar`).
    #[must_use]
    pub fn tabs_menu_open(&self) -> bool {
        *self.tabs_menu_open.peek()
    }

    /// Open or close the "+N" menu. A write that changes nothing does nothing.
    pub fn set_tabs_menu_open(&self, open: bool) {
        if self.tabs_menu_open() == open {
            return;
        }
        let mut menu = self.tabs_menu_open;
        menu.set(open);
    }

    /// Toggle the "+N" menu: the button's press.
    pub fn toggle_tabs_menu(&self) {
        self.set_tabs_menu_open(!self.tabs_menu_open());
    }

    /// Close the "+N" menu: Escape, an outside press, and a pick.
    pub fn close_tabs_menu(&self) {
        self.set_tabs_menu_open(false);
    }

    /// Whether the Narrow arrangement paints the Hero overlay (design D4, D3):
    /// a picked item, an arrangement that overlays rather than splits, and no
    /// dismissal since the row menu's View Detail. The Hero is the Music Hero, the Home Hero, the
    /// Shows Hero, or a plain Emby library's Hero (design D12), whichever
    /// destination is active — or the Favourites Hero, which rides the list
    /// part while that view paints (emby-favourites design D6). Esc and a press
    /// on the backdrop close it. The
    /// `arrangement` is the one value the window hands both this predicate's
    /// caller and the panel's paint (design D4): the keys never read a report
    /// that may not have landed yet.
    #[must_use]
    pub fn hero_overlay_open(&self, ui: &LibraryUiState, arrangement: GuiArrangement) -> bool {
        arrangement == GuiArrangement::Narrow && !ui.hero_dismissed && self.library_paints_hero()
    }

    /// Open the destination tab at `position`: the command goes to the core,
    /// and the carried `current_tab` the core answers with runs the
    /// destination reset ([`Self::settle_destination_tab`]), so this press and
    /// every other way of opening a destination share one reset.
    pub fn open_destination(&self, position: usize) {
        self.link
            .library(GuiLibraryCommand::OpenDestination { position });
    }

    /// Reset the state an open leaves behind (design D2 of
    /// `gui-pointer-target-interaction`): the core's default row is not a
    /// pick, so the Narrow arrangement shows the new destination's list and
    /// paints no overlay Hero, and an open row menu or neutral header dropdown
    /// closes (gui-collection-dropdown design D7, D8: a destination change
    /// closes the dropdown and clears its filter). The neutral dropdowns' open
    /// fact is the window list map's, so `lists` closes those.
    pub fn reset_for_destination(&self, lists: &ListStates) {
        let mut ui = self.ui;
        ui.with_mut(|ui| {
            ui.hero_dismissed = true;
            ui.row_menu = None;
        });
        lists.close_choices();
    }

    /// Run the destination reset when the carried active tab changes from the
    /// last value the window saw (design D2 of
    /// `gui-pointer-target-interaction`): a press on a tab, a window digit, a
    /// router tab step, and the launch restore's open all change
    /// `current_tab`, so they share this one reset. The first value seen only
    /// sets the baseline, so a window start paints the restored destination as
    /// the launch left it. `lists` is the window's list map, which holds the
    /// neutral header dropdowns' open fact.
    #[must_use]
    pub fn settle_destination_tab(&self, current_tab: Option<usize>, lists: &ListStates) -> bool {
        let mut last = self.last_destination_tab;
        let previous = *last.peek();
        if previous == Some(current_tab) {
            return false;
        }
        last.set(Some(current_tab));
        if previous.is_some() {
            self.reset_for_destination(lists);
            return true;
        }
        false
    }

    /// Close the Narrow Hero overlay (design D3): Esc while it paints, and a press
    /// on its backdrop. A later View Detail paints it again.
    pub fn close_library_hero(&self) {
        let mut ui = self.ui;
        ui.with_mut(|ui| ui.hero_dismissed = true);
    }

    /// Whether the Wide Hero pane is collapsed to its rail (user request
    /// 2026-12-08). A peek read: the paint side reads the state through its
    /// own subscribed read of [`Self::ui`], so this stays for handlers.
    #[must_use]
    pub fn hero_collapsed(&self) -> bool {
        self.ui.peek().hero_collapsed
    }

    /// Toggle the Wide Hero pane's collapse (user request 2026-12-08): the
    /// Hero footer's chevron press, the same toggle in both directions, as
    /// the Queue panel's collapse toggle is.
    pub fn toggle_library_hero_collapse(&self) {
        let mut ui = self.ui;
        ui.with_mut(|ui| ui.hero_collapsed = !ui.hero_collapsed);
    }

    /// View Detail, the row menu's entry (user request 2026-11-20): the menu
    /// closes and the Narrow Hero overlay paints for the row the right-click
    /// selected. It is the only way the overlay opens.
    pub fn view_library_detail(&self) {
        let mut ui = self.ui;
        ui.with_mut(|ui| {
            ui.hero_dismissed = false;
            ui.row_menu = None;
        });
    }

    /// Whether the Hero's overview paints in full for `item` (design D4 of
    /// `gui-library-first-layout`): the expanded fact names the item on show,
    /// so a new pick shows the new overview cut.
    #[must_use]
    pub fn hero_overview_expanded(&self, item: Option<&GuiRowKey>) -> bool {
        let Some(item) = item else {
            return false;
        };
        self.ui.read().overview_expanded.as_ref() == Some(item)
    }

    /// Expand or cut the Hero's overview for `item` (design D4 of
    /// `gui-library-first-layout`): the fact names the item the press showed,
    /// and a Hero that names no item keeps its cut.
    pub fn set_hero_overview(&self, item: Option<&GuiRowKey>, expanded: bool) {
        let mut ui = self.ui;
        ui.with_mut(|ui| {
            ui.overview_expanded = if expanded { item.cloned() } else { None };
        });
    }

    /// Drop the Hero overview's expanded fact when the Hero paints another item
    /// (design D4 of `gui-library-first-layout`): the fact names the item the
    /// press showed, so a Hero on another item shows its cut overview, and a
    /// later pick of the former item shows its cut overview again. A Hero that
    /// names no item drops the fact too. A write happens only while the fact
    /// names some other item, so the paint's own render subscribes to nothing
    /// here.
    pub fn settle_hero_overview_item(&self, item: Option<&GuiRowKey>) {
        let shown = self.ui.peek().overview_expanded.clone();
        if shown.is_none() || shown.as_ref() == item {
            return;
        }
        let mut ui = self.ui;
        ui.with_mut(|ui| ui.overview_expanded = None);
    }

    /// Close the right-click item menu: a chosen entry closes it, and so do Esc,
    /// a press outside it, and a scroll of the surface the row painted in.
    pub fn close_library_row_menu(&self) {
        let mut ui = self.ui;
        ui.with_mut(|ui| ui.row_menu = None);
    }

    /// Run the right-click menu's entry at `index` for the row the core's own
    /// menu frame names: the same menu-entry command the Hero's menu sends,
    /// resolved by that row's stable id in the core.
    pub fn run_library_row_menu_entry(
        &self,
        row: crate::gui_core::GuiLibraryMenuRow,
        index: usize,
    ) {
        self.link
            .library(GuiLibraryCommand::MenuEntry { row, index });
    }
}

#[cfg(test)]
mod tests;
