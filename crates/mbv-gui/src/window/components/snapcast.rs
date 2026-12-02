//! The Snapcast screen (`add-snapcast-service` design D8, tasks 7.5, 7.6): the
//! Service's screen in the Library panel's slot, with the Queue to its right.
//! The screen reads its section from the core and hands the frame and the row
//! controls to SNAPCAST LIST, which paints the group rows, their Snapclient
//! rows, the streams, and the Offline section on the window's LIST BASE. While
//! the Service is not Ready the screen paints the state in place of the rows,
//! and while this machine's Snapclient is not connected it paints that fact
//! above them. The window owns the pick (the level's list state), the open
//! stream pick, the Offline section's open state, the row menus, and the rename
//! draft (design D11 of the GUI client design); the core owns the data. The
//! window's marks are the Snapclients the user marked, and its rename draft is
//! the row whose name the user edits.
//!
//! The row menu, the inline rename, the marks, and the drag are task 7.7's; the
//! screen's window-local keys are task 7.8's.

mod controls;
mod keys;
pub(crate) mod last_seen;
mod screen;
pub(crate) mod state_view;
#[cfg(test)]
mod tests;

pub(crate) use controls::{
    LATENCY_MAX_MS, LATENCY_MIN_MS, RowMenu, SnapcastControls, SnapcastPress, SnapcastTarget,
    StreamPicker, cancel_rename, commit_latency, commit_rename, latency_draft, latency_ms,
    latency_slider_ms, press_snapcast_row, stream_control_label, volume_pct_at,
};
pub(crate) use keys::route_snapcast_key;
pub use screen::SnapcastScreen;
