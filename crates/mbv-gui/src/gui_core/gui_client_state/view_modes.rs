//! The per-destination view-mode store (change
//! `share-tree-accordion-and-view-modes` design D5): each destination's chosen
//! view keyed by its stable identity, never a tab or a library position, in the
//! order the destinations were first set.
//!
//! A mode is the switch option's own key as text, so the store needs no change
//! when a destination gains a switch: the tree that owns the switch owns the
//! meaning of its keys. A saved key this build does not know reads as the
//! destination's default and stays in the store, so a later build that knows it
//! still finds it.

use mbv_config::TabIdentity;

/// The chosen view mode of each destination, keyed by the destination's stable
/// identity: a Movies library's `Grouped` or `Flat` today.
#[derive(Clone, Debug, Default)]
pub(crate) struct GuiViewModes {
    /// One entry per destination the session switched, in the order the
    /// destinations were first set.
    entries: Vec<(TabIdentity, String)>,
}

impl GuiViewModes {
    /// The view `destination` holds, `None` while the session switched none.
    #[must_use]
    pub(crate) fn get(&self, destination: &TabIdentity) -> Option<&str> {
        self.entries
            .iter()
            .find(|(stored, _)| stored == destination)
            .map(|(_, mode)| mode.as_str())
    }

    /// Set `destination`'s view: the entry is replaced in place, or pushed when
    /// the destination has none, so the store keeps its first-set order.
    pub(crate) fn set(&mut self, destination: TabIdentity, mode: &str) {
        match self
            .entries
            .iter_mut()
            .find(|(stored, _)| stored == &destination)
        {
            Some(entry) => mode.clone_into(&mut entry.1),
            None => self.entries.push((destination, mode.to_owned())),
        }
    }

    /// Install `destination`'s view unless the session already holds one: the
    /// launch restore, where the user's own choice wins.
    pub(crate) fn seed(&mut self, destination: TabIdentity, mode: &str) {
        if self.get(&destination).is_none() {
            self.set(destination, mode);
        }
    }

    /// Every entry, in first-set order.
    pub(crate) fn iter(&self) -> impl Iterator<Item = (&TabIdentity, &str)> {
        self.entries
            .iter()
            .map(|(destination, mode)| (destination, mode.as_str()))
    }

    /// Drop every destination's view.
    pub(crate) fn clear(&mut self) {
        self.entries.clear();
    }
}
