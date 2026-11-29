//! Headless tests of the scrubber (`gui-queue-panel-redesign` design D4): the
//! seek row's chrome (track, played fill, thumb), its hover time tip, and
//! its clock-free bar. The rows are painted inside the
//! control rows, as the panel paints them, so the elapsed and `−remaining`
//! clocks of the transport row are covered here too. The bar's drag is its
//! own (`upgrade-dioxus-alpha4` design D4): the capture on the bar's press
//! sends the pointer's motion and release to the bar, so the one mounted drag
//! test dispatches real Blitz pointer events. The clocks are the injected
//! recorders (D10); no test waits.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use blitz_dom::Document as _;
use blitz_traits::events::{
    BlitzPointerEvent, BlitzPointerId, MouseEventButton, MouseEventButtons, Point, PointerCoords,
    PointerDetails, UiEvent,
};
use blitz_traits::shell::{ColorScheme, Viewport};
use dioxus_native::prelude::*;

use dioxus_native::{DioxusDocument, DocumentConfig};
use mbv_client_core::NowPlayingMediaKind;
use mbv_surfaces::HitRegion;
use rstest::rstest;

use super::super::art_stage::{ControlRow, ControlRowHandles};
use super::{DragPoint, admit_scrub, press_answer};
use crate::bridge::frame::playback::{
    GuiPlayerControls, GuiPlayhead, GuiQueuePlayback, GuiTransportAvailability,
};
use crate::bridge::intent::GuiPointerGesture;
use crate::core_thread::CoreInput;
use crate::window::channel::CoreLink;
use crate::window::clock::Clock;
use crate::window::components::gesture::DragGesture;
use crate::window::input::f32_from_f64;
use crate::window::playhead::{Playhead, Times};
use crate::window::sections::Sections;

/// One second in Emby ticks (`mbv_emby_model::TICKS_PER_SECOND`).
const SECOND: i64 = 10_000_000;

/// The times the test drives: a frozen monotonic clock (the prediction
/// stays at its anchor) and the wall clock a test sets (D10).
struct FakeTimes {
    wall_ms: Mutex<i64>,
}

impl Times for FakeTimes {
    fn now_ms(&self) -> f64 {
        0.0
    }

    fn wall_now_ms(&self) -> i64 {
        *self.wall_ms.lock().expect("the test clock lives")
    }
}

/// The unix milliseconds whose local time-of-day is `secs_of_day`: the
/// finish clocks paint the local zone, so the test picks the wall clock
/// from the zone the process holds.
fn wall_ms_at_local(secs_of_day: i64) -> i64 {
    (secs_of_day - i64::from(crate::window::time::local_offset().whole_seconds())) * 1000
}

/// The playing transport band's facts (the test's fixture, trimmed to the
/// facts the scrubber reads).
fn playing() -> GuiQueuePlayback {
    GuiQueuePlayback {
        host: String::new(),
        host_is_remote: false,
        shown: true,
        show_controls: true,
        now_playing_title: None,
        now_playing_media: NowPlayingMediaKind::default(),
        parent_line: None,
        episode_badge: None,
        availability: GuiTransportAvailability {
            stop: true,
            next: true,
            previous: false,
        },
        status_indicators: None,
        artwork: None,
        track_chips: None,
        target_choices: Vec::new(),
        controls: GuiPlayerControls::default(),
    }
}

#[derive(Clone)]
struct FixtureProps {
    /// The wall clock the playhead's finish times read.
    wall_ms: i64,
    /// The core channel the scrubber's acts leave through.
    core: Sender<CoreInput>,
    handle: Rc<RefCell<Option<FixtureHandles>>>,
}

/// The context handles the root hands the test.
type FixtureHandles = (Sections, Playhead);

/// The root: provides the section stores and the playhead over the injected
/// clocks, and paints the control rows, as the panel paints them inside its
/// controls block at full scale.
fn scrubber_app(props: FixtureProps) -> Element {
    let FixtureProps {
        wall_ms,
        core,
        handle,
    } = props;
    let sections = use_hook(Sections::new);
    provide_context(sections.clone());
    provide_context(use_hook(DragGesture::new));
    provide_context(CoreLink::new(core));
    let clock: Arc<dyn Clock> = Arc::new(crate::window::clock::RecordingClock::new());
    let times: Arc<dyn Times> = Arc::new(FakeTimes {
        wall_ms: Mutex::new(wall_ms),
    });
    let playhead = use_hook(move || Playhead::new(Arc::clone(&clock), times));
    provide_context(playhead.clone());
    let rows = ControlRowHandles::default();
    let availability = playing().availability;
    handle.borrow_mut().replace((sections, playhead));
    rsx! {
        div {
            style: "--player-scale: 1;",
            ControlRow { paused: false, availability, rows }
        }
    }
}

struct Fixture {
    doc: DioxusDocument,
    sections: Sections,
    playhead: Playhead,
    core: Receiver<CoreInput>,
}

impl Fixture {
    /// The whole text the document paints.
    fn text(&self) -> String {
        use blitz_dom::traversal::TreeTraverser;
        let dom = self.doc.inner();
        let mut out = String::new();
        for id in TreeTraverser::new(&dom) {
            if let Some(node) = dom.get_node(id) {
                out.push_str(&node.text_content());
                out.push('\n');
            }
        }
        out
    }

    /// Poll the document until the effects have run and their re-renders
    /// landed.
    fn poll_until_idle(&mut self) {
        for _ in 0..8 {
            if !self.doc.poll(None) {
                return;
            }
        }
        panic!("document did not become idle");
    }

    /// Write the `playback` section, as the drain task would, and let the
    /// re-render land.
    fn set_playback(&mut self, playback: GuiQueuePlayback) {
        let mut sections = self.sections.clone();
        self.doc
            .vdom
            .in_runtime(move || sections.playback.set(playback));
        self.poll_until_idle();
    }

    /// Stamp the playhead's anchor (design D5): the clocks start exactly at
    /// it.
    fn stamp(&mut self, anchor: GuiPlayhead) {
        let mut playhead = self.playhead.clone();
        self.doc.vdom.in_runtime(move || playhead.stamp(anchor));
        self.poll_until_idle();
    }

    /// The node's client rectangle, in the window's logical pixels.
    fn rect(&self, selector: &str) -> (f32, f32, f32, f32) {
        let node = self
            .doc
            .inner()
            .query_selector(selector)
            .expect("the selector is valid")
            .expect("the node is painted");
        let rect = self
            .doc
            .inner()
            .get_client_bounding_rect(node)
            .expect("the node is laid out");
        (
            f32_from_f64(rect.x),
            f32_from_f64(rect.y),
            f32_from_f64(rect.width),
            f32_from_f64(rect.height),
        )
    }

    /// Dispatch one Blitz pointer event at `x`/`y`.
    fn pointer(&mut self, kind: BlitzPointerKind, x: f32, y: f32) {
        self.doc.handle_ui_event(pointer(kind, x, y));
    }

    /// The inputs the core channel has received so far.
    fn inputs(&self) -> Vec<CoreInput> {
        self.core.try_iter().collect()
    }
}

/// The pointer kind one step of the mounted drag carries.
#[derive(Clone, Copy)]
enum BlitzPointerKind {
    Move,
    Down,
    Up,
}

/// The pointer event the shell builds for `x`/`y`, with the button the kind
/// says is held.
fn pointer(kind: BlitzPointerKind, x: f32, y: f32) -> UiEvent {
    let coords = PointerCoords {
        page_x: x,
        page_y: y,
        screen_x: x,
        screen_y: y,
        client_x: x,
        client_y: y,
    };
    let buttons = match kind {
        BlitzPointerKind::Move | BlitzPointerKind::Up => MouseEventButtons::None,
        BlitzPointerKind::Down => MouseEventButtons::Primary,
    };
    let event = BlitzPointerEvent {
        id: BlitzPointerId::mouse(),
        is_primary: true,
        coords,
        button: MouseEventButton::Main,
        buttons,
        mods: Modifiers::default(),
        details: PointerDetails::default(),
        element: Point::default(),
        active_pointers: Arc::default(),
    };
    match kind {
        BlitzPointerKind::Move => UiEvent::PointerMove(event),
        BlitzPointerKind::Down => UiEvent::PointerDown(event),
        BlitzPointerKind::Up => UiEvent::PointerUp(event),
    }
}

fn built() -> Fixture {
    // The wall clock at 20:57:40 local, so a 200 s item at its 60th second
    // finishes at exactly 21:00 (the test's TEST_WALL).
    let handle = Rc::new(RefCell::new(None));
    let (core, core_receiver) = channel();
    let mut doc = DioxusDocument::new(
        VirtualDom::new_with_props(
            scrubber_app,
            FixtureProps {
                wall_ms: wall_ms_at_local(20 * 3600 + 57 * 60 + 40),
                core,
                handle: Rc::clone(&handle),
            },
        ),
        DocumentConfig {
            viewport: Some(Viewport::new(400, 400, 1.0, ColorScheme::Light)),
            ..DocumentConfig::default()
        },
    );
    doc.initial_build();
    doc.inner.borrow_mut().resolve(0.0);
    let (sections, playhead) = handle
        .borrow()
        .clone()
        .expect("the root handed the fixtures over");
    let mut fixture = Fixture {
        doc,
        sections,
        playhead,
        core: core_receiver,
    };
    fixture.poll_until_idle();
    fixture.doc.inner.borrow_mut().resolve(0.0);
    fixture.poll_until_idle();
    fixture
}

/// Contract (`gui-queue-panel-redesign` design D3): the clocks paint on the
/// transport row — the elapsed time, and the remaining time behind the
/// canvas minus, with no finish clock (the panel's `ends` hint is gone,
/// 2026-11-16). The wall clock at 20:57:40 puts a 200 s item at its 60th
/// second's finish at exactly 21:00.
#[test]
fn the_transport_row_paints_the_elapsed_and_remaining_clocks() {
    let mut fixture = built();
    fixture.set_playback(playing());
    fixture.stamp(GuiPlayhead {
        active: true,
        active_slot: Some(1),
        position_ticks: 60 * SECOND,
        runtime_ticks: 200 * SECOND,
        paused: false,
    });

    let text = fixture.text();
    assert!(text.contains("1:00"), "{text}");
    assert!(text.contains("\u{2212}2:20"), "{text}");
    assert!(!text.contains("ends"), "{text}");
}

/// The bar the presses land on: 200 wide, the seek row's height, at the
/// origin.
fn bar() -> HitRegion {
    HitRegion::new(0.0, 0.0, 200.0, super::SEEK_ROW_HEIGHT_PX)
}

/// A pointer at `x` on the bar's middle line.
fn point(x: f32) -> DragPoint {
    DragPoint { x, y: 7.0 }
}

/// Contract (task 13.35, `gui-client`: "a press on the bar SHALL seek"): a
/// press on the bar sends the fraction its column names, a press outside the
/// bar's span sends nothing, and an open overlay takes the press's drag — the
/// core's gate dismisses the overlay and consumes the seek — so nothing seeks
/// under the overlay and no drag follows the dismissal.
#[rstest]
#[case::on_the_bar(100.0, false, Some(0.5), true)]
#[case::off_the_bar(260.0, false, None, true)]
#[case::overlay_open(100.0, true, Some(0.5), false)]
fn a_press_seeks_its_column_and_arms_a_drag(
    #[case] x: f32,
    #[case] overlay_open: bool,
    #[case] seek: Option<f64>,
    #[case] arms_drag: bool,
) {
    let answer = press_answer(Some(bar()), point(x), overlay_open);

    assert_eq!(answer.seek, seek);
    assert_eq!(answer.arms_drag, arms_drag);
}

/// Contract (task 13.35): a drag seeks each admitted motion over the bar and
/// stops seeking once it leaves the bar; a drag that anchored off the bar is
/// not a scrub of this bar at all.
#[rstest]
#[case::over_the_bar(0.0, 150.0, Some(0.75))]
#[case::off_the_bar(0.0, 260.0, None)]
#[case::anchored_off_the_bar(260.0, 150.0, None)]
fn a_drag_seeks_only_while_it_is_on_the_bar(
    #[case] origin_x: f32,
    #[case] at_x: f32,
    #[case] expected: Option<f64>,
) {
    let admitted = admit_scrub(bar(), point(origin_x), point(at_x), None, Instant::now());

    assert_eq!(admitted, expected);
}

/// Contract (design D4, task 2.2): the bar captures the pointer on its press,
/// so a motion past the bar still reaches the bar's drag — the pointer activity
/// report is that motion's — and `admit_scrub` admits no scrub off the bar. The
/// press's seek is the only seek the drag sends.
#[test]
fn a_drag_off_the_bar_seeks_only_at_the_press() {
    let mut fixture = built();
    fixture.set_playback(playing());
    let (x, y, width, height) = fixture.rect("[data-target=\"seekbar\"]");
    let centre_x = x + width / 2.0;
    let centre_y = y + height / 2.0;

    fixture.pointer(BlitzPointerKind::Down, centre_x, centre_y);
    fixture.poll_until_idle();
    fixture.pointer(BlitzPointerKind::Move, x + width + 40.0, centre_y);
    fixture.pointer(BlitzPointerKind::Up, x + width + 40.0, centre_y);
    fixture.poll_until_idle();

    let inputs = fixture.inputs();
    let seeks: Vec<f64> = inputs
        .iter()
        .filter_map(|input| match input {
            CoreInput::PointerAct(act) => match act.gesture {
                GuiPointerGesture::Seek(fraction) => Some(f64::from(fraction)),
                _ => None,
            },
            _ => None,
        })
        .collect();
    assert_eq!(seeks.len(), 1, "only the press seeks: {seeks:?}");
    assert!(
        (seeks[0] - 0.5).abs() < 1e-3,
        "the press seeks its column: {seeks:?}"
    );
    assert!(
        inputs
            .iter()
            .any(|input| matches!(input, CoreInput::PointerActivity)),
        "the captured motion past the bar reached the bar's drag"
    );
}
