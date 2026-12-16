//! The window's hover tooltips (design D1 of `gui-tooltips`): one attribute any
//! element opts into, one machine that times the reveal, and one store that
//! hands the visible tooltip to the root's floating layer.
//!
//! Blitz paints no HTML `title` tooltip, so mbv paints its own. A call site sets
//! [`TOOLTIP_ATTRIBUTE`] on the element the tooltip describes; [`hovered_tooltip`]
//! resolves the nearest tooltipped ancestor of the hovered node,
//! [`TooltipMachine`] times its reveal and dismissal, and [`TooltipStore`] writes
//! the visible tooltip into the root's signal only when it changed — so a hover
//! that shows nothing re-renders nothing.
//!
//! The machine is pure over an injected [`Clock`], so its contracts are unit
//! tests with `RecordingClock` and no test sleeps.

mod hover;
mod layer;
mod machine;
mod place;

#[cfg(test)]
mod tests;

pub use hover::{TooltipRect, TooltipTarget, hovered_carrier, hovered_tooltip};
pub use layer::TooltipLayer;
pub use machine::{DismissKind, TooltipMachine};
pub use place::{TooltipPlacement, place_tooltip};

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use dioxus_native::prelude::{Signal, VirtualDom, WritableExt};

use crate::window::clock::{Clock, TimerId};

/// The attribute an element carries to opt into a tooltip: its value is the
/// text, and an empty value is an opt-out for a descendant of a tooltipped
/// element.
pub const TOOLTIP_ATTRIBUTE: &str = "data-tooltip";

/// How long the pointer rests on an element before its tooltip appears.
pub const SHOW_DELAY: Duration = Duration::from_millis(500);

/// How long off every tooltipped element a shown tooltip keeps the session
/// warm, so the next element's tooltip appears without [`SHOW_DELAY`].
pub const WARM_GRACE: Duration = Duration::from_millis(300);

/// The tooltip the root's layer paints (design D3): the text and the box it
/// anchors to. Two tooltips that paint the same box compare equal, so a hover
/// that only moves within one anchor writes no signal.
#[derive(Debug, Clone, PartialEq)]
pub struct VisibleTooltip {
    /// The tooltip's text.
    pub text: String,
    /// The anchor box the bubble is placed against.
    pub anchor: TooltipRect,
}

impl VisibleTooltip {
    /// The tooltip a target paints.
    fn of(target: &TooltipTarget) -> Self {
        Self {
            text: target.text.clone(),
            anchor: target.anchor,
        }
    }
}

/// The root's tooltip signal, held by the launch copy (design D3).
///
/// The root provides its signal and the window's [`Clock`] through
/// [`Self::provide`] while its tree builds; the launch copy and the drain task
/// feed the hovered target, the dismissals, and the machine's timer in. The
/// store keeps the tooltip it last wrote, so hovering while nothing is visible —
/// or moving within one anchor — costs one comparison and marks no subscriber.
#[derive(Clone, Default)]
pub struct TooltipStore {
    /// The root's signal, `None` until its tree builds.
    signal: Rc<RefCell<Option<Signal<Option<VisibleTooltip>>>>>,
    /// The tooltip the last write carried.
    written: Rc<RefCell<Option<VisibleTooltip>>>,
    /// The timing machine, `None` until the root provides its clock.
    machine: Rc<RefCell<Option<TooltipMachine>>>,
}

impl std::fmt::Debug for TooltipStore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TooltipStore")
            .field("provided", &self.signal.borrow().is_some())
            .field("written", &self.written.borrow())
            .finish_non_exhaustive()
    }
}

impl TooltipStore {
    /// A store no root has provided its signal through yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The root handed its signal and the window's clock over (design D3):
    /// called once, while its tree builds. The new machine starts cold and
    /// suppresses nothing, and the signal starts at `None` as the root's does.
    pub fn provide(&self, visible: Signal<Option<VisibleTooltip>>, clock: Arc<dyn Clock>) {
        *self.signal.borrow_mut() = Some(visible);
        *self.written.borrow_mut() = None;
        *self.machine.borrow_mut() = Some(TooltipMachine::new(clock));
    }

    /// The tooltip the pointer rests on (design D2), or `None` while it rests on
    /// nothing tooltipped: the machine times the reveal, and the layer paints it
    /// when the machine makes it visible.
    pub fn hover(&self, vdom: &VirtualDom, target: Option<TooltipTarget>) {
        self.change(|machine| machine.hover(target));
        self.publish(|mut signal, value| vdom.in_runtime(move || signal.set(value)));
    }

    /// Dismiss the tooltip (design D2, D3): `carrier` is the `data-tooltip` node
    /// the pointer rests in, which an interaction keeps suppressed until hover
    /// moves off it. A visible tooltip ignores everything but
    /// [`DismissKind::Clear`], so it stays until the pointer leaves its item.
    pub fn dismiss(&self, vdom: &VirtualDom, kind: DismissKind, carrier: Option<usize>) {
        self.change(|machine| machine.dismiss(kind, carrier));
        self.publish(|mut signal, value| vdom.in_runtime(move || signal.set(value)));
    }

    /// Whether the layer paints a tooltip right now (design D2): a visible
    /// tooltip follows the pointer, so the window reads the hover for it even
    /// while a button is held, and only the pointer leaving its item hides it.
    #[must_use]
    pub fn showing(&self) -> bool {
        self.machine
            .borrow()
            .as_ref()
            .is_some_and(TooltipMachine::shows)
    }

    /// Consume a timer the clock passed if the machine armed it (design D3), so
    /// the drain never forwards it to `FiredTimers`. The drain dispatches inside
    /// the vdom's runtime, so the signal write needs no `VirtualDom` to enter it.
    #[must_use]
    pub fn on_timer(&self, timer: TimerId) -> bool {
        let mut matched = false;
        self.change(|machine| matched = machine.on_timer(timer));
        if matched {
            self.publish(|mut signal, value| signal.set(value));
        }
        matched
    }

    /// Run `change` over the machine, once the root has provided one.
    fn change(&self, change: impl FnOnce(&mut TooltipMachine)) {
        let mut guard = self.machine.borrow_mut();
        if let Some(machine) = guard.as_mut() {
            change(machine);
        }
    }

    /// Write the machine's tooltip into the root's signal when it differs from
    /// the one last written (design D3). A signal write marks its subscribers, an
    /// equal value included, so the comparison is what keeps a hover that shows
    /// nothing from re-rendering the window.
    ///
    /// `write` carries the signal into the root's runtime: the launch copy and
    /// the re-dock write from outside it, through [`VirtualDom::in_runtime`],
    /// while the drain's timer dispatch is already inside it.
    fn publish(&self, write: impl FnOnce(Signal<Option<VisibleTooltip>>, Option<VisibleTooltip>)) {
        let visible = self
            .machine
            .borrow()
            .as_ref()
            .and_then(TooltipMachine::visible);
        if self.written.borrow().as_ref() == visible.as_ref() {
            return;
        }
        let Some(signal) = *self.signal.borrow() else {
            return;
        };
        write(signal, visible.clone());
        *self.written.borrow_mut() = visible;
    }
}
