//! The playing mark's steps (D9 of `artist-page-album-sections`): the phase
//! every mounted `PlayingBars` mark paints, and the one timer that moves it.
//!
//! The spec's rule is that the mark moves while playback plays and stands still
//! while playback is paused, so the phase steps once per [`STEP_MS`] while the
//! playhead's anchor is active, not paused, and at least one mark is mounted,
//! and rests at `None` otherwise. The mechanism is the playhead's own: a signal
//! holds the armed [`TimerId`], an effect re-evaluates the rule, and the root's
//! drain hands a fired id back through [`FiredTimers`]. The rule reads the
//! playhead's anchor signal, so a stamp that pauses or stops playback makes the
//! next `settle` cancel the timer, and the last mark's unmount does the same.
//!
//! No CSS keyframes and no per-frame loop, by D9: a keyframe cannot be told to
//! stand still at a pause, and a frame loop held the window's main thread near
//! half a core. The step is one signal, and only a mounted mark reads it, so a
//! step repaints the marks and nothing else in the window.

use std::sync::Arc;
use std::time::Duration;

use dioxus_native::prelude::*;

use crate::bridge::frame::playback::GuiPlayhead;
use crate::window::clock::{Clock, FiredTimers, TimerId};

/// One step's width: four steps a second, the pace D9 names.
const STEP_MS: u64 = 250;

/// How many steps the phase walks before it wraps.
pub(in crate::window) const STEPS: u8 = 4;

/// The mark's phase (D9): the step signal, the count of mounted marks that
/// decides whether it moves, and the timer that moves it. Provided as context
/// beside the playhead — the signals need the root's scope, so create it there.
#[derive(Clone)]
pub struct MarkPhase {
    clock: Arc<dyn Clock>,
    /// The playhead's anchor signal: the rule reads it, so the playhead's stamp
    /// — a pause, a stop — re-evaluates the rule.
    anchor: Signal<Option<GuiPlayhead>>,
    /// The step a mounted mark paints, `0..STEPS` while the rule holds and
    /// `None` at rest.
    step: Signal<Option<u8>>,
    /// How many marks are mounted, `0` while the window paints none.
    mounted: Signal<u32>,
    /// The armed step timer, `None` while the mark rests.
    timer: Signal<Option<TimerId>>,
}

impl MarkPhase {
    /// A phase over `clock` that reads `anchor` — the playhead's — for the rule.
    /// Call from a component: the signals need its scope.
    #[must_use]
    pub fn new(clock: Arc<dyn Clock>, anchor: Signal<Option<GuiPlayhead>>) -> Self {
        Self {
            clock,
            anchor,
            step: Signal::new(None),
            mounted: Signal::new(0),
            timer: Signal::new(None),
        }
    }

    /// The step a mark paints, `None` at rest (D9). A read, so the mark that
    /// reads it repaints when the step moves and no other component does.
    #[must_use]
    pub fn step(&self) -> Option<u8> {
        self.step.cloned()
    }

    /// A mark mounted (D9): the rule moves the step only while one is. The
    /// caller's effect reads the count, so the rule re-evaluates itself.
    pub fn mount(&mut self) {
        let mounted = self.mounted.peek().cloned();
        self.mounted.set(mounted + 1);
    }

    /// A mark unmounted (D9): the last one rests the step, and the rule's next
    /// evaluation cancels the timer.
    pub fn unmount(&mut self) {
        let mounted = self.mounted.peek().cloned();
        self.mounted.set(mounted.saturating_sub(1));
    }

    /// Re-evaluate the rule (D9): arm the step timer while the anchor is active,
    /// not paused, and a mark is mounted; cancel it and rest the step
    /// otherwise. The reads subscribe, so the caller's effect re-runs on the
    /// playhead's stamp and on a mark's mount or unmount.
    pub fn settle(&mut self) {
        if self.playing() && self.mounted.cloned() > 0 {
            self.arm();
        } else {
            self.rest();
        }
    }

    /// A timer the root's drain forwarded (D9): a fired step moves the phase and
    /// arms the next one, and every other timer leaves the rule to `settle`.
    pub fn on_fired(&mut self, fired: &mut FiredTimers) {
        let armed = self.timer.cloned();
        if let Some(timer) = armed
            && fired.take(timer)
        {
            self.timer.set(None);
            let step = self.step.peek().cloned();
            self.step.set(Some(next_step(step)));
        }
        self.settle();
    }

    /// Whether the anchor plays (D9). A read, never a peek: the rule must see
    /// the playhead's next stamp.
    fn playing(&self) -> bool {
        self.anchor
            .cloned()
            .is_some_and(|anchor| anchor.active && !anchor.paused)
    }

    /// Arm the step timer, once: a firing arms the next step itself.
    fn arm(&mut self) {
        if self.timer.peek().is_some() {
            return;
        }
        if self.step.peek().is_none() {
            self.step.set(Some(0));
        }
        self.timer
            .set(Some(self.clock.after(Duration::from_millis(STEP_MS))));
    }

    /// Cancel the armed step timer and rest the step.
    fn rest(&mut self) {
        let armed = self.timer.peek().cloned();
        if let Some(timer) = armed {
            self.clock.cancel(timer);
            self.timer.set(None);
        }
        if self.step.peek().is_some() {
            self.step.set(None);
        }
    }
}

/// The step after `step`, wrapping: a phase that lost its step starts again at
/// the first.
fn next_step(step: Option<u8>) -> u8 {
    step.map_or(0, |step| (step + 1) % STEPS)
}

/// The root's step rule (D9): consume a fired step, then re-evaluate the rule.
/// The effect reads the armed timer, the playhead's anchor, and the mounted
/// count, so a stamp, a mount, and a fired step all re-run it.
pub fn use_step_rule(mark: MarkPhase) {
    let mut mark = mark;
    let mut fired = use_hook(consume_context::<FiredTimers>);
    use_effect(move || mark.on_fired(&mut fired));
}

/// A mark's mount fact (D9): count the mark into the phase, and retire it when
/// it unmounts. Reports the phase it mounted into, `None` when the window
/// provides none — a mark outside the window then paints the rest shape.
pub fn use_mounted_mark() -> Option<MarkPhase> {
    let mark = use_hook(|| {
        let mut phase = try_consume_context::<MarkPhase>();
        if let Some(phase) = phase.as_mut() {
            phase.mount();
        }
        phase
    });
    // The teardown owns its copy of the handle: the render path still reads the
    // one above.
    let mut teardown = mark.clone();
    use_drop(move || {
        if let Some(phase) = teardown.as_mut() {
            phase.unmount();
        }
    });
    mark
}

#[cfg(test)]
mod tests;
