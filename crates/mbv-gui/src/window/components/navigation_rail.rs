//! The miniview's navigation rail (`add-miniview-navigation-rail` design D3):
//! the one column of icon buttons at the left of the shown panel, under the
//! toolbar, that reaches every section and keeps the pinned ones in view.
//!
//! [`overflow`] holds the rail's arithmetic as pure functions over a height and
//! a section, slot and pin count, with no layout read. The buttons, their
//! presses and the rail's three mounts land with this change's row 4.3.

pub mod overflow;
