//! The Snapcast screen (`add-snapcast-service` design D8, task 7.5): the
//! Service's screen in the Library panel's slot, with the Queue to its right.
//! The screen reads its section from the core and hands the frame and the row
//! controls to SNAPCAST LIST, which paints the group rows and their Snapclient
//! rows on the window's LIST BASE. The window owns the pick (the level's list
//! state), the open stream pick, the row menus, the rename draft, and the
//! Offline section's open state (design D11 of the GUI client design); the core
//! owns the data and the marks.
//!
//! The screen paints the rows and their controls only: the streams part, the
//! Offline section, and the not-Ready states are task 7.6's, and the row menu,
//! the inline rename, the marks, and the drag are task 7.7's.

mod controls;
mod screen;
#[cfg(test)]
mod tests;

pub(crate) use controls::{
    SnapcastControls, SnapcastPress, SnapcastTarget, StreamPicker, press_snapcast_row,
    volume_pct_at,
};
pub use screen::SnapcastScreen;
