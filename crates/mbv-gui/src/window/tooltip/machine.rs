//! The tooltip state machine (design D3 of `gui-tooltips`): a cold hover waits
//! [`SHOW_DELAY`], a visible tooltip switches immediately, and a tooltip that
//! just went away keeps the session warm for [`WARM_GRACE`] so sliding across a
//! toolbar shows each label without the delay.
//!
//! ```text
//!   Idle { suppressed } --hover(t)--> Pending { t, timer }
//!   Pending { t, timer } --on_timer--> Visible { t }
//!   Visible { t } --hover(other)--> Visible { other }
//!   Visible { t } --hover(None)--> Warm { timer }
//!   Warm { timer } --hover(t)--> Visible { t }
//!   Warm { timer } --on_timer--> Idle { suppressed: None }
//!   Pending | Warm | Idle --dismiss(Interaction, carrier)--> Idle { suppressed: carrier }
//!   Pending | Warm | Idle --dismiss(Scroll)--> Idle { suppressed: None }
//!   Visible --dismiss(Interaction | Scroll)--> Visible { t }
//!   any --dismiss(Clear)--> Idle { suppressed: None }
//! ```
//!
//! A visible tooltip stays until the pointer leaves its item: a press, a key, a
//! focus loss, and the wheel leave it standing, and only the hover moving off
//! the item (or `Clear`) takes it away.
//!
//! The machine owns no signal and no DOM: it is pure over the injected
//! [`Clock`], so its contracts are unit tests over `RecordingClock`.

use std::sync::Arc;

use crate::window::clock::{Clock, TimerId};
use crate::window::tooltip::hover::TooltipTarget;
use crate::window::tooltip::{SHOW_DELAY, VisibleTooltip, WARM_GRACE};

/// Why a tooltip went away (design D3).
///
/// Only [`Self::Clear`] takes a visible tooltip away: a visible one stays until
/// the pointer leaves its item, and the hover moving off the item is what says
/// so. The other two kinds reach the machine to cancel a tooltip that has not
/// shown yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DismissKind {
    /// The user acted: a press, a key, or a focus loss. A pending reveal is
    /// cancelled and the node under the pointer stays suppressed, so the
    /// tooltip does not return while the pointer rests on the control the user
    /// just used. A visible tooltip stays.
    Interaction,
    /// The wheel: a pending reveal is cancelled and nothing stays suppressed,
    /// so the pointer resting on afterwards arms again. A visible tooltip
    /// stays — scrolling under a still pointer does not take the label away,
    /// and the item leaving the pointer does.
    Scroll,
    /// Nothing stays suppressed: the pointer left the window, the window
    /// re-docked, or the target unmounted. A visible tooltip goes too.
    Clear,
}

/// The machine's one state (design D3).
#[derive(Debug, Clone, PartialEq)]
enum State {
    /// Nothing is visible and no reveal is pending. `suppressed` is the
    /// tooltip's carrier — the node Blitz resolved as hovered, so a press on a
    /// glyph suppresses the button it sits in — which no hover re-arms until
    /// hover moves off it.
    Idle {
        /// The tooltip carrier whose bubble stays suppressed.
        suppressed: Option<usize>,
    },
    /// A reveal is pending: `timer` fires it after [`SHOW_DELAY`].
    Pending {
        /// The target that fires.
        target: TooltipTarget,
        /// The armed reveal.
        timer: TimerId,
    },
    /// The tooltip is painted on `target`.
    Visible {
        /// The painted target.
        target: TooltipTarget,
    },
    /// A tooltip just went away: the session stays warm for [`WARM_GRACE`],
    /// during which the next target shows immediately.
    Warm {
        /// The armed cool-down.
        timer: TimerId,
    },
}

/// The tooltip timing machine (design D3): what the pointer rests on, and when
/// the tooltip shows and hides.
pub struct TooltipMachine {
    /// The window's clock, for the reveal and the cool-down.
    clock: Arc<dyn Clock>,
    /// The state the last hover or dismissal left.
    state: State,
}

impl std::fmt::Debug for TooltipMachine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TooltipMachine")
            .field("state", &self.state)
            .finish_non_exhaustive()
    }
}

impl TooltipMachine {
    /// A machine for `clock`, cold and suppressing nothing.
    #[must_use]
    pub fn new(clock: Arc<dyn Clock>) -> Self {
        Self {
            clock,
            state: State::Idle { suppressed: None },
        }
    }

    /// The pointer now rests on `target` (design D3).
    pub fn hover(&mut self, target: Option<TooltipTarget>) {
        let state = std::mem::replace(&mut self.state, State::Idle { suppressed: None });
        self.state = match state {
            State::Idle { suppressed } => self.idle_hover(suppressed, target),
            State::Pending {
                target: current,
                timer,
            } => self.pending_hover(&current, timer, target),
            State::Visible { .. } => self.visible_hover(target),
            State::Warm { timer } => self.warm_hover(timer, target),
        };
    }

    /// Dismiss whatever the machine shows or pends (design D3). `carrier` is the
    /// tooltip carrier under the pointer, which [`DismissKind::Interaction`]
    /// keeps suppressed.
    ///
    /// A visible tooltip stays: it goes when the pointer leaves its item, which
    /// reaches the machine as a hover rather than as a dismissal, so a press on
    /// the control the user is reading — and the label that press changes under
    /// the still pointer — leaves the bubble where it is. Only
    /// [`DismissKind::Clear`] takes it away.
    pub fn dismiss(&mut self, kind: DismissKind, carrier: Option<usize>) {
        if kind != DismissKind::Clear && self.shows() {
            return;
        }
        self.cancel();
        let suppressed = match kind {
            DismissKind::Interaction => carrier,
            DismissKind::Scroll | DismissKind::Clear => None,
        };
        self.state = State::Idle { suppressed };
    }

    /// A timer the clock passed (design D3): whether the machine armed it, and
    /// so consumed it.
    pub fn on_timer(&mut self, timer: TimerId) -> bool {
        let state = std::mem::replace(&mut self.state, State::Idle { suppressed: None });
        match state {
            State::Pending {
                target,
                timer: armed,
            } if armed == timer => {
                self.state = State::Visible { target };
                true
            }
            // The cool-down leaves the session cold, as the state now is.
            State::Warm { timer: armed } if armed == timer => true,
            other => {
                self.state = other;
                false
            }
        }
    }

    /// The tooltip the layer paints, or `None` while none is visible.
    #[must_use]
    pub fn visible(&self) -> Option<VisibleTooltip> {
        match &self.state {
            State::Visible { target } => Some(VisibleTooltip::of(target)),
            State::Idle { .. } | State::Pending { .. } | State::Warm { .. } => None,
        }
    }

    /// Whether a tooltip is painted (design D2, D3), which is what the window
    /// reads to keep following the pointer for it and what keeps it standing
    /// through everything but [`DismissKind::Clear`].
    #[must_use]
    pub fn shows(&self) -> bool {
        matches!(self.state, State::Visible { .. })
    }

    /// The hover from [`State::Idle`]: the carrier the last interaction
    /// suppressed waits until the pointer moves off it, and any other node arms
    /// the reveal.
    fn idle_hover(&self, suppressed: Option<usize>, target: Option<TooltipTarget>) -> State {
        let Some(target) = target else {
            return State::Idle { suppressed: None };
        };
        if suppressed == Some(target.node_id) {
            return State::Idle { suppressed };
        }
        State::Pending {
            target,
            timer: self.clock.after(SHOW_DELAY),
        }
    }

    /// The hover from [`State::Pending`]: the same carrier keeps the armed
    /// reveal (only its anchor or text moved), and another node restarts the
    /// delay.
    fn pending_hover(
        &self,
        current: &TooltipTarget,
        timer: TimerId,
        target: Option<TooltipTarget>,
    ) -> State {
        let Some(target) = target else {
            self.clock.cancel(timer);
            return State::Idle { suppressed: None };
        };
        if target.node_id == current.node_id {
            return State::Pending { target, timer };
        }
        self.clock.cancel(timer);
        State::Pending {
            target,
            timer: self.clock.after(SHOW_DELAY),
        }
    }

    /// The hover from [`State::Visible`]: another target switches immediately —
    /// the warm session — and no target starts the cool-down.
    fn visible_hover(&self, target: Option<TooltipTarget>) -> State {
        let Some(target) = target else {
            return State::Warm {
                timer: self.clock.after(WARM_GRACE),
            };
        };
        State::Visible { target }
    }

    /// The hover from [`State::Warm`]: a target within the grace window shows
    /// immediately, and no target leaves the cool-down armed.
    fn warm_hover(&self, timer: TimerId, target: Option<TooltipTarget>) -> State {
        let Some(target) = target else {
            return State::Warm { timer };
        };
        self.clock.cancel(timer);
        State::Visible { target }
    }

    /// Cancel the armed reveal or cool-down, if the state holds one.
    fn cancel(&self) {
        match &self.state {
            State::Pending { timer, .. } | State::Warm { timer } => self.clock.cancel(*timer),
            State::Idle { .. } | State::Visible { .. } => {}
        }
    }
}
