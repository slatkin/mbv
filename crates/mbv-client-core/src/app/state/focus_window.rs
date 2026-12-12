//! The Owner's request that this Client's window come forward
//! (`add-gui-inline-video` design D18, D19): the one fact a Client with a
//! window drains, and the token its window activates itself with.
//!
//! The request names no Client: only a Client that advertised
//! `single-gui-window` receives it, so no traffic here is gated on a Client
//! kind. A Client with no window never takes it.

use crate::app::App;

/// One `PlayerEvent::FocusWindow` the Owner sent this Client: the activation
/// token the second launch read from `XDG_ACTIVATION_TOKEN`, when it had one.
///
/// A Client takes it with [`App::take_focus_window_request`] after the tick and
/// brings its window forward: a pinned window shows its panel, an unpinned one
/// activates itself with the token, and an unpinned one with none only asks for
/// attention (design D19).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowFocusRequest {
    /// The activation token the second launch passed, or `None` when it had
    /// none (`OwnerAction::Open` never has one).
    pub activation_token: Option<String>,
}

impl App {
    /// Take the Owner's request that this Client's window come forward (design
    /// D19). The request is handed out once: a Client drains it after each tick
    /// and brings its window forward.
    pub fn take_focus_window_request(&mut self) -> Option<WindowFocusRequest> {
        self.focus_window_request.take()
    }

    /// Store the Owner's request that this Client's window come forward (the
    /// `PlayerEvent::FocusWindow` dispatch arm, design D18), until a Client
    /// takes it with [`App::take_focus_window_request`]. The latest request
    /// replaces an untaken one: two requests ahead of a drain are one window
    /// that comes forward once.
    pub(in crate::app) fn store_focus_window_request(&mut self, activation_token: Option<String>) {
        self.focus_window_request = Some(WindowFocusRequest { activation_token });
    }
}
