//! The multi-selection of every GUI list but the Queue.
//!
//! A list's marks are the rows the user picked with a Ctrl press, a Shift
//! press, or a drag box, and the rows a bulk act then works on. The Queue keeps
//! its own marks in its Surface state ([`QueueSurface`]), because its bulk acts,
//! its drag, and its footer read them there; every other list's marks live in
//! this store, keyed by the list instance the core minted. One store, one set of
//! rules: a toggle flips one row's mark, a range unions the anchored span with
//! the set a plain press, a toggle, or a box left, and a box replaces the set
//! with the rows it covered.
//!
//! A mark is membership of a stable target in a multi-selection (`CONTEXT.md`:
//! *Mark*), never a cursor. The cursor, the pick, and the row the Hero shows
//! stay the lists' own facts; a marked row paints the marked fill and nothing
//! else moves.
//!
//! [`QueueSurface`]: mbv_surfaces::queue::QueueSurface

use std::collections::HashMap;

use crate::bridge::frame::list::{GuiListId, GuiRowKey};

/// One list's mark set: the marks in the order they were added, the set a live
/// range unions with, and the row the range extends from.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct MarkSet {
    /// The marked rows, in addition order.
    marks: Vec<GuiRowKey>,
    /// The set a range keeps: the marks a plain press, a toggle, or a box left.
    frozen: Vec<GuiRowKey>,
    /// The row a Shift press extends from.
    anchor: Option<GuiRowKey>,
}

/// Every GUI list's marks but the Queue's, by the list instance they belong to.
#[derive(Clone, Debug, Default)]
pub(crate) struct ListMarks {
    lists: HashMap<GuiListId, MarkSet>,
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
            .filter(|(_, set)| !set.marks.is_empty())
            .map(|(list, set)| (list, set.marks.as_slice()))
    }

    /// A plain press on one row: the set is empty and the row is the anchor a
    /// Shift press extends from, so a press that follows it selects the span two
    /// rows bound. The anchor outlives the empty set — it holds the row a range
    /// starts at, not a mark — and the next plain press replaces it.
    pub(crate) fn select(&mut self, list: &GuiListId, key: &GuiRowKey) {
        self.lists.insert(
            list.clone(),
            MarkSet {
                marks: Vec::new(),
                frozen: Vec::new(),
                anchor: Some(key.clone()),
            },
        );
    }

    /// Flip one row's mark, the Ctrl press: a marked row leaves the set, and an
    /// unmarked one joins it. The toggled row becomes the anchor, so the Shift
    /// press after it extends from the row the user just picked.
    pub(crate) fn toggle(&mut self, list: &GuiListId, key: &GuiRowKey, order: &[GuiRowKey]) {
        if !order.contains(key) {
            return;
        }
        let set = self.lists.entry(list.clone()).or_default();
        if let Some(index) = set.marks.iter().position(|mark| mark == key) {
            set.marks.remove(index);
        } else {
            set.marks.push(key.clone());
        }
        set.anchor = Some(key.clone());
        set.frozen.clone_from(&set.marks);
        self.prune(list);
    }

    /// Extend the anchored range to `key`, the Shift press: the rows from the
    /// anchor to `key` in `order`, unioned with the set the previous press left.
    /// A list with no anchor yet starts one at `key`, so the press marks the row
    /// it names.
    pub(crate) fn extend_to(&mut self, list: &GuiListId, key: &GuiRowKey, order: &[GuiRowKey]) {
        let Some(end) = order.iter().position(|row| row == key) else {
            return;
        };
        let set = self.lists.entry(list.clone()).or_default();
        let anchor = set.anchor.clone().unwrap_or_else(|| key.clone());
        let Some(start) = order.iter().position(|row| *row == anchor) else {
            set.marks = vec![key.clone()];
            set.frozen.clone_from(&set.marks);
            set.anchor = Some(key.clone());
            return;
        };
        let (lo, hi) = if start <= end {
            (start, end)
        } else {
            (end, start)
        };
        // The set in display order, so a bulk act over it reads the rows in the
        // order the list paints them.
        let marks: Vec<GuiRowKey> = order
            .iter()
            .enumerate()
            .filter(|(index, row)| (lo..=hi).contains(index) || set.frozen.contains(row))
            .map(|(_, row)| row.clone())
            .collect();
        set.marks = marks;
        set.anchor = Some(anchor);
    }

    /// Replace one list's marks with `keys`, the rows a drag box covered: the
    /// box is the whole selection, so the set it replaces leaves no frozen row
    /// behind. The box's first row anchors the Shift press after it.
    pub(crate) fn set(&mut self, list: &GuiListId, keys: &[GuiRowKey], order: &[GuiRowKey]) {
        let keys: Vec<GuiRowKey> = order
            .iter()
            .filter(|row| keys.contains(row))
            .cloned()
            .collect();
        let anchor = keys.first().cloned();
        self.lists.insert(
            list.clone(),
            MarkSet {
                frozen: keys.clone(),
                marks: keys,
                anchor,
            },
        );
        self.prune(list);
    }

    /// Drop the marks of every list that no longer paints their row: a refresh,
    /// a destination change, or a closed subtree leaves a mark nothing can act
    /// on, and the window paints no row for it anyway. A list the window no
    /// longer paints loses its anchor too.
    pub(crate) fn retain_painted(&mut self, painted: &[(GuiListId, Vec<GuiRowKey>)]) {
        self.lists.retain(|list, set| {
            let Some((_, order)) = painted.iter().find(|(painted, _)| painted == list) else {
                return false;
            };
            set.marks.retain(|mark| order.contains(mark));
            set.frozen.retain(|mark| order.contains(mark));
            set.anchor = set.anchor.take().filter(|anchor| order.contains(anchor));
            !set.marks.is_empty() || set.anchor.is_some()
        });
    }

    /// Drop `list`'s entry when it holds no mark, so a cleared list holds no
    /// memory of its anchor or its frozen set.
    fn prune(&mut self, list: &GuiListId) {
        if self.lists.get(list).is_some_and(|set| set.marks.is_empty()) {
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

    /// The four rows the list paints, in paint order.
    fn order() -> Vec<GuiRowKey> {
        ["a", "b", "c", "d"].map(GuiRowKey::new).to_vec()
    }

    /// One row's key.
    fn key(name: &str) -> GuiRowKey {
        GuiRowKey::new(name)
    }

    /// One list's marks, in the order the store keeps them.
    fn held(store: &ListMarks) -> Vec<GuiRowKey> {
        store
            .lists()
            .find(|(painted, _)| *painted == &list())
            .map_or_else(Vec::new, |(_, marks)| marks.to_vec())
    }

    /// Contract: a plain press marks nothing and anchors the row it names, so
    /// the Shift press after it selects the span the two rows bound.
    #[test]
    fn a_shift_press_extends_from_the_row_a_plain_press_named() {
        let mut store = ListMarks::new();
        store.select(&list(), &key("b"));
        store.extend_to(&list(), &key("d"), &order());
        assert_eq!(held(&store), vec![key("b"), key("c"), key("d")]);
    }

    /// Contract: the Shift press keeps the rows the Ctrl presses left, so a row
    /// between the anchor and the press that no one picked stays unmarked.
    #[test]
    fn a_shift_press_keeps_the_rows_a_ctrl_press_marked() {
        let mut store = ListMarks::new();
        store.toggle(&list(), &key("a"), &order());
        store.toggle(&list(), &key("d"), &order());
        store.extend_to(&list(), &key("c"), &order());
        assert_eq!(held(&store), vec![key("a"), key("c"), key("d")]);
    }

    /// Contract: a drag box replaces the set with the rows it crossed, so a row
    /// the earlier presses marked and the box missed leaves the selection, and a
    /// key the list no longer paints is no mark.
    #[test]
    fn a_box_replaces_the_rows_the_marks_held() {
        let mut store = ListMarks::new();
        store.toggle(&list(), &key("a"), &order());
        store.set(&list(), &[key("c"), key("d"), key("gone")], &order());
        assert_eq!(held(&store), vec![key("c"), key("d")]);
    }
}
