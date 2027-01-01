//! The `App` impls that carry no state of their own: the toast facts a test
//! reads, the letter-pill capability switch a Client that presents no
//! letter-range pill row calls, and the diagnostic outline.
//!
//! They share no field, so no state group owns them and no setter family
//! gathers them; they sit in their own child module of `app_struct` and keep
//! that file within its line ceiling.

use super::App;

impl App {
    /// The newest toast's text, whether or not its duration has run out, or
    /// `""` when there is none (design D5). A test read: the presented toasts
    /// come from `toast_presentation` and `toast_cards`.
    #[cfg(any(test, feature = "test"))]
    #[must_use]
    pub fn newest_toast_text(&self) -> &str {
        self.toasts.newest().map_or("", |toast| toast.text.as_str())
    }

    /// The newest toast's severity, whether or not its duration has run out,
    /// or the default when there is none (design D5). A test read.
    #[cfg(any(test, feature = "test"))]
    pub fn newest_toast_severity(&self) -> crate::app::dispatch::notify::ToastSeverity {
        self.toasts
            .newest()
            .map_or_else(Default::default, |toast| toast.severity)
    }

    /// Declare that this Client presents no letter-range pill row. Every
    /// library list then holds its whole listing: no first-load default pill,
    /// and no navigation landing narrows the list to the landed item's letter
    /// group. The TUI Client never calls it, so its pills do not change.
    pub fn disable_letter_pills(&mut self) {
        self.letter_pills = false;
    }
}

/// `App` carries the shell's whole state machine, including live Player,
/// protocol, and channel handles, so its `Debug` names the type and stops
/// there instead of walking that state.
impl std::fmt::Debug for App {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("App").finish_non_exhaustive()
    }
}
