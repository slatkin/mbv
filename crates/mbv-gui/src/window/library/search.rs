//! The Search field's front-end state (design D12, row 12.1, the port of
//! `lib/library/search.ts`): the query text the field types, whether the field
//! holds the keyboard, and the one result row the keys highlight. The results
//! themselves are the core's — the frame carries them — so this state holds
//! only the facts the keys and the field own.
//!
//! The typing sends the debounced `searchQuery` command: the debounce keeps a
//! keystroke burst from sending one request per key, and it runs over the
//! window's [`Clock`] seam (D10), so a test injects a recording clock and no
//! test sleeps. The armed send's timer rides the state, and the timer the
//! clock passed consumes its own id — one settled query sends one command. The
//! close cancels the pending send with it, and Reset UI State resets this
//! state beside the interaction stores it resets; a pending send the reset
//! leaves armed sends the emptied query the reset held, as the TypeScript
//! reset does.
//!
//! The field also asks what it searches (change `expand-global-search-services`
//! design D5): the icon-only scope dropdown beside the input picks every
//! searchable Service or one, and every query the field sends carries the
//! scope the state holds then. The menu's open fact rides this state, and the
//! guard the trigger's own press arms rides the store beside the debounce
//! timer, so the Esc that closes the menu, the outside press that closes it,
//! and the blur the trigger causes all read and write one store.

use std::time::Duration;

use dioxus_native::prelude::*;
use mbv_ui_model::search_sidebar::{SearchScope, SearchService};

use crate::bridge::frame::list::{GuiListFrame, GuiListRowFrame, GuiRowRole};
use crate::bridge::library::GuiLibraryCommand;
use crate::window::clock::TimerId;

use super::state::LibraryState;

/// The query typing waits this long before the command sends (row 12.1).
const SEARCH_DEBOUNCE: Duration = Duration::from_millis(200);

/// The Search field's front-end state (`search.ts`'s `LibrarySearchState`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibrarySearchState {
    /// Whether a mounted Search control paints the field (design D3, step 3):
    /// the top bar's `LibrarySearchControl` while it is expanded. The key router arms and routes the field only on this fact, so a
    /// chord never arms a field whose element no window paints.
    pub mounted: bool,
    /// Whether the Search field holds the keyboard (design D3, step 2): the
    /// key router's gate.
    pub focused: bool,
    /// The field's text, as the keys typed it.
    pub query: String,
    /// The highlighted result's row id, or `None` while none is. The id
    /// survives a new results frame that still carries it.
    pub highlight: Option<String>,
    /// What the query searches (change `expand-global-search-services` design
    /// D5): every searchable Service, or the one the scope menu picked. Each
    /// query the field sends carries it, so a narrowed search asks one
    /// Service.
    pub scope: SearchScope,
    /// Whether the scope dropdown's menu paints (design D5): the trigger's
    /// press toggles it, and an outside press or the first Esc closes it.
    pub scope_menu_open: bool,
}

/// The state a fresh session starts with (`search.ts`'s
/// `initialLibrarySearch`).
#[must_use]
pub fn initial_library_search() -> LibrarySearchState {
    LibrarySearchState {
        mounted: false,
        focused: false,
        query: String::new(),
        highlight: None,
        scope: SearchScope::All,
        scope_menu_open: false,
    }
}

impl LibraryState {
    /// The top bar's Search control paints the field (design D3, step 3):
    /// `LibrarySearchControl` while it is expanded, in every screen but Settings. The mount sets this fact, and
    /// teardown retracts it with the focus fact — an arrangement change that
    /// unmounts the control under an armed field must not leave the keyboard
    /// armed where no element holds it.
    pub fn mount_search_field(&self) {
        let mut search = self.search;
        if search.peek().mounted {
            return;
        }
        search.with_mut(|s| s.mounted = true);
    }

    /// Retract the mount fact with the focus fact. The query text stays: the
    /// core keeps its live query, so a remounted field paints the same search.
    /// The scope menu closes with the field it hangs off (design D5): no
    /// trigger paints it, so a stale open fact must not eat the first Esc.
    pub fn unmount_search_field(&self) {
        let held = self.search.peek().clone();
        if !held.mounted && !held.focused && !held.scope_menu_open && !*self.scope_press.peek() {
            return;
        }
        let mut search = self.search;
        search.with_mut(|s| {
            s.mounted = false;
            s.focused = false;
            s.scope_menu_open = false;
        });
        let mut press = self.scope_press;
        press.set(false);
    }

    /// Whether a mounted Search control paints the field (design D3, step 3):
    /// the key router's second gate, beside the keyboard hold.
    #[must_use]
    pub fn search_field_mounted(&self) -> bool {
        self.search.peek().mounted
    }

    /// Focus the Search field (design D3, step 3): the `Ctrl+K` chord. The
    /// Search control's input follows this fact into focus, and its focus
    /// event confirms the same fact back.
    pub fn focus_search_field(&self) {
        let mut search = self.search;
        if search.peek().focused {
            return;
        }
        search.with_mut(|s| s.focused = true);
    }

    /// Whether the Search field holds the keyboard (design D3, step 2): the
    /// key router asks this before the panel's other keys route.
    #[must_use]
    pub fn search_field_focused(&self) -> bool {
        self.search.peek().focused
    }

    /// The Services the core lets the Search ask (change
    /// `expand-global-search-services` design D5). A window that carries no
    /// Library section yet reads as no scope choice, so the combo paints the
    /// field alone.
    #[must_use]
    pub fn searchable_services(&self) -> Vec<SearchService> {
        self.sections
            .library
            .cloned()
            .map_or_else(Vec::new, |section| section.searchable_services.clone())
    }

    /// The epoch a result activation bumps (change
    /// `expand-global-search-services` design D5), `0` while the window carries
    /// no Library section yet.
    #[must_use]
    pub fn search_reset_epoch(&self) -> u64 {
        self.sections
            .library
            .cloned()
            .map_or(0, |section| section.search_reset_epoch)
    }

    /// What the Search asks (change `expand-global-search-services` design D5):
    /// every searchable Service, or the one the scope menu picked. The
    /// control paints it, and every query the field sends carries it.
    #[must_use]
    pub fn search_scope(&self) -> SearchScope {
        self.search.peek().scope
    }

    /// Whether the scope dropdown's menu paints (design D5): the key router
    /// answers Esc on it before the rest of the Search keys, and an outside
    /// press closes it.
    #[must_use]
    pub fn search_scope_menu_open(&self) -> bool {
        self.search.peek().scope_menu_open
    }

    /// Open or close the scope dropdown's menu (design D5). The write retracts
    /// the trigger's press guard: the press it guarded has opened or closed
    /// the menu by now, so the next press arms its own.
    pub fn set_search_scope_menu_open(&self, open: bool) {
        let held_open = self.search.peek().scope_menu_open;
        let pressed = *self.scope_press.peek();
        if held_open == open && !pressed {
            return;
        }
        if held_open != open {
            let mut search = self.search;
            search.with_mut(|s| s.scope_menu_open = open);
        }
        let mut press = self.scope_press;
        press.set(false);
    }

    /// Toggle the scope dropdown's menu from its trigger (design D5): a press
    /// on the trigger opens or closes it. Closing hands the keyboard back to
    /// the input, so the field keeps typing after the press that dismissed the
    /// menu — the opening press leaves the keyboard with the trigger, and the
    /// press on the input takes it back.
    pub fn toggle_search_scope_menu(&self) {
        let open = !self.search_scope_menu_open();
        self.set_search_scope_menu_open(open);
        if !open {
            self.focus_search_field();
        }
    }

    /// Arm the guard a press on the scope trigger sets (design D5): the press
    /// blurs the input before the menu opens, so
    /// [`Self::blur_search_field`] must not collapse the combo under it. The
    /// blur or the toggle consumes the guard.
    pub fn mark_search_scope_press(&self) {
        if *self.scope_press.peek() {
            return;
        }
        let mut press = self.scope_press;
        press.set(true);
    }

    /// A press outside the Search combo closes its scope menu (design D5):
    /// the root's press lands here wherever in the window it lands. An empty
    /// field the press left unfocused has no search to keep, so the control
    /// resets to its icon with the menu — the query, the highlight, and the
    /// scope back to every Service, because a dismissed search keeps nothing
    /// (the `gui-client` spec's *Global Search state is non-persistent*); a
    /// held query keeps the expansion as the search context, as a blur does.
    /// The close retracts the trigger's press guard whether or not a menu stood
    /// open: a press that aborted — it neither blurred the input nor toggled the
    /// menu — must not leave a guard that swallows a later blur's collapse.
    pub fn close_search_scope_menu(&self) {
        self.retract_search_scope_press();
        if !self.search_scope_menu_open() {
            return;
        }
        self.set_search_scope_menu_open(false);
        let empty = self.search.peek().query.is_empty();
        if empty && !self.search.peek().focused {
            self.reset_search_field();
        }
    }

    /// Pick what the Search asks (design D5): the scope menu's choice. The
    /// pending debounce send goes first — a settled keystroke's timer would
    /// otherwise send its query a second time under the new scope — then the
    /// scope lands with the menu closed and the keyboard back in the field,
    /// and a held query asks at once, so the results follow the pick with no
    /// keystroke.
    pub fn set_search_scope(&self, scope: SearchScope) {
        self.cancel_search_send();
        let mut search = self.search;
        search.with_mut(|s| {
            s.scope = scope;
            s.scope_menu_open = false;
        });
        let mut press = self.scope_press;
        press.set(false);
        self.focus_search_field();
        let query = self.search.peek().query.clone();
        if !query.is_empty() {
            self.link
                .library(GuiLibraryCommand::SearchQuery { query, scope });
        }
    }

    /// Return the scope to every Service when the picked one leaves the
    /// searchable set (change `expand-global-search-services` design D5).
    ///
    /// The departure lands in the background — the user may be typing in
    /// another field — so the write takes no keyboard: the focus stays where the
    /// user left it, and the menu the departure invalidated closes with the
    /// pick. A held query is asked again under `All`, because the core paints
    /// what its own store holds: leaving the core on the departed Service would
    /// keep painting hits that Service can no longer answer (PR 1165 review).
    /// The pending debounce send goes first, as it does on a pick, so the
    /// settled keystroke's timer never sends the same query a second time.
    pub fn reset_search_scope_quietly(&self) {
        let (scope, open, query) = {
            let held = self.search.peek();
            (held.scope, held.scope_menu_open, held.query.clone())
        };
        if scope == SearchScope::All && !open {
            return;
        }
        self.cancel_search_send();
        let mut search = self.search;
        search.with_mut(|s| {
            s.scope = SearchScope::All;
            s.scope_menu_open = false;
        });
        if !query.is_empty() {
            self.link.library(GuiLibraryCommand::SearchQuery {
                query,
                scope: SearchScope::All,
            });
        }
    }

    /// The field lost the keyboard: a press took the focus elsewhere (the
    /// component's blur). The Esc close lands on the same fact. A blur while
    /// the query is empty also resets the field to its icon (user request
    /// 2026-11-30): an empty field has no search to keep, so the query, the
    /// highlight, and the scope go back to the fresh state — the `gui-client`
    /// spec's *Global Search state is non-persistent* holds for a gone search
    /// whatever dismissed it. A blur with a non-empty query keeps the expansion
    /// open as the search context, and so does a blur under the open scope menu
    /// or under a press on its trigger (design D5) — the press that opened the
    /// menu is not the search's end.
    pub fn blur_search_field(&self) {
        let mut search = self.search;
        if search.peek().focused {
            search.with_mut(|s| s.focused = false);
        }
        // The blur is the event the trigger's guard protects, so the blur
        // consumes it: the press it guarded has no second blur to survive.
        let pressed = *self.scope_press.peek();
        if pressed {
            let mut press = self.scope_press;
            press.set(false);
        }
        let held_open = self.search.peek().scope_menu_open;
        if !pressed && !held_open && self.search.peek().query.is_empty() {
            self.reset_search_field();
        }
    }

    /// The field's text changed: the typing keeps the text locally and
    /// schedules the debounced query send. An emptied field clears at once —
    /// there is no query left to wait for — and the clear carries the live
    /// scope, as every query send does. A fresh keystroke replaces the pending
    /// send, never stacks one.
    pub fn set_search_query(&self, query: String) {
        self.cancel_search_send();
        let mut search = self.search;
        if search.peek().query != query {
            search.with_mut(|s| s.query.clone_from(&query));
        }
        if query.is_empty() {
            let scope = self.search.peek().scope;
            self.link
                .library(GuiLibraryCommand::SearchQuery { query, scope });
            return;
        }
        let timer = self.clock.after(SEARCH_DEBOUNCE);
        let mut send = self.search_send;
        send.set(Some(timer));
    }

    /// Close the Search field with Esc (design D3, step 2): the field clears
    /// and gives the keyboard back, the core closes the results section, and the
    /// control collapses to its icon (user request 2026-11-30). The reset
    /// clears the scope back to every Service (design D5): a dismissed search
    /// keeps nothing, so the next one starts wide.
    pub fn close_library_search(&self) {
        self.reset_search_field();
        self.link.library(GuiLibraryCommand::SearchClose);
    }

    /// Hold the highlighted result's row id, or `None` while none is. An id
    /// the state already holds writes nothing, so the Search control's
    /// keep-the-highlight effect never loops on itself.
    pub fn set_search_highlight(&self, highlight: Option<String>) {
        let mut search = self.search;
        if search.peek().highlight == highlight {
            return;
        }
        search.with_mut(|s| s.highlight = highlight);
    }

    /// Move the highlighted result `step` rows (design D12, row 12.1): the
    /// rows compare by id, never object identity, so a new results frame
    /// keeps the held highlight whenever its id survives. An arrow with no
    /// results or no held id takes the end it walks from. The walk sees only
    /// the hits: the results group under Service headings with spacers between
    /// the groups (change `expand-global-search-services` design D5), and a
    /// heading or a spacer takes no press, so no arrow lands on one.
    pub fn move_search_highlight(&self, step: i32, search: Option<&GuiListFrame>) {
        let Some(search) = search else {
            return;
        };
        let leaves: Vec<&GuiListRowFrame> = search
            .rows
            .iter()
            .filter(|row| row.role == GuiRowRole::Leaf)
            .collect();
        if leaves.is_empty() {
            return;
        }
        let count = leaves.len();
        let held = self.search.peek().highlight.clone();
        let at = leaves
            .iter()
            .position(|row| Some(row.key.as_str()) == held.as_deref());
        let next = match at {
            None => {
                if step > 0 {
                    0
                } else {
                    count - 1
                }
            }
            Some(at) => {
                let moved = if step > 0 {
                    at.saturating_add(step.unsigned_abs() as usize)
                } else {
                    at.saturating_sub(step.unsigned_abs() as usize)
                };
                moved.min(count - 1)
            }
        };
        if let Some(row) = leaves.get(next) {
            self.set_search_highlight(Some(row.key.as_str().to_owned()));
        }
    }

    /// Activate the found row (design D12, row 12.1): Enter on the highlight,
    /// or the row's press. The command carries the row's stable id and item
    /// type as the frame painted them, and the core opens it. The pending
    /// query send goes with it — an activation answers the query — and the
    /// control collapses to its icon with it (user request 2026-11-30). The
    /// reset clears the query, the highlight, and the scope back to every
    /// Service (design D5).
    pub fn activate_search_row(&self, list: &crate::bridge::frame::list::GuiListId, key: &str) {
        self.reset_search_field();
        self.link.list(crate::bridge::intent::GuiListIntent::new(
            list.clone(),
            crate::bridge::intent::GuiListAct::Activate(
                crate::bridge::frame::list::GuiRowKey::new(key),
            ),
        ));
    }

    /// Activate the highlighted result, if the carried results hold one
    /// (design D12, row 12.1). No highlight sends nothing.
    pub fn activate_search_highlight(&self, search: Option<&GuiListFrame>) {
        let Some(search) = search else {
            return;
        };
        let held = self.search.peek().highlight.clone();
        if let Some(row) = search
            .rows
            .iter()
            .find(|row| Some(row.key.as_str()) == held.as_deref())
        {
            self.activate_search_row(&search.id, row.key.as_str());
        }
    }

    /// Reset the field to its fresh state (design D3, step 2; D5): the pending
    /// send goes, the trigger's press guard is retracted, the field clears with
    /// its scope back to every Service, and the control collapses to its icon.
    /// Every dismissal of the field — the Esc close, a result's activation, and
    /// the core's reset epoch — resets it here. A pointer press on a result
    /// takes the epoch path, since the press never reaches
    /// [`Self::activate_search_row`].
    pub(crate) fn reset_search_field(&self) {
        self.cancel_search_send();
        self.retract_search_scope_press();
        let mut search = self.search;
        search.set(initial_library_search());
        self.collapse_search();
    }

    /// Retract the trigger's press guard, if it is armed (design D5): the
    /// press it guarded is over — its blur or its toggle consumed it, or the
    /// press aborted with neither — so no later blur reads it as its own.
    fn retract_search_scope_press(&self) {
        if !*self.scope_press.peek() {
            return;
        }
        let mut press = self.scope_press;
        press.set(false);
    }

    /// Drop the pending query send, if one is (D10): a pending send cancels
    /// before the next one arms.
    fn cancel_search_send(&self) {
        let pending = *self.search_send.peek();
        if let Some(timer) = pending {
            self.clock.cancel(timer);
            let mut send = self.search_send;
            send.set(None);
        }
    }

    /// The query send the debounce armed (D10): the timer the clock passed
    /// consumes its own id, and one settled query sends one command — the
    /// field's text and the scope as the state holds them now, not the ones
    /// the keystroke scheduled. Returns whether the timer was the debounce's
    /// own, so the drain keeps it out of `FiredTimers`.
    #[must_use]
    pub fn on_search_timer(&self, timer: TimerId) -> bool {
        if *self.search_send.peek() != Some(timer) {
            return false;
        }
        let mut send = self.search_send;
        send.set(None);
        let (query, scope) = {
            let held = self.search.peek();
            (held.query.clone(), held.scope)
        };
        self.link
            .library(GuiLibraryCommand::SearchQuery { query, scope });
        true
    }
}

#[cfg(test)]
mod tests;
