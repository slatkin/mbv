//! The window's list interaction state (design D11 of
//! `gui-component-architecture`): one map keyed by a list instance's
//! [`GuiListId`], so a list level keeps no state of its own and no destination
//! owns a second copy of it.
//!
//! A list's entry holds what only the window knows: the native scroll offset
//! with its measured viewport, the hovered row, the open tree nodes, the
//! picked row, the `/` filter text with its field's open fact, the open header
//! dropdown, and the rename draft. Design D11 names the scroll, the hover, the
//! open nodes, the filter text, and the rename draft. Three more facts sit
//! beside them because no other owner exists: the *selected* row is the
//! window's own list state (each destination's neutral projection says so where
//! it maps the old `selected` field), and the filter field's and the header
//! dropdown's *open* facts are the interaction state of the FIELD and MENU the
//! list paints (the old Library store keeps them the same way).
//!
//! The core owns the data selection it derives from: a press sends a
//! [`GuiListAct`](crate::bridge::intent::GuiListAct) naming the row, and the
//! window writes the picked row it painted. Nothing here mirrors a section
//! value.
//!
//! A write that changes nothing marks no subscriber, so a measurement and the
//! element's own scroll mirror never chase each other, and the map stays quiet
//! while a list repaints. The scroll and offset rules themselves are the base's
//! ([`LIST BASE`](crate::window::components::list)): this module holds the
//! values and calls them.

use std::collections::HashMap;

use dioxus_native::prelude::*;

use crate::bridge::frame::list::{GuiChoiceId, GuiListId, GuiRowKey};
use crate::window::components::list::ListRow;
use crate::window::components::list::viewport::{
    ListScroll, RowHeights, clamp_scroll_top, measure_scroll_top, scroll_top_to_show_cursor,
};

/// One list's rename draft (design D11): the row whose name is being edited,
/// and the text the FIELD paints.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenameDraft {
    /// The row the draft renames.
    pub key: GuiRowKey,
    /// The draft text the field paints.
    pub draft: String,
}

/// One list instance's interaction state (design D11): the facts the window
/// owns for one [`GuiListId`].
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ListState {
    /// The list's native scroll offset and the viewport it measured.
    pub scroll: ListScroll,
    /// The row under the pointer, `None` while it is over no row.
    pub hover: Option<GuiRowKey>,
    /// The row the window picked, `None` while it picked none.
    pub selected: Option<GuiRowKey>,
    /// The tree nodes the user opened, in the order they opened.
    pub open: Vec<GuiRowKey>,
    /// The `/` filter's text: the list paints the rows whose title contains
    /// it, without case.
    pub filter: String,
    /// Whether the filter field holds the keyboard and paints.
    pub filter_open: bool,
    /// The header dropdown whose popover paints, `None` while none does.
    pub choice: Option<GuiChoiceId>,
    /// The rename draft, `None` while no row is being renamed.
    pub rename: Option<RenameDraft>,
}

/// The window's list state store (design D11): every list instance's
/// interaction state, keyed by its [`GuiListId`]. The root creates it once and
/// provides it as context; a list level reads its own entry and writes it
/// through these methods.
#[derive(Clone)]
pub struct ListStates {
    /// The per-list entries.
    lists: Signal<HashMap<GuiListId, ListState>>,
}

impl std::fmt::Debug for ListStates {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ListStates")
            .field("lists", &self.lists.peek().len())
            .finish()
    }
}

impl Default for ListStates {
    fn default() -> Self {
        Self::new()
    }
}

impl ListStates {
    /// The store a window start builds: no list has painted yet, so every
    /// entry is the empty one.
    #[must_use]
    pub fn new() -> Self {
        Self {
            lists: Signal::new(HashMap::new()),
        }
    }

    /// One list's interaction state: its entry, or the empty state while the
    /// list has not painted.
    #[must_use]
    pub fn state(&self, id: &GuiListId) -> ListState {
        self.lists.peek().get(id).cloned().unwrap_or_default()
    }

    /// Change one list's entry, marking its readers only when a value changed.
    fn write(&self, id: &GuiListId, change: impl FnOnce(&mut ListState)) {
        let held = self.state(id);
        let mut next = held.clone();
        change(&mut next);
        if next == held {
            return;
        }
        let id = id.clone();
        let mut lists = self.lists;
        lists.with_mut(|lists| {
            lists.insert(id, next);
        });
    }

    /// Write a scroll offset into a list's store, held inside the list's range:
    /// the settle a scroll key, a native scroll report, and a measurement
    /// share, so the store never holds an offset its rows cannot paint.
    pub fn set_scroll<Key, Extra>(
        &self,
        id: &GuiListId,
        rows: &[ListRow<Key, Extra>],
        heights: RowHeights,
        scroll_top: f32,
    ) {
        let held = self.state(id).scroll;
        let settled = ListScroll {
            scroll_top: clamp_scroll_top(rows, heights, scroll_top, held.viewport_height),
            viewport_height: held.viewport_height,
        };
        self.write(id, |state| state.scroll = settled);
    }

    /// Report a list's measured viewport height: the rows in view follow it,
    /// the offset stays inside the narrower range, and `selected` scrolls back
    /// into view when the measurement moved it.
    pub fn measure<Key: PartialEq, Extra>(
        &self,
        id: &GuiListId,
        rows: &[ListRow<Key, Extra>],
        heights: RowHeights,
        selected: Option<&Key>,
        viewport_height: f32,
    ) {
        let held = self.state(id);
        let settled = ListScroll {
            scroll_top: measure_scroll_top(rows, heights, selected, held.scroll, viewport_height),
            viewport_height,
        };
        self.write(id, |state| state.scroll = settled);
    }

    /// Scroll a list so `key` shows whole: the offset a rail press, a reveal,
    /// or a key that moves the list to a row leaves.
    pub fn reveal<Key: PartialEq, Extra>(
        &self,
        id: &GuiListId,
        rows: &[ListRow<Key, Extra>],
        heights: RowHeights,
        key: &Key,
    ) {
        let held = self.state(id).scroll;
        let settled = ListScroll {
            scroll_top: scroll_top_to_show_cursor(
                rows,
                heights,
                Some(key),
                held.scroll_top,
                held.viewport_height,
            ),
            viewport_height: held.viewport_height,
        };
        self.write(id, |state| state.scroll = settled);
    }

    /// Pick one row, or clear the pick with `None`.
    pub fn select(&self, id: &GuiListId, key: Option<GuiRowKey>) {
        self.write(id, |state| state.selected = key);
    }

    /// Mark one row as hovered, or clear the mark with `None`.
    pub fn set_hover(&self, id: &GuiListId, key: Option<GuiRowKey>) {
        self.write(id, |state| state.hover = key);
    }

    /// Open or close one tree node.
    pub fn set_open(&self, id: &GuiListId, key: &GuiRowKey, open: bool) {
        self.write(id, |state| {
            state.open.retain(|held| held != key);
            if open {
                state.open.push(key.clone());
            }
        });
    }

    /// Replace the `/` filter's text.
    pub fn set_filter(&self, id: &GuiListId, text: String) {
        self.write(id, |state| state.filter = text);
    }

    /// Open the filter field: `/` arms it, and it takes the keyboard.
    pub fn open_filter(&self, id: &GuiListId) {
        self.write(id, |state| state.filter_open = true);
    }

    /// Accept the filter: the field closes and the list keeps the text.
    pub fn accept_filter(&self, id: &GuiListId) {
        self.write(id, |state| state.filter_open = false);
    }

    /// Close the filter with Esc: the text goes with it, so a closed filter
    /// narrows nothing.
    pub fn close_filter(&self, id: &GuiListId) {
        self.write(id, |state| {
            state.filter_open = false;
            state.filter.clear();
        });
    }

    /// Open one header dropdown's popover, or close the open one with `None`.
    pub fn set_choice(&self, id: &GuiListId, choice: Option<GuiChoiceId>) {
        self.write(id, |state| state.choice = choice);
    }

    /// Open `choice`'s popover when it is closed, and close it when it is the
    /// open one.
    pub fn toggle_choice(&self, id: &GuiListId, choice: &GuiChoiceId) {
        self.write(id, |state| {
            state.choice = (state.choice.as_ref() != Some(choice)).then(|| choice.clone());
        });
    }

    /// Open or clear the rename draft.
    pub fn set_rename(&self, id: &GuiListId, draft: Option<RenameDraft>) {
        self.write(id, |state| state.rename = draft);
    }
}
