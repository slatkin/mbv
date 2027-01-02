//! The multi-selection of every GUI list but the Queue.
//!
//! A list's marks are the rows the user picked with a Ctrl press, a Shift
//! press, or a drag box, and the rows a bulk act then works on. The Queue keeps
//! its own marks in its Surface state ([`QueueSurface`]), because its bulk acts,
//! its drag, and its footer read them there; every other list's marks live in
//! this store, keyed by the list instance the core minted.
//!
//! One owner sets the rules: a toggle flips one row's mark, a range unions the
//! anchored span with the set a plain press, a toggle, or a box left, and a box
//! replaces the set with the rows it covered
//! ([`MarkRange`](mbv_surfaces::list::MarkRange)). This store holds one range
//! per list and decides which lists it keeps: a list whose range holds no mark
//! and no anchor has nothing left to remember, and a list the window no longer
//! paints is gone.
//!
//! A mark is membership of a stable target in a multi-selection (`CONTEXT.md`:
//! *Mark*), never a cursor. The cursor, the pick, and the row the Hero shows
//! stay the lists' own facts; a marked row paints the marked fill and nothing
//! else moves.
//!
//! [`QueueSurface`]: mbv_surfaces::queue::QueueSurface

use std::collections::HashMap;

use mbv_surfaces::list::MarkRange;

use crate::bridge::frame::list::{GuiListId, GuiRowKey};

/// Every GUI list's marks but the Queue's, by the list instance they belong to.
#[derive(Clone, Debug, Default)]
pub(crate) struct ListMarks {
    lists: HashMap<GuiListId, MarkRange<GuiRowKey>>,
}

impl ListMarks {
    /// A store with no marks.
    #[must_use]
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// Every marked list and its marks, in the store's key order.
    pub(crate) fn lists(&self) -> impl Iterator<Item = (&GuiListId, &[GuiRowKey])> {
        self.lists
            .iter()
            .filter(|(_, range)| !range.is_empty())
            .map(|(list, range)| (list, range.marks()))
    }

    /// A plain press on one row: the set is empty and the row is the anchor a
    /// Shift press extends from, so a press that follows it selects the span two
    /// rows bound. The anchor outlives the empty set — it holds the row a range
    /// starts at, not a mark — and the next plain press replaces it.
    pub(crate) fn select(&mut self, list: &GuiListId, key: &GuiRowKey) {
        self.lists.entry(list.clone()).or_default().select(key);
    }

    /// A right press on one row: a mark set that holds the row keeps every
    /// mark, because the menu the press opens acts on all of it, and a row
    /// outside the set becomes the only selection (spec
    /// `media-list-multi-select`, "Context menu acts on the whole
    /// multi-selection").
    pub(crate) fn pick_for_context(&mut self, list: &GuiListId, key: &GuiRowKey) {
        if !self.holds(list, key) {
            self.select(list, key);
        }
    }

    /// The marked rows of `list` when its set holds `key` and more than that
    /// one row, in display order: the rows a context menu opened on `key`
    /// acts on. `None` while the set holds no such multi-selection, so the
    /// menu covers the pressed row alone.
    pub(crate) fn context_selection(
        &self,
        list: &GuiListId,
        key: &GuiRowKey,
    ) -> Option<Vec<GuiRowKey>> {
        let marks = self.lists.get(list)?.marks();
        (marks.len() > 1 && marks.contains(key)).then(|| marks.to_vec())
    }

    /// Whether `key` is one of `list`'s marks.
    pub(crate) fn holds(&self, list: &GuiListId, key: &GuiRowKey) -> bool {
        self.lists
            .get(list)
            .is_some_and(|range| range.marks().contains(key))
    }

    /// Flip one row's mark, the Ctrl press: a marked row leaves the set, and an
    /// unmarked one joins it. The toggled row becomes the anchor, so the Shift
    /// press after it extends from the row the user just picked.
    pub(crate) fn toggle(&mut self, list: &GuiListId, key: &GuiRowKey, order: &[GuiRowKey]) {
        self.lists
            .entry(list.clone())
            .or_default()
            .toggle(key, order);
        self.prune(list);
    }

    /// Extend the anchored range to `key`, the Shift press: the rows from the
    /// anchor to `key` in `order`, unioned with the set the previous press left.
    /// A list with no anchor yet starts one at `key`, so the press marks the row
    /// it names. The GUI has no cursor row, so there is no fallback anchor.
    pub(crate) fn extend_to(&mut self, list: &GuiListId, key: &GuiRowKey, order: &[GuiRowKey]) {
        self.lists
            .entry(list.clone())
            .or_default()
            .extend_to(key, order, None);
        self.prune(list);
    }

    /// Replace one list's marks with `keys`, the rows a drag box covered: the
    /// box is the whole selection, so the set it replaces leaves no frozen row
    /// behind. The box's first row anchors the Shift press after it.
    pub(crate) fn set(&mut self, list: &GuiListId, keys: &[GuiRowKey], order: &[GuiRowKey]) {
        self.lists.entry(list.clone()).or_default().set(keys, order);
        self.prune(list);
    }

    /// Drop the marks of every list that no longer paints their row: a refresh,
    /// a destination change, or a closed subtree leaves a mark nothing can act
    /// on, and the window paints no row for it anyway. A list the window no
    /// longer paints loses its entry, anchor included.
    pub(crate) fn retain_painted(&mut self, painted: &[(GuiListId, Vec<GuiRowKey>)]) {
        self.lists.retain(|list, range| {
            let Some((_, order)) = painted.iter().find(|(painted, _)| painted == list) else {
                return false;
            };
            range.retain(order, None);
            !range.is_empty() || range.anchor().is_some()
        });
    }

    /// Drop every mark a row the mutation removed or moved left behind
    /// (change `filesystem-item-rename-delete`, task 4.4, design D6 step 2):
    /// `keep` answers whether a marked row key stays. A list whose marks all
    /// go loses its entry, anchor included. Answers whether any mark dropped.
    pub(crate) fn retain(&mut self, mut keep: impl FnMut(&GuiRowKey) -> bool) -> bool {
        use mbv_surfaces::list::MarkSelection;
        let mut changed = false;
        self.lists.retain(|_, range| {
            let before = range.marks().len();
            range.mark_selection_mut().retain(|key| keep(key));
            if range.marks().len() != before {
                changed = true;
                range.after_mark_mutation();
            }
            !range.is_empty() || range.anchor().is_some()
        });
        changed
    }

    /// Drop `list`'s entry when it holds no mark and no anchor, so a list whose
    /// marks an act emptied holds no memory of them. An anchor-only entry stays:
    /// it is the row the next Shift press extends from.
    fn prune(&mut self, list: &GuiListId) {
        if self
            .lists
            .get(list)
            .is_some_and(|range| range.is_empty() && range.anchor().is_none())
        {
            self.lists.remove(list);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ListMarks;
    use crate::bridge::frame::list::{GuiListId, GuiRowKey};

    /// The list every test marks rows of.
    fn list() -> GuiListId {
        GuiListId::new("library")
    }

    /// A second list, which the window no longer paints in the retention test.
    fn closed() -> GuiListId {
        GuiListId::new("closed")
    }

    /// The four rows the list paints, in paint order.
    fn order() -> Vec<GuiRowKey> {
        ["a", "b", "c", "d"].map(GuiRowKey::new).to_vec()
    }

    /// One row's key.
    fn key(name: &str) -> GuiRowKey {
        GuiRowKey::new(name)
    }

    /// One list's marks, in the order the store keeps them.
    fn held(store: &ListMarks, list: &GuiListId) -> Vec<GuiRowKey> {
        store
            .lists()
            .find(|(painted, _)| *painted == list)
            .map_or_else(Vec::new, |(_, marks)| marks.to_vec())
    }

    /// Contract (spec `media-list-multi-select`, "Context menu acts on the
    /// whole multi-selection"): a right press on a row the marks hold keeps
    /// them, so the menu covers the whole set, and a right press outside them
    /// leaves that row's own single-row menu.
    #[test]
    fn a_context_press_keeps_the_marks_that_hold_the_row() {
        let mut store = ListMarks::new();
        store.set(&list(), &[key("a"), key("c")], &order());

        store.pick_for_context(&list(), &key("c"));
        assert_eq!(
            store.context_selection(&list(), &key("c")),
            Some(vec![key("a"), key("c")])
        );

        store.pick_for_context(&list(), &key("d"));
        assert_eq!(store.context_selection(&list(), &key("d")), None);
    }

    /// Contract: the store keeps the state of exactly the lists the window
    /// paints — a list it no longer paints loses its marks and its anchor, and a
    /// painted list keeps the anchor-only entry a plain press left.
    #[test]
    fn retention_keeps_the_state_of_the_lists_the_window_paints() {
        let mut store = ListMarks::new();
        store.select(&list(), &key("b"));
        store.toggle(&closed(), &key("a"), &order());
        store.retain_painted(&[(list(), order())]);
        store.extend_to(&list(), &key("d"), &order());
        store.extend_to(&closed(), &key("d"), &order());
        assert_eq!(held(&store, &list()), vec![key("b"), key("c"), key("d")]);
        assert_eq!(held(&store, &closed()), vec![key("d")]);
    }
}
