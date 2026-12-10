//! Tests of the playing mark's phase (D9 of `artist-page-album-sections`): the
//! rule arms, steps, and rests over the recording clock, so no test waits. The
//! scope holds the signals; the tests drive the rule the way the root's effect
//! and the drain do.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use dioxus_native::prelude::*;
use rstest::rstest;

use super::MarkPhase;
use crate::bridge::frame::playback::GuiPlayhead;
use crate::window::clock::{Clock, FiredTimers, RecordingClock};

/// The values the scope builds, handed out to the test: the phase, the anchor
/// the playhead would stamp, and the timers the drain would forward.
type Handles = (MarkPhase, Signal<Option<GuiPlayhead>>, FiredTimers);

/// The props the scope's root reads: the recording clock and the handle it
/// fills.
type Props = (Arc<RecordingClock>, Rc<RefCell<Option<Handles>>>);

/// The scope the phase's signals need, and the handles a test drives.
struct Fixture {
    vdom: VirtualDom,
    phase: MarkPhase,
    anchor: Signal<Option<GuiPlayhead>>,
    fired: FiredTimers,
    clock: Arc<RecordingClock>,
}

/// A scope over a fresh recording clock, no anchor, and one mark mounted.
fn fixture() -> Fixture {
    let clock = Arc::new(RecordingClock::new());
    let out: Rc<RefCell<Option<Handles>>> = Rc::new(RefCell::new(None));
    let props: Props = (Arc::clone(&clock), Rc::clone(&out));
    let mut vdom = VirtualDom::new_with_props(scope_root, props);
    vdom.rebuild_in_place();
    let (phase, anchor, fired) = out
        .borrow_mut()
        .take()
        .expect("the scope built its handles");
    Fixture {
        vdom,
        phase,
        anchor,
        fired,
        clock,
    }
}

/// The scope's root: the signals the phase holds live in its scope, so the
/// root creates them and hands them back out through the fixture.
fn scope_root(props: Props) -> Element {
    let (clock, out) = props;
    let anchor: Signal<Option<GuiPlayhead>> = use_signal(|| None);
    let clock: Arc<dyn Clock> = clock;
    let phase = use_hook(|| MarkPhase::new(clock, anchor));
    let fired = use_hook(FiredTimers::new);
    out.borrow_mut().replace((phase, anchor, fired));
    drop(out);
    rsx! {}
}

/// An anchor playing an item in slot 7.
fn playing() -> GuiPlayhead {
    GuiPlayhead {
        active: true,
        active_slot: Some(7),
        position_ticks: 0,
        runtime_ticks: 10_000_000,
        paused: false,
    }
}

/// A deadline far past every timer the test arms, for
/// [`RecordingClock::fire_due`].
fn long_past() -> Instant {
    Instant::now() + Duration::from_secs(3600)
}

impl Fixture {
    /// Stamp the playhead's anchor, as the playhead's stamp does (D9).
    fn stamp(&mut self, value: Option<GuiPlayhead>) {
        let mut anchor = self.anchor;
        self.vdom.in_runtime(move || anchor.set(value));
    }

    /// A mark mounting into the phase.
    fn mount(&mut self) {
        let mut phase = self.phase.clone();
        self.vdom.in_runtime(move || phase.mount());
    }

    /// A mark unmounting.
    fn unmount(&mut self) {
        let mut phase = self.phase.clone();
        self.vdom.in_runtime(move || phase.unmount());
    }

    /// Re-evaluate the rule, as the root's effect does.
    fn settle(&mut self) {
        let mut phase = self.phase.clone();
        self.vdom.in_runtime(move || phase.settle());
    }

    /// Fire every armed timer into the phase, as the drain forwards them (D9).
    fn fire(&mut self) {
        let ids = self.clock.fire_due(long_past());
        let mut phase = self.phase.clone();
        let mut fired = self.fired;
        self.vdom.in_runtime(move || {
            for id in ids {
                fired.push(id);
            }
            phase.on_fired(&mut fired);
        });
    }

    /// Fire `steps` timers, one after the other.
    fn fire_times(&mut self, steps: usize) {
        for _ in 0..steps {
            self.fire();
        }
    }

    /// The step a mark paints now.
    fn step(&self) -> Option<u8> {
        self.phase.step()
    }
}

/// A playing phase one step in: one mark mounted, settled, and one timer fired.
fn stepped() -> Fixture {
    let mut fixture = fixture();
    fixture.stamp(Some(playing()));
    fixture.mount();
    fixture.settle();
    fixture.fire();
    fixture
}

/// Contract (D9): the phase steps while playback plays and a mark is mounted —
/// the rule arms one timer, and every firing moves the step one place.
#[rstest]
#[case::armed(0, Some(0))]
#[case::after_one(1, Some(1))]
#[case::wrapped(4, Some(0))]
fn the_phase_steps_while_playback_plays_and_a_mark_is_mounted(
    #[case] fires: usize,
    #[case] step: Option<u8>,
) {
    let mut fixture = fixture();
    fixture.stamp(Some(playing()));
    fixture.mount();
    fixture.settle();

    assert_eq!(fixture.clock.pending(), 1, "the playing rule armed no step");

    fixture.fire_times(fires);

    assert_eq!(fixture.step(), step, "the phase moved to another step");
    assert_eq!(fixture.clock.pending(), 1, "a step left no timer armed");
}

/// A pause on the playhead: the anchor's paused fact.
fn paused(fixture: &mut Fixture) {
    fixture.stamp(Some(GuiPlayhead {
        paused: true,
        ..playing()
    }));
}

/// A stop on the playhead: no transport is active.
fn stopped(fixture: &mut Fixture) {
    fixture.stamp(Some(GuiPlayhead {
        active: false,
        ..playing()
    }));
}

/// The last mark unmounting.
fn unmounted(fixture: &mut Fixture) {
    fixture.unmount();
}

/// Contract (D9): a pause, a stop, or the last unmount cancels the timer and
/// rests the mark.
#[rstest]
#[case::pause(paused)]
#[case::stop(stopped)]
#[case::last_unmount(unmounted)]
fn a_pause_a_stop_or_the_last_unmount_cancels_the_timer_and_rests_the_mark(
    #[case] rest: fn(&mut Fixture),
) {
    let mut fixture = stepped();
    rest(&mut fixture);

    fixture.settle();

    assert_eq!(fixture.step(), None, "the mark kept its step");
    assert!(
        fixture.clock.fire_due(long_past()).is_empty(),
        "the mark kept its timer armed"
    );
}
