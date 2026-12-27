//! The window's list interaction state (design D11 of
//! `gui-component-architecture`): one map keyed by a list instance's
//! [`GuiListId`], so a list level keeps no state of its own and no destination
//! owns a second copy of it.
//!
//! A list's entry holds what only the window knows: the native scroll offset
//! with its measured viewport, the hovered row, the open tree nodes, the album
//! section a Tracklist body paints open, the picked row, the `/` filter text
//! with its field's open fact, the open header dropdown, and the rename draft.
//! Design D11 names the scroll, the hover, the open nodes, the filter text, and
//! the rename draft. Three more facts sit beside them because no other owner
//! exists: the filter field's and the header dropdown's *open* facts are the
//! interaction state of the FIELD and MENU the list paints (the old Library
//! store keeps them the same way), and the *picked* row is the window's own
//! only where the core picks none — the Search results' highlight, the
//! Playlists screen's pick, and the display-only Upcoming rows. Every other
//! list fills the row the core's frame carries as its pick (design D6), so the
//! fill names the row the Hero shows.
//!
//! The scroll position lives in a [`Signal`] of its own per list, so LIST
//! BASE's drag reads the offset live while a wheel moves it, and a write that
//! changes nothing marks no subscriber. The signal belongs to the app's root
//! scope, so it outlives the list component that paints it and keeps a
//! destination's scroll across a tab switch. Beside it sits the list's painted
//! facts ([`PaintedLayout`]): the layout the view built and a tree's open facts,
//! published once per render, so a movement key measures against the rows the
//! user sees without building a row.
//!
//! The core owns the data selection the window writes here from: a press sends
//! a [`GuiListAct`](crate::bridge::intent::GuiListAct) naming the row, and the
//! window writes the picked row it painted. Nothing here mirrors a value the
//! core owns — the album section is the window's own open fact. The scroll and
//! offset rules themselves are the base's
//! ([`LIST BASE`](crate::window::components::list)): this module holds the
//! values and calls them.

use std::collections::HashMap;
use std::sync::Arc;

use dioxus_native::prelude::*;

use crate::bridge::frame::hero::GuiSectionSeed;
use crate::bridge::frame::list::{GuiChoiceId, GuiListId, GuiListRowFrame, GuiRowKey};
use crate::window::clock::TimerId;
use crate::window::components::list::ListRow;
use crate::window::components::list::viewport::{
    ListMove, ListScroll, RowLayout, clamp_scroll_top_to, initial_list_scroll, measure_scroll_top,
    scroll_step,
};

#[cfg(test)]
mod tests;

mod selection_seed;
pub use selection_seed::SelectionSeed;

use selection_seed::open_ancestor;

/// One list's rename draft (design D11): the row whose name is being edited,
/// and the text the FIELD paints.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenameDraft {
    /// The row the draft renames.
    pub key: GuiRowKey,
    /// The draft text the field paints.
    pub draft: String,
}

/// The rows one open or close moves, and the timer that retires them (change
/// `tree-accordion-animated-toggles`): the tree's row build marks the children
/// of each `grow` key `Enter` and the children of each `shrink` key `Leave`, and
/// the tree's own hook arms `timer` when those rows first paint, so a child load
/// that lands late still animates for its full span. On the timer's fire the
/// record clears and the tree rebuilds without marks.
///
/// A new write replaces the record, so a running animation stops at once: the
/// rows it shrank are no longer painted, and the new record's rows start.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TreeMotion {
    /// The keys whose children the write revealed: they grow from no height.
    pub grow: Vec<GuiRowKey>,
    /// The keys the write closed: their children shrink to no height. An open
    /// names the open siblings of the row it opened.
    pub shrink: Vec<GuiRowKey>,
    /// The opened row's offset in view at the write: the most of a closing
    /// sibling above it that the user can see, so only that much of it animates.
    pub anchor: Option<f32>,
    /// The height the list's content moves up by and slides back from while the
    /// rows above the opened row shrink, so the content above them moves and the
    /// opened row does not.
    pub shift: f32,
    /// Which of the two identical collapse animations this record runs: it flips
    /// when a write replaces a running record, because an animation restarts
    /// only under a new name.
    pub alternate: bool,
    /// The one-shot timer that retires the record, `None` until the moving rows
    /// first paint.
    pub timer: Option<TimerId>,
}

/// One list instance's interaction state (design D11), the scroll position
/// aside: the facts the window owns for one [`GuiListId`].
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ListState {
    /// The row under the pointer, `None` while it is over no row.
    pub hover: Option<GuiRowKey>,
    /// The row the window picked, `None` while it picked none. It paints the
    /// fill of the lists whose pick the core does not own, and it scrolls a
    /// pressed row into view; a list whose frame carries the core's pick fills
    /// that row instead (design D6, D11).
    pub selected: Option<GuiRowKey>,
    /// The tree nodes the user opened, in the order they opened.
    pub open: Vec<GuiRowKey>,
    /// The tree nodes the user closed while the `/` filter narrowed the rows:
    /// they override the filter's auto-open, so a press still closes a node
    /// under a filter. The TREE level owns the rule (design D11); this is the
    /// value.
    pub filter_closed: Vec<GuiRowKey>,
    /// The `/` filter's text: the list paints the rows whose title contains
    /// it, without case.
    pub filter: String,
    /// Whether the filter field holds the keyboard and paints.
    pub filter_open: bool,
    /// The header dropdown whose popover paints, `None` while none does.
    pub choice: Option<GuiChoiceId>,
    /// The open header dropdown's filter text: the collection selector narrows
    /// its entries by it, and a close clears it by construction.
    pub choice_filter: String,
    /// The rename draft, `None` while no row is being renamed.
    pub rename: Option<RenameDraft>,
    /// The row whose offset in the view the next render restores, and that
    /// offset (design D2 of `tree-accordion-library-roots`): an open that closes
    /// a sibling above the row moves it up the painted rows, so the tree reads
    /// its offset in view before the write and the render scrolls it back. The
    /// render clears it, so one write scrolls once.
    pub pending_anchor: Option<(GuiRowKey, f32)>,
    /// The rows the last open or close moves, and the timer that retires them
    /// (change `tree-accordion-animated-toggles`), `None` while no animation
    /// runs. The tree's writes set it, its row build marks the rows, and its
    /// hook clears it when the timer fires.
    pub motion: Option<TreeMotion>,
    /// Whether the list's Hero's More-actions menu paints (design D11): the
    /// open fact is the window's, keyed by the list the Hero paints for, as
    /// the old Library store keyed the item menu.
    pub hero_menu: bool,
    /// Whether the list's open seed is spent (change
    /// `tree-accordion-library-roots` design D10): the frame's seed opens the
    /// core's saved collection one time, and an open or close of the user's own
    /// spends it first, so an older frame cannot reopen a collection the user
    /// closed.
    pub seed_spent: bool,
    /// Lifecycle of the initial restored selection's ancestor expansion and
    /// one-shot scroll reveal.
    pub selection_seed: SelectionSeed,
    /// Last core-driven [`GuiListReveal`](crate::bridge::frame::list::GuiListReveal)
    /// id applied to this list, so each Find in Library reveal runs once
    /// without overriding the user's later collapses or scrolls.
    pub last_reveal_id: Option<u64>,
    /// The album section a Tracklist body paints open (change
    /// `artist-page-album-sections` design D4): `None` while no frame has
    /// seeded the state, `Some(None)` once the seed is spent with every section
    /// closed, and `Some(Some(key))` while `key`'s section is open. The
    /// accordion holds at most one section open, so the view folds the rows
    /// this value names.
    pub sections: Option<Option<GuiRowKey>>,
    /// The press number of the section seed this list last applied (change
    /// `shows-hero-season-sections` design D9): a seed whose number differs
    /// from this one opens its section, and the number it recorded keeps a
    /// later frame of the same press from reopening a section the user closed.
    pub section_seed_seen: Option<u64>,
}

/// One list's painted facts (design D3): the layout the view built for the rows
/// it paints, a tree's painted row keys, a tree's painted open facts, and a
/// tree's parent index. The key
/// router measures against these without building a row, so a movement key costs
/// one store read and O(log n) geometry, and a toggle reads the index the tree
/// last built rather than walking the frame.
#[derive(Debug, Clone)]
pub struct PaintedLayout {
    /// The painted rows' layout, as the view built it.
    pub layout: RowLayout,
    /// The tree's painted row keys, in paint order, `None` on a flat list: the
    /// keys name the layout's spans, so a row's painted top is one span read
    /// and the accordion's anchor measures the opened row without a walk
    /// (design D2 of `tree-accordion-library-roots`).
    pub keys: Option<Arc<[GuiRowKey]>>,
    /// The tree's painted open facts, `None` on a flat list.
    pub open: Option<Arc<HashMap<GuiRowKey, bool>>>,
    /// The tree's parent index (design D1): each expandable row key and its
    /// parent key, `None` on a flat list.
    pub parents: Option<Arc<HashMap<GuiRowKey, Option<GuiRowKey>>>>,
}

/// One list's entry in the map: its live scroll store, its painted facts, and
/// its other facts.
#[derive(Clone)]
struct ListSlot {
    /// The list's native scroll offset and the measured viewport, in a signal
    /// of its own so a drag reads it live.
    scroll: Signal<ListScroll>,
    /// The layout and open facts the view last published, `None` until the
    /// list paints.
    painted: Signal<Option<PaintedLayout>>,
    /// The list's other facts.
    facts: ListState,
}

/// The window's list state store (design D11): every list instance's
/// interaction state, keyed by its [`GuiListId`]. The root creates it once and
/// provides it as context; a list level reads its own entry and writes it
/// through these methods.
#[derive(Clone)]
pub struct ListStates {
    /// The per-list entries.
    lists: Signal<HashMap<GuiListId, ListSlot>>,
}

impl std::fmt::Debug for ListStates {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ListStates")
            .field("lists", &self.lists.read().len())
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
    /// entry starts empty.
    #[must_use]
    pub fn new() -> Self {
        Self {
            lists: Signal::new(HashMap::new()),
        }
    }

    /// Drop every list's entry: the Reset UI State's write, so every list
    /// starts unscrolled, unfiltered, with no pick, no open node, and no open
    /// dropdown — the value a freshly mounted window holds.
    pub fn reset(&self) {
        let mut lists = self.lists;
        lists.with_mut(HashMap::clear);
    }

    /// Whether one of `painted`'s lists holds an open `/` field, or a rename
    /// draft (design D11): a field a level paints opens on its own fact, and it
    /// types wherever the pointer is, so the router asks the map rather than
    /// one list. Only the lists the carried frames paint count, so an entry a
    /// list that left the screen held can never take the keys. One field is
    /// open at a time, because a focus move closes the one it left.
    #[must_use]
    pub fn any_filter_open(&self, painted: &[GuiListId]) -> bool {
        let lists = self.lists.peek();
        painted.iter().any(|id| {
            lists
                .get(id)
                .is_some_and(|slot| slot.facts.filter_open || slot.facts.rename.is_some())
        })
    }

    /// Whether the list's Hero's More-actions menu paints (design D11).
    #[must_use]
    pub fn hero_menu_open(&self, id: &GuiListId) -> bool {
        self.state(id).hero_menu
    }

    /// Open or close the list's Hero's More-actions menu (design D11).
    pub fn set_hero_menu(&self, id: &GuiListId, open: bool) {
        self.write(id, |state| state.hero_menu = open);
    }

    /// Close every list's Hero's More-actions menu, and whether one painted
    /// (design D11): only one Hero paints at a time, so the Esc close asks the
    /// map and closes what it held.
    #[must_use]
    pub fn close_hero_menus(&self) -> bool {
        let open = self.any_hero_menu_open();
        let ids: Vec<GuiListId> = self.lists.peek().keys().cloned().collect();
        for id in ids {
            self.set_hero_menu(&id, false);
        }
        open
    }

    /// Whether any list's Hero's More-actions menu paints (design D11).
    #[must_use]
    pub fn any_hero_menu_open(&self) -> bool {
        self.lists.peek().values().any(|slot| slot.facts.hero_menu)
    }

    /// One list's facts: its entry, or the empty state while the list has not
    /// painted.
    #[must_use]
    pub fn state(&self, id: &GuiListId) -> ListState {
        self.lists
            .read()
            .get(id)
            .map(|slot| slot.facts.clone())
            .unwrap_or_default()
    }

    /// One list's live scroll store: the entry's own signal, created on the
    /// first read so the drag, the keys, and the measurement share one value.
    /// The signal belongs to the app's root scope, so it outlives this paint.
    #[must_use]
    pub fn store(&self, id: &GuiListId) -> Signal<ListScroll> {
        self.signals(id).0
    }

    /// One list's two live signals, created on the first read so every reader
    /// shares one value: the scroll store and the painted-facts store. Both
    /// belong to the app's root scope, so they outlive this paint. The facts are
    /// not copied here: a scroll read runs on every tick, so it must not clone
    /// the open set beside it.
    fn signals(&self, id: &GuiListId) -> (Signal<ListScroll>, Signal<Option<PaintedLayout>>) {
        if let Some(slot) = self.lists.peek().get(id) {
            return (slot.scroll, slot.painted);
        }
        let created = (
            Signal::new_in_scope(initial_list_scroll(), ScopeId::APP),
            Signal::new_in_scope(None, ScopeId::APP),
        );
        let mut lists = self.lists;
        lists.with_mut(|lists| {
            lists.entry(id.clone()).or_insert_with(|| ListSlot {
                scroll: created.0,
                painted: created.1,
                facts: ListState::default(),
            });
        });
        // A slot another paint created first owns its own signals.
        self.lists
            .peek()
            .get(id)
            .map_or(created, |slot| (slot.scroll, slot.painted))
    }

    /// One list's current scroll position and measured viewport.
    #[must_use]
    pub fn scroll(&self, id: &GuiListId) -> ListScroll {
        *self.store(id).read()
    }

    /// Change one list's facts, marking its readers only when a value changed.
    fn write(&self, id: &GuiListId, change: impl FnOnce(&mut ListState)) {
        self.update(id, change);
    }

    /// Change one list's facts through the level that owns them (design D11):
    /// the expansion machine's and the rename draft's rules are the TREE
    /// level's; the map holds the values. The write marks its readers only
    /// when a value changed.
    pub fn update(&self, id: &GuiListId, change: impl FnOnce(&mut ListState)) {
        let held = self.state(id);
        let mut next = held.clone();
        change(&mut next);
        if next == held {
            return;
        }
        let _ = self.signals(id);
        let mut lists = self.lists;
        lists.with_mut(|lists| {
            if let Some(slot) = lists.get_mut(id) {
                slot.facts = next;
            }
        });
    }

    /// One list's facts without following the store: the read a frame mirror
    /// makes, so an effect that mirrors a frame into the store follows the
    /// frame it reads, not the store it writes.
    #[must_use]
    pub fn peek_state(&self, id: &GuiListId) -> ListState {
        self.lists
            .peek()
            .get(id)
            .map(|slot| slot.facts.clone())
            .unwrap_or_default()
    }

    /// Change one list's facts the way [`ListStates::update`] does, without
    /// following the store's readers (design D11): a frame mirror's write —
    /// the Playlists screen's pick repair, whose pick falls back to the first
    /// playlist while it names no row the frame carries — must not subscribe
    /// its effect to the store, or a store write the frame has not answered
    /// yet re-runs the mirror and reads the stale frame back over it. The
    /// screen's close clear writes through the same unfollowed path.
    pub fn mirror(&self, id: &GuiListId, change: impl FnOnce(&mut ListState)) {
        let held = self.peek_state(id);
        let mut next = held.clone();
        change(&mut next);
        if next == held {
            return;
        }
        let _ = self.signals(id);
        let mut lists = self.lists;
        lists.with_mut(|lists| {
            if let Some(slot) = lists.get_mut(id) {
                slot.facts = next;
            }
        });
    }

    /// Write a scroll position into a list's store, marking its readers only
    /// when a value changed.
    fn write_scroll(&self, id: &GuiListId, next: ListScroll) {
        let mut store = self.store(id);
        if *store.peek() != next {
            store.set(next);
        }
    }

    /// Write a scroll offset into a list's store, held inside the list's range:
    /// the settle a native scroll report shares, so the store never holds an
    /// offset its rows cannot paint. `total` is the list's painted height, which
    /// the caller reads from the layout it already holds, so a scroll report
    /// walks no row.
    pub fn set_scroll(&self, id: &GuiListId, total: f32, scroll_top: f32) {
        let held = self.scroll(id);
        let settled = ListScroll {
            scroll_top: clamp_scroll_top_to(total, scroll_top, held.viewport_height),
            viewport_height: held.viewport_height,
            viewport_width: held.viewport_width,
        };
        self.write_scroll(id, settled);
    }

    /// Publish one list's painted facts for this render (design D3): the layout
    /// the view built, and a tree's painted open facts. The write is
    /// unconditional: nothing subscribes to it (its readers `peek`), so a
    /// compare-and-write guard would walk the layout's whole edge vector for no
    /// reader. The slot holds the latest publish only.
    pub fn publish_painted(&self, id: &GuiListId, painted: PaintedLayout) {
        let mut store = self.signals(id).1;
        store.set(Some(painted));
    }

    /// The painted open fact of one row (design D3), `None` while the list
    /// published no painted facts or its row opens nothing.
    #[must_use]
    pub fn painted_open(&self, id: &GuiListId, key: &GuiRowKey) -> Option<bool> {
        let painted = self.signals(id).1;
        let held = painted.peek();
        held.as_ref()?.open.as_ref()?.get(key).copied()
    }

    /// The parent index the tree last published (design D1), `None` while the
    /// list published none: the expandable rows a toggle may write, and each
    /// one's parent.
    #[must_use]
    pub fn painted_parents(
        &self,
        id: &GuiListId,
    ) -> Option<Arc<HashMap<GuiRowKey, Option<GuiRowKey>>>> {
        let painted = self.signals(id).1;
        let held = painted.peek();
        held.as_ref()?.parents.clone()
    }

    /// The offset in the list's view of the row `key` last painted at (design
    /// D2 of `tree-accordion-library-roots`): the row's top less the scroll
    /// offset the store holds now. `None` while the list published no rows, or
    /// while its painted rows hold no such key.
    #[must_use]
    pub fn anchor_offset_in_view(&self, id: &GuiListId, key: &GuiRowKey) -> Option<f32> {
        Some(self.painted_top(id, key)? - self.scroll(id).scroll_top)
    }

    /// The top edge of the row `key` last painted at, from the list's first row
    /// (design D3): the row's span in the layout the view published, which names
    /// the rows a key can reach. `None` while the list published no such key —
    /// a row a filter hides, a row a tree is shrinking out, or a list that has
    /// published nothing yet.
    #[must_use]
    pub fn painted_top(&self, id: &GuiListId, key: &GuiRowKey) -> Option<f32> {
        let painted = self.signals(id).1;
        let held = painted.peek();
        held.as_ref().and_then(|painted| {
            let keys = painted.keys.as_ref()?;
            keys.iter()
                .position(|candidate| candidate == key)
                .and_then(|index| painted.layout.span(index))
                .map(|(top, _)| top)
        })
    }

    /// Record the row whose offset in the view the next render restores, and
    /// that offset, or clear it with `None` (design D2 of
    /// `tree-accordion-library-roots`). The tree's render clears the anchor it
    /// settles, so one open scrolls once.
    pub fn set_pending_anchor(&self, id: &GuiListId, anchor: Option<(GuiRowKey, f32)>) {
        self.write(id, |state| state.pending_anchor = anchor);
    }

    /// Record the rows the last open or close moves, or clear the record with
    /// `None` (change `tree-accordion-animated-toggles`). The tree's writes set
    /// it, its row build marks the rows from it, its hook arms the timer the
    /// record carries, and its hook and its rail jump clear it.
    pub fn set_motion(&self, id: &GuiListId, motion: Option<TreeMotion>) {
        self.write(id, |state| state.motion = motion);
    }

    /// Scroll a list by one movement key against the rows it last painted
    /// (design D3): a no-op while none is published, because nothing is visible
    /// to scroll, else one [`scroll_step`] over the published layout, written
    /// into the list's scroll store.
    pub fn step_painted(&self, id: &GuiListId, mv: ListMove) {
        let painted = self.signals(id).1;
        let held = painted.peek();
        let Some(painted) = held.as_ref() else {
            return;
        };
        let scroll = self.scroll(id);
        let settled = ListScroll {
            scroll_top: scroll_step(&painted.layout, scroll, mv),
            viewport_height: scroll.viewport_height,
            viewport_width: scroll.viewport_width,
        };
        drop(held);
        self.write_scroll(id, settled);
    }

    /// Report a list's measured viewport: the rows in view follow the height,
    /// the offset stays inside the narrower range, and `selected` scrolls back
    /// into view when the measurement moved it. The width is the scroller's
    /// border box (gui-library-first-layout design D8), which a flat list fits
    /// its row and its Fact columns to; the offset rules read the height alone.
    pub fn measure<Key: PartialEq, Extra>(
        &self,
        id: &GuiListId,
        rows: &[ListRow<Key, Extra>],
        layout: &RowLayout,
        selected: Option<&Key>,
        viewport_width: f32,
        viewport_height: f32,
    ) {
        let held = self.scroll(id);
        let settled = ListScroll {
            scroll_top: measure_scroll_top(rows, layout, selected, held, viewport_height),
            viewport_height,
            viewport_width,
        };
        self.write_scroll(id, settled);
    }

    /// Scroll a list so `key` sits at the top of the viewport: the offset a
    /// rail press leaves, clamped inside the list's range, so a letter near the
    /// end of the list rests as high as the range allows. A key no row carries
    /// leaves the offset as it is.
    ///
    /// `band` is the height a tree pins at the viewport's top (design D3 of
    /// `tree-accordion-library-roots`): the offset rises by it, so the target
    /// lands below the band rather than under it. A flat list pins nothing and
    /// passes zero.
    pub fn reveal<Key: PartialEq, Extra>(
        &self,
        id: &GuiListId,
        rows: &[ListRow<Key, Extra>],
        layout: &RowLayout,
        key: &Key,
        band: f32,
    ) {
        let held = self.scroll(id);
        let top = rows
            .iter()
            .position(|row| &row.key == key)
            .and_then(|index| layout.span(index))
            .map_or(held.scroll_top, |(top, _)| top - band);
        let settled = ListScroll {
            scroll_top: clamp_scroll_top_to(layout.total(), top, held.viewport_height),
            viewport_height: held.viewport_height,
            viewport_width: held.viewport_width,
        };
        self.write_scroll(id, settled);
    }

    /// Pick one row, or clear the pick with `None`.
    pub fn select(&self, id: &GuiListId, key: Option<GuiRowKey>) {
        self.write(id, |state| {
            state.selected = key;
            state.selection_seed = SelectionSeed::Spent;
        });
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

    /// Open the node the frame seeds, one time (change
    /// `tree-accordion-library-roots` design D10): the core's saved collection
    /// opens in the list the first frame that carries it paints, and no frame
    /// after that one does — an older frame, and a second destination visit,
    /// cannot reopen a collection the user closed. A seed that names a row not
    /// yet in `parents` (for example, a saved Shows group while series are still
    /// loading) stays unspent until that row lands or the user toggles a node.
    ///
    /// The seed opens the row it names and every expandable ancestor above it
    /// (change `add-opds-ebook-reader`, design D4), so a tree whose saved row is
    /// nested — the Books tree's author row under its band — reopens the path
    /// the user left open, with the accordion holding at every depth.
    pub fn apply_open_seed(
        &self,
        id: &GuiListId,
        seed: Option<&GuiRowKey>,
        parents: Option<&HashMap<GuiRowKey, Option<GuiRowKey>>>,
    ) {
        let Some(seed) = seed else {
            return;
        };
        self.write(id, |state| {
            if state.seed_spent || parents.is_some_and(|parents| !parents.contains_key(seed)) {
                return;
            }
            state.seed_spent = true;
            open_ancestor(&mut state.open, seed, parents);
        });
    }

    /// Open one album section, or close every section with `None` (change
    /// `artist-page-album-sections` design D4): the accordion keeps at most one
    /// section open. A close stores `Some(None)`, which a seed never reopens.
    pub fn set_section(&self, id: &GuiListId, open: Option<GuiRowKey>) {
        self.write(id, |state| state.sections = Some(open));
    }

    /// Seed the album section a Tracklist body opens (change
    /// `artist-page-album-sections` design D4): the first frame's default opens
    /// once, and a state that already holds a section fact keeps it, so a later
    /// frame's default cannot reopen a section the user closed.
    ///
    /// The seed is a frame mirror's write (the Hero's effect hands the frame's
    /// default over), so it goes through [`ListStates::mirror`]: an effect that
    /// followed the store would re-run on every other list write — a hover, a
    /// scroll — and read the store back over the frame it seeded from.
    pub fn seed_sections(&self, id: &GuiListId, default: Option<GuiRowKey>) {
        self.mirror(id, |state| {
            if state.sections.is_none() {
                state.sections = Some(default);
            }
        });
    }

    /// Open the section a Hero body's frame seeds (change
    /// `shows-hero-season-sections` design D9): a tree season press stores the
    /// press's season as the body's seed, and the window applies one seed once.
    ///
    /// A seed whose press number this list already applied is a later frame of
    /// the same press, so it writes nothing: a section the user closed after
    /// that press stays closed, and a second press raises the number and opens
    /// the section again. The seed arrives with its own number, so it needs no
    /// landed rows and stands ahead of the body's default.
    ///
    /// The seed is a frame mirror's write, like [`ListStates::seed_sections`],
    /// so it goes through [`ListStates::mirror`].
    pub fn apply_section_seed(&self, id: &GuiListId, seed: Option<GuiSectionSeed>) {
        let Some(seed) = seed else {
            return;
        };
        self.mirror(id, |state| {
            if state.section_seed_seen == Some(seed.press) {
                return;
            }
            state.sections = Some(Some(seed.key));
            state.section_seed_seen = Some(seed.press);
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
    /// Opening or closing drops the filter text, so a popover always opens
    /// empty and a close leaves nothing behind.
    pub fn set_choice(&self, id: &GuiListId, choice: Option<GuiChoiceId>) {
        self.write(id, |state| {
            if state.choice != choice {
                state.choice_filter.clear();
            }
            state.choice = choice;
        });
    }

    /// Open `choice`'s popover when it is closed, and close it when it is the
    /// open one.
    pub fn toggle_choice(&self, id: &GuiListId, choice: &GuiChoiceId) {
        self.write(id, |state| {
            let opening = state.choice.as_ref() != Some(choice);
            state.choice_filter.clear();
            state.choice = opening.then(|| choice.clone());
        });
    }

    /// Replace the open dropdown's filter text: the popover paints the entries
    /// the text keeps.
    pub fn set_choice_filter(&self, id: &GuiListId, text: String) {
        self.write(id, |state| state.choice_filter = text);
    }

    /// Close every list's open header dropdown, and its filter text with it
    /// (design D6): the window's every-press close, so a press outside the
    /// dropdown leaves no popover open. The dropdown's own surface stops the
    /// root press, so a press on its trigger or inside its popover keeps it
    /// open, as the legacy dropdowns' close does. A list with no open dropdown
    /// writes nothing.
    pub fn close_choices(&self) {
        let ids: Vec<GuiListId> = self.lists.peek().keys().cloned().collect();
        for id in ids {
            self.set_choice(&id, None);
        }
    }

    /// Open or clear the rename draft.
    pub fn set_rename(&self, id: &GuiListId, draft: Option<RenameDraft>) {
        self.write(id, |state| state.rename = draft);
    }
}

/// The album section a Tracklist body opens first (change
/// `artist-page-album-sections` design D4): the heading of the album the
/// playing row belongs to, else the body's only album heading, else `None`.
/// A body with no expandable heading — the album page's own tracklist — opens
/// no section, so every one of its tracks paints.
#[must_use]
pub fn default_section(rows: &[GuiListRowFrame]) -> Option<GuiRowKey> {
    if let Some(index) = rows.iter().position(|row| row.playing)
        && let Some(album) = rows[..index].iter().rev().find(|row| row.heads_section())
    {
        return Some(album.key.clone());
    }
    let mut albums = rows.iter().filter(|row| row.heads_section());
    let only = albums.next();
    if albums.next().is_some() {
        return None;
    }
    only.map(|row| row.key.clone())
}

/// Whether a Tracklist body's first album section is decidable yet (change
/// `artist-page-album-sections` design D4): the default is the playing track's
/// album, or the body's only album.
///
/// A body's rows arrive after its headings, so a first paint can carry every
/// heading with no row under it — and then [`default_section`] would
/// open the wrong section, or none. The core says whether every section's rows
/// have landed (`sections_landed`), so the window does not infer it from the
/// rows: a section that landed with no row counts as arrived. The default is
/// decidable while a row is playing, while the body carries one section heading
/// or none (the album page's own tracklist opens none), and once
/// `sections_landed` holds.
#[must_use]
pub fn sections_decidable(rows: &[GuiListRowFrame], sections_landed: bool) -> bool {
    if rows.iter().any(|row| row.playing) {
        return true;
    }
    let headers = rows.iter().filter(|row| row.heads_section()).count();
    headers < 2 || sections_landed
}
