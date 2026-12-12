//! The one owner of the mark range rules: which rows a plain press, a toggle,
//! an extension, and a box leave marked, and the anchor the next extension
//! starts at.
//!
//! The range holds no rows. Every rule takes the display order as `&[T]`, so a
//! list shape keeps the rows and this type keeps the rules over them.

use std::collections::HashSet;
use std::hash::Hash;

use super::{MarkSelection, MarkSelectionState};

/// One list's mark range: the marks, the set an extension keeps, and the row
/// it extends from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MarkRange<T> {
    /// The marked rows, in the order they were added or last set.
    marks: MarkSelectionState<T>,
    /// The set an extension keeps: the marks a plain press, a toggle, or a box
    /// left.
    frozen: Vec<T>,
    /// The row a Shift press extends from.
    anchor: Option<T>,
}

impl<T> Default for MarkRange<T> {
    fn default() -> Self {
        Self {
            marks: MarkSelectionState::default(),
            frozen: Vec::new(),
            anchor: None,
        }
    }
}

impl<T> MarkRange<T> {
    /// A range with no marks.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The marked rows, in the order the range stores them.
    #[must_use]
    pub fn marks(&self) -> &[T] {
        self.marks.targets()
    }

    /// Whether no row is marked.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.marks.is_empty()
    }

    /// How many rows are marked.
    #[must_use]
    pub fn len(&self) -> usize {
        self.marks.len()
    }
}

impl<T: PartialEq> MarkRange<T> {
    /// Discard every mark, the frozen set, and the anchor.
    pub fn clear(&mut self) {
        self.marks.clear();
        self.frozen.clear();
        self.anchor = None;
    }
}

impl<T: Clone + Eq + Hash> MarkRange<T> {
    /// Whether `key` is marked.
    #[must_use]
    pub fn contains(&self, key: &T) -> bool {
        self.marks.contains(key)
    }

    /// The row the next extension starts at, marked or not.
    #[must_use]
    pub fn anchor(&self) -> Option<&T> {
        self.anchor.as_ref()
    }

    /// A plain press on one row: the set is empty and the row is the anchor an
    /// extension starts from. The anchor outlives the empty set, and the next
    /// plain press replaces it.
    pub fn select(&mut self, key: &T) {
        self.clear();
        self.anchor = Some(key.clone());
    }

    /// Begin an extension at `key`: a range with no marks holds `key` alone, a
    /// range that already holds marks keeps them frozen, and `key` anchors the
    /// next extension.
    pub fn begin_extension(&mut self, key: &T) {
        if self.marks.is_empty() {
            self.marks.set_targets([key.clone()]);
            self.frozen.clear();
        } else {
            self.frozen = self.marks.targets().to_vec();
        }
        self.anchor = Some(key.clone());
    }

    /// Flip one row's mark and freeze the resulting set. The toggled row
    /// becomes the anchor, and a row the list no longer paints is no mark.
    pub fn toggle(&mut self, key: &T, order: &[T]) {
        if !order.contains(key) {
            return;
        }
        if !self.marks.remove(key) {
            self.marks.add(key.clone());
        }
        self.anchor = Some(key.clone());
        self.frozen = self.marks.targets().to_vec();
        if self.marks.is_empty() {
            self.anchor = None;
        }
    }

    /// Extend the anchored range to `key`: the rows from the start to `key` in
    /// `order`, unioned with the frozen set, in display order. The start is the
    /// anchor, else `fallback`, else `key`; a start the list no longer paints
    /// restarts the range at `key`.
    pub fn extend_to(&mut self, key: &T, order: &[T], fallback: Option<&T>) {
        let Some(end) = order.iter().position(|row| row == key) else {
            return;
        };
        let start_key = self
            .anchor
            .clone()
            .or_else(|| fallback.cloned())
            .unwrap_or_else(|| key.clone());
        let Some(start) = order.iter().position(|row| row == &start_key) else {
            self.marks.set_targets([key.clone()]);
            self.frozen = self.marks.targets().to_vec();
            self.anchor = Some(key.clone());
            return;
        };
        let (lo, hi) = if start <= end {
            (start, end)
        } else {
            (end, start)
        };
        let frozen: HashSet<&T> = self.frozen.iter().collect();
        let marks: Vec<T> = order
            .iter()
            .enumerate()
            .filter(|(index, row)| (lo..=hi).contains(index) || frozen.contains(*row))
            .map(|(_, row)| row.clone())
            .collect();
        self.marks.set_targets(marks);
        self.anchor = Some(start_key);
    }

    /// Replace the marks with the rows of `order` that `keys` names, in display
    /// order. The box is the whole set, so no earlier mark survives it, and its
    /// first row anchors the next extension.
    pub fn set(&mut self, keys: &[T], order: &[T]) {
        let keys: HashSet<&T> = keys.iter().collect();
        let marks: Vec<T> = order
            .iter()
            .filter(|row| keys.contains(*row))
            .cloned()
            .collect();
        self.marks.set_targets(marks);
        self.frozen = self.marks.targets().to_vec();
        self.anchor = self.marks.targets().first().cloned();
    }

    /// Replace the marks with every row of `order`, in display order: the
    /// whole set is the frozen set, and `anchor` — the cursor row, untouched by
    /// the press — is the row the next extension starts from.
    pub fn set_all(&mut self, order: &[T], anchor: Option<&T>) {
        self.set(order, order);
        self.anchor = anchor.cloned();
    }

    /// Drop the marks and frozen rows the list no longer paints. An anchor the
    /// list no longer paints becomes `reanchor`, so a refresh keeps a row to
    /// extend from.
    pub fn retain(&mut self, order: &[T], reanchor: Option<&T>) {
        let painted: HashSet<&T> = order.iter().collect();
        self.marks.retain(|mark| painted.contains(mark));
        self.frozen.retain(|mark| painted.contains(mark));
        if self
            .anchor
            .as_ref()
            .is_some_and(|anchor| !painted.contains(anchor))
        {
            self.anchor = reanchor.cloned();
        }
    }
}

impl<Target: PartialEq> MarkSelection<Target> for MarkRange<Target> {
    fn mark_selection(&self) -> &MarkSelectionState<Target> {
        &self.marks
    }

    fn mark_selection_mut(&mut self) -> &mut MarkSelectionState<Target> {
        &mut self.marks
    }

    /// A raw mutation leaves the extent unknown, so no frozen set and no
    /// anchor survive it.
    fn after_mark_mutation(&mut self) {
        self.frozen.clear();
        self.anchor = None;
    }
}
