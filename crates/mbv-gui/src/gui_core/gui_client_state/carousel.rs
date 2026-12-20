//! The Library summary panel's carousel steps: the bare `Left` and `Right` the
//! one Keyboard Router resolves while the pointer rests over the strip's
//! visible area.
//!
//! The step is a request, not panel state: the strip's offset and its window
//! are the window's (design D3 of `library-summary-panel`), so this file only
//! mints the ordinal and the direction the summary frame carries. The strip
//! applies a request it has not applied, exactly as it applies one `<` or `>`
//! press, so one gesture is one step on every screen that paints a strip.

use crate::bridge::frame::summary::GuiSummaryStep;
use crate::bridge::keys::KeyTarget;
use crate::gui_core::GuiClientState;

impl GuiClientState {
    /// The latest step the router resolved over the strip, `None` until the
    /// first: the summary frame carries it, and a strip reads it once.
    #[must_use]
    pub(crate) fn summary_carousel_step(&self) -> Option<GuiSummaryStep> {
        self.carousel_step
    }

    /// Raise one carousel step in the direction the flag names (`true` steps
    /// forward, the `>` control's step): the keyboard's answer to a bare arrow
    /// over the strip, whose ordinal rises by one so the strip applies it
    /// exactly once.
    pub(crate) fn raise_summary_carousel_step(&mut self, forward: bool) {
        let seq = self.carousel_step.map_or(1, |step| step.seq + 1);
        self.carousel_step = Some(GuiSummaryStep { seq, forward });
    }

    /// The pointer target the key in hand named: the core thread records it
    /// from each key's target before the router resolves it, as it sets the
    /// Panel focus, so the router's own facts never lag the pointer.
    #[must_use]
    pub(crate) fn key_target(&self) -> KeyTarget {
        self.key_target
    }

    /// Record the key in hand's pointer target, as `apply_panel_focus` records
    /// its panel.
    pub(crate) fn set_key_target(&mut self, target: KeyTarget) {
        self.key_target = target;
    }
}
