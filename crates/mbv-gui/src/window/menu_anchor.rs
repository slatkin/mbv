//! The pointer point a right-press opened a menu at (`gui-component-architecture`
//! design D7, D8): the window's own fact, because the core never sees a
//! coordinate.
//!
//! A list row's context press sends the neutral `Menu` act, which the core
//! resolves to the row's menu entries; the position the popover paints at is
//! the pointer's, so the window keeps it here. One store serves the one open
//! pointer-anchored menu, and a press on the surface that opened it, or on one
//! of its entries, closes it.
//!
//! The store belongs to the app's root scope and outlives the list that wrote
//! it, so a repaint between the press and the core's frame still paints the
//! menu where the pointer was.

use dioxus_native::prelude::*;

/// The client coordinates a pointed menu paints at.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MenuPoint {
    /// The pointer's client x, in logical pixels.
    pub x: f32,
    /// The pointer's client y, in logical pixels.
    pub y: f32,
}

/// Where the last right-press opened a menu, `None` while no pointer-anchored
/// menu is open.
#[derive(Clone, Copy)]
pub struct MenuAnchor(Signal<Option<MenuPoint>>);

impl std::fmt::Debug for MenuAnchor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("MenuAnchor").field(&self.point()).finish()
    }
}

impl MenuAnchor {
    /// The store a window start builds: no menu is open.
    #[must_use]
    pub fn new() -> Self {
        Self(Signal::new(None))
    }

    /// Open the menu at the pointer's point, replacing any earlier one.
    pub fn open(&self, x: f32, y: f32) {
        let mut anchor = self.0;
        anchor.set(Some(MenuPoint { x, y }));
    }

    /// Close the menu: the point goes with it, so a later paint turns nothing
    /// up at a stale position.
    pub fn close(&self) {
        let mut anchor = self.0;
        anchor.set(None);
    }

    /// The point the menu paints at, `None` while it is closed.
    #[must_use]
    pub fn point(&self) -> Option<MenuPoint> {
        self.0.cloned()
    }
}

impl Default for MenuAnchor {
    fn default() -> Self {
        Self::new()
    }
}
