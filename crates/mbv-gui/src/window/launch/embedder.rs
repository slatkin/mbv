//! The embedder events the window's controls and its drain send the shell: the
//! Pin or Unpin press that re-docks the window, and the commands the drain
//! answers an Owner request with.
//!
//! They travel as `BlitzShellEvent::Embedder` payloads, which `proxy_wake_up`
//! downcasts (`add-gui-inline-video` and `gui-pin-window` events take the same
//! route).

use crate::window::pin::host::PanelOptions;

/// The embedder event a Pin or Unpin press sends (`gui-pin-window` design D5).
/// The handler runs the panel host's request first and re-creates the window
/// only after the host accepts it. A Pin carries the options the document
/// computed at the press (design D5 step 1).
#[derive(Debug)]
pub enum RedockEvent {
    /// Pin: open the panel with these options.
    Pin(PanelOptions),
    /// Unpin: release the panel.
    Unpin,
}

impl RedockEvent {
    /// The pinned state the press asks for.
    #[must_use]
    pub fn pinned(&self) -> bool {
        matches!(self, Self::Pin(_))
    }
}

/// An embedder command the drain sends the shell (design D5). `CloseCurrent`
/// names no window: `proxy_wake_up` closes the current one, so a quit after a
/// re-dock still ends the event loop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShellCommand {
    /// Close the window the application currently holds.
    CloseCurrent,
    /// The panel host accepted a toggle (design D12): the frame gate follows it.
    /// Only a pinned window toggles (`toggle_pinned_window`), so the gate is
    /// always pinned.
    PanelToggled,
}
