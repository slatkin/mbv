//! The Snapcast rows (`add-snapcast-service` design D8, tasks 7.5–7.8): the
//! Service's content, painted in the Settings screen's Snapcast section since
//! the user decision 2026-12-02. The rows' hand the frame and the row controls
//! to SNAPCAST LIST, which paints the Snapclient rows, a head only over a
//! group of more than one client, and the streams on the window's LIST BASE.
//! While the Service is not Ready the section paints the state in place of
//! the rows, and while this machine's Snapclient is not connected it paints
//! that fact above them. The window owns the pick (the level's list state),
//! the open stream pick, the row menus, and the rename draft (design D11 of
//! the GUI client design); the core owns the data. The window's marks are the
//! Snapclients the user marked, and its rename draft is the row whose name
//! the user edits.
//!
//! The row menu, the inline rename, the marks, and the drag are task 7.7's;
//! the rows' window-local keys are task 7.8's, routed while the Settings
//! screen shows the Snapcast section.

mod controls;
mod keys;
pub(crate) mod state_view;
#[cfg(test)]
mod tests;

/// The local Snapclient's connection toggle's label, shared by the rows'
/// header and the top bar's shortcut (user requirement 2026-12-02).
pub(crate) const CONNECT_TO_SNAPSERVER_LABEL: &str = "Connect to Snapserver";

pub(crate) use controls::{
    LATENCY_MAX_MS, LATENCY_MIN_MS, RowMenu, SnapcastControls, SnapcastPress, SnapcastTarget,
    StreamPicker, cancel_rename, commit_latency, commit_rename, latency_draft, latency_ms,
    latency_slider_ms, press_snapcast_row, stream_control_label, track_width, volume_pct_at,
};
pub(crate) use keys::route_snapcast_key;
