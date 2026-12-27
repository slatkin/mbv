//! One-shot restored-selection expansion and scroll reveal for [`ListStates`].

use std::collections::HashMap;

use crate::bridge::frame::list::{GuiListId, GuiListReveal, GuiRowKey};
use crate::window::components::list::ListRow;
use crate::window::components::list::viewport::{ListScroll, RowLayout, clamp_scroll_top_to};

use super::ListStates;

/// Lifecycle of a list's initial restored selection: waiting for the restored
/// row to land (`Pending`), waiting for the viewport to measure and scroll it
/// into view (`Reveal`), or done (`Spent`, including after any user click or
/// toggle).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum SelectionSeed {
    #[default]
    Pending,
    Reveal(GuiRowKey),
    Spent,
}

impl ListStates {
    /// Open every expandable ancestor of the initial restored `selected` row
    /// (preserving the accordion invariant at each depth) and arm a one-shot
    /// scroll reveal for `selected`. Runs at most once per list, once the
    /// selected row has landed in the frame; any prior user press or toggle
    /// spends it so it never overrides user navigation.
    pub fn apply_selection_seed(
        &self,
        id: &GuiListId,
        selected: &GuiRowKey,
        ancestors: &[GuiRowKey],
        parents: Option<&HashMap<GuiRowKey, Option<GuiRowKey>>>,
    ) {
        self.write(id, |state| {
            if state.selection_seed != SelectionSeed::Pending {
                return;
            }
            if !ancestors.is_empty() {
                state.seed_spent = true;
                for ancestor in ancestors {
                    open_ancestor(&mut state.open, ancestor, parents);
                }
            }
            state.selection_seed = SelectionSeed::Reveal(selected.clone());
        });
    }

    /// Apply a core-driven row reveal request ([`GuiListReveal`]) once per
    /// monotonic `reveal.id`, once `reveal.key` has landed in the frame.
    ///
    /// Clears any active `/` filter so the target cannot stay hidden, cancels
    /// any in-progress collapse motion, opens every expandable ancestor
    /// respecting the accordion invariant (plus `reveal.key` itself when
    /// `reveal.expand && target_expandable`), and arms a one-shot scroll
    /// reveal for `reveal.key`.
    pub fn apply_list_reveal(
        &self,
        id: &GuiListId,
        reveal: &GuiListReveal,
        ancestors: &[GuiRowKey],
        target_expandable: bool,
        parents: Option<&HashMap<GuiRowKey, Option<GuiRowKey>>>,
    ) {
        self.write(id, |state| {
            if state.last_reveal_id == Some(reveal.id) {
                return;
            }
            state.last_reveal_id = Some(reveal.id);
            state.seed_spent = true;
            state.motion = None;
            if !state.filter.is_empty() {
                state.filter.clear();
                state.filter_open = false;
                state.filter_closed.clear();
            }
            for ancestor in ancestors {
                open_ancestor(&mut state.open, ancestor, parents);
            }
            if reveal.expand && target_expandable {
                open_ancestor(&mut state.open, &reveal.key, parents);
            }
            state.selection_seed = SelectionSeed::Reveal(reveal.key.clone());
        });
    }

    /// The pending restored-selection scroll target, if any.
    #[must_use]
    pub fn pending_reveal(&self, id: &GuiListId) -> Option<GuiRowKey> {
        match self.peek_state(id).selection_seed {
            SelectionSeed::Reveal(key) => Some(key),
            SelectionSeed::Pending | SelectionSeed::Spent => None,
        }
    }

    /// Settle a pending restored-selection reveal once the viewport has been
    /// measured, scrolling the target below `band` if it is not already in
    /// view and marking the seed spent.
    pub fn settle_reveal<Extra>(
        &self,
        id: &GuiListId,
        rows: &[ListRow<GuiRowKey, Extra>],
        layout: &RowLayout,
        band: f32,
    ) {
        let Some(target) = self.pending_reveal(id) else {
            return;
        };
        let held = self.scroll(id);
        if held.viewport_height <= 0.0 {
            return;
        }
        if let Some((top, height)) = rows
            .iter()
            .position(|row| row.key == target)
            .and_then(|index| layout.span(index))
        {
            let visible_top = held.scroll_top + band;
            let visible_bottom = held.scroll_top + held.viewport_height;
            if top < visible_top || top + height > visible_bottom {
                let settled = ListScroll {
                    scroll_top: clamp_scroll_top_to(
                        layout.total(),
                        top - band,
                        held.viewport_height,
                    ),
                    viewport_height: held.viewport_height,
                    viewport_width: held.viewport_width,
                };
                self.write_scroll(id, settled);
            }
        }
        self.mirror(id, |state| state.selection_seed = SelectionSeed::Spent);
    }
}

/// Open `ancestor` in `open`, closing any siblings that share its parent in
/// `parents` so the accordion invariant holds at every depth.
pub(super) fn open_ancestor(
    open: &mut Vec<GuiRowKey>,
    ancestor: &GuiRowKey,
    parents: Option<&HashMap<GuiRowKey, Option<GuiRowKey>>>,
) {
    if let Some(parents) = parents {
        let parent = parents.get(ancestor).and_then(Option::as_ref);
        open.retain(|held| {
            held == ancestor || parents.get(held).and_then(Option::as_ref) != parent
        });
    }
    if !open.contains(ancestor) {
        open.push(ancestor.clone());
    }
}
