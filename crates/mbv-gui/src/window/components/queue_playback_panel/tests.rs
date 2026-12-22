//! Headless tests of the player stage's video (`add-gui-inline-video` design
//! D11, D12): the stage paints the route's frame in place of the still while the
//! window's video fact holds, and it rides the fact's own edge — a write of the
//! root's signal — so a run that starts or ends swaps the stage with no
//! unrelated re-render in between. The picture itself is design D9's: no test
//! starts an mpv core or opens a window.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

use blitz_dom::Document as _;
use blitz_dom::LocalName;
use blitz_traits::shell::{ColorScheme, Viewport};
use dioxus_native::prelude::*;

use dioxus_native::{DioxusDocument, DocumentConfig};
use mbv_client_core::{AttachedTargetKind, NowPlayingMediaKind};

use crate::art::GuiArtRef;
use crate::bridge::frame::playback::{
    GuiPlayerControls, GuiQueuePlayback, GuiTransportAvailability,
};
use crate::core_thread::CoreInput;
use crate::window::channel::CoreLink;
use crate::window::clock::{Clock, FiredTimers, RecordingClock};
use crate::window::components::art_image::ArtEvents;
use crate::window::components::gesture::DragGesture;
use crate::window::components::queue_playback_panel::QueuePlaybackPanel;
use crate::window::playhead::{Playhead, Times};
use crate::window::sections::Sections;
use crate::window::test_fixture::poll_until_idle;
use crate::window::video_route::{VideoRoute, VideoStage};

/// The video the fact reports: the test's whole fact, since only a run's core
/// reports a display size and the stage's swap reads the ratio alone.
const ASPECT: f32 = 16.0 / 9.0;

/// The times the fixture drives: a frozen monotonic clock, so the prediction
/// never moves and no test waits (design D10).
struct FrozenTimes;

impl Times for FrozenTimes {
    fn now_ms(&self) -> f64 {
        0.0
    }

    fn wall_now_ms(&self) -> i64 {
        0
    }
}

/// The video fact's two fixtures: whether the window provides the fact at all,
/// and whether it starts true, so a test can build either side of the edge.
#[derive(Clone, Copy)]
struct PanelProps {
    has_fact: bool,
    starts_with_video: bool,
}

/// The stores the root hands the test: the sections it paints from, the video
/// fact it provided, and the signal behind it.
type FixtureHandles = (Sections, Option<VideoStage>, Signal<Option<f32>>);

/// The fixture root's props: the facts it builds with, and the cell it hands its
/// stores back through.
#[derive(Clone)]
struct RootProps {
    props: PanelProps,
    handle: Rc<RefCell<Option<FixtureHandles>>>,
    core: Sender<CoreInput>,
}

/// The root: the contexts the panel reads, as the window's root provides them,
/// and the panel over a still.
fn panel_app(props: RootProps) -> Element {
    let RootProps {
        props,
        handle,
        core,
    } = props;
    let sections = use_hook(Sections::new);
    // The window's video fact (design D11): the root's signal, provided through
    // the store the window writes. A tree with no fact provides no store.
    let stage = use_hook(|| props.has_fact.then(VideoStage::default));
    let aspect: Signal<Option<f32>> = use_signal(move || props.starts_with_video.then_some(ASPECT));
    let provided = stage.clone();
    use_hook(move || {
        if let Some(stage) = provided.clone() {
            stage.provide(aspect);
        }
    });
    let mut painted = sections.clone();
    use_hook(move || painted.playback.set(playing()));
    provide_context(sections.clone());
    provide_context(CoreLink::new(core));
    // The window's route hosts the run (design D8): a tree with no run still
    // carries it, and the stage's widget reads it for the frame it paints.
    provide_context(VideoRoute::new());
    if let Some(stage) = stage.clone() {
        provide_context(stage);
    }
    let clock: Arc<dyn Clock> = Arc::new(RecordingClock::new());
    let times: Arc<dyn Times> = Arc::new(FrozenTimes);
    let playhead_clock = Arc::clone(&clock);
    provide_context(use_hook(move || Playhead::new(playhead_clock, times)));
    provide_context(use_hook(ArtEvents::new));
    provide_context(use_hook(FiredTimers::new));
    provide_context(use_hook(DragGesture::new));
    provide_context(Arc::clone(&clock));
    handle.borrow_mut().replace((sections, stage, aspect));
    rsx! {
        QueuePlaybackPanel {}
    }
}

/// The playing transport band's facts: a titled item over a still, with the
/// core's auto-hide preference off (task 9.2's case).
fn playing() -> GuiQueuePlayback {
    GuiQueuePlayback {
        host: String::new(),
        host_is_remote: false,
        attached_target: AttachedTargetKind::default(),
        shown: true,
        show_controls: true,
        now_playing_title: Some("Track title".to_owned()),
        now_playing_media: NowPlayingMediaKind::default(),
        parent_line: None,
        episode_badge: None,
        availability: GuiTransportAvailability {
            stop: true,
            next: true,
            previous: false,
        },
        status_indicators: None,
        artwork: Some(GuiArtRef::Image {
            src: "mbv-art://localhost/card/k".to_owned(),
        }),
        track_chips: None,
        target_choices: Vec::new(),
        controls: GuiPlayerControls {
            auto_hide: false,
            can_start: false,
        },
    }
}

/// One mounted panel over its document, and the stores a test writes through.
struct Fixture {
    doc: DioxusDocument,
    stage: Option<VideoStage>,
    _aspect: Signal<Option<f32>>,
    _sections: Sections,
    _core: Receiver<CoreInput>,
}

impl Fixture {
    /// Build the panel over a 640 × 900 viewport and resolve its layout, so the
    /// media box is the laid-out one.
    fn built(props: PanelProps) -> Self {
        let (core, receiver) = channel();
        let handle = Rc::new(RefCell::new(None));
        let mut doc = DioxusDocument::new(
            VirtualDom::new_with_props(
                panel_app,
                RootProps {
                    props,
                    handle: Rc::clone(&handle),
                    core,
                },
            ),
            DocumentConfig {
                viewport: Some(Viewport::new(640, 900, 1.0, ColorScheme::Light)),
                ..DocumentConfig::default()
            },
        );
        doc.initial_build();
        let (sections, stage, aspect) = handle
            .borrow_mut()
            .take()
            .expect("the root handed its stores over");
        let mut fixture = Self {
            doc,
            stage,
            _aspect: aspect,
            _sections: sections,
            _core: receiver,
        };
        fixture.lay_out();
        fixture
    }

    /// Write the video fact, as the window does when the route's worker reports
    /// a display size or the run's end (design D11), and let the write's
    /// re-render land.
    fn set_video(&mut self, aspect: Option<f32>) {
        let stage = self.stage.clone().expect("the fixture provides the fact");
        stage.set(&self.doc.vdom, aspect);
        self.lay_out();
    }

    /// Resolve the document's style and layout, as the renderer's frame would,
    /// and let the re-render land.
    fn lay_out(&mut self) {
        self.doc.inner.borrow_mut().resolve(0.0);
        poll_until_idle(&mut self.doc);
    }

    /// Whether the selector names a node in the painted tree.
    fn presents(&self, selector: &str) -> bool {
        matches!(self.doc.inner().query_selector(selector), Ok(Some(_)))
    }

    /// The attribute of the first node the selector names.
    fn attr_of(&self, selector: &str, attribute: LocalName) -> Option<String> {
        let dom = self.doc.inner();
        let id = dom
            .query_selector(selector)
            .expect("the selector is valid")?;
        dom.get_node(id)?.attr(attribute).map(str::to_owned)
    }
}

/// Contract (`add-gui-inline-video` design D11, D12, tasks 9.1 and 9.2): the
/// stage paints the route's frame in place of the still while the video fact
/// holds and marks `data-video` with it, and both swap back when the fact goes —
/// the run's end included — on that write alone.
#[test]
fn the_stage_swaps_to_the_run_frame_and_back_with_the_video_fact() {
    let mut fixture = Fixture::built(PanelProps {
        has_fact: true,
        starts_with_video: false,
    });
    assert!(fixture.presents("[data-target='visualSlot'] img"));
    assert!(!fixture.presents("[data-target='visualSlot'] object"));
    assert_eq!(
        fixture.attr_of("[data-target='visualSlot']", LocalName::from("data-video")),
        None
    );

    fixture.set_video(Some(ASPECT));

    assert!(
        fixture.presents("[data-target='visualSlot'] object"),
        "the fact's write painted no widget over the run's video"
    );
    assert!(
        !fixture.presents("[data-target='visualSlot'] img"),
        "the fact's write kept the still under the run's video"
    );
    assert_eq!(
        fixture.attr_of("[data-target='visualSlot']", LocalName::from("data-video")),
        Some(String::new()),
        "the stage carried no video attribute while it painted the run's video"
    );
    assert_eq!(
        fixture.attr_of(
            "[data-target='visualSlot']",
            LocalName::from("data-auto-hide")
        ),
        None,
        "the stage carried the auto-hide attribute with the preference off"
    );

    fixture.set_video(None);

    assert!(
        fixture.presents("[data-target='visualSlot'] img"),
        "the run's end painted no still back"
    );
    assert!(!fixture.presents("[data-target='visualSlot'] object"));
}

/// Contract (`add-gui-inline-video` design D11): a tree that carries no video
/// fact — the panel's own tests, and a window whose root has not built one —
/// paints the still, so the stage never requires the fact to mount.
#[test]
fn a_tree_without_the_video_fact_paints_the_still() {
    let fixture = Fixture::built(PanelProps {
        has_fact: false,
        starts_with_video: false,
    });

    assert!(fixture.presents("[data-target='visualSlot'] img"));
    assert!(!fixture.presents("[data-target='visualSlot'] object"));
    assert_eq!(
        fixture.attr_of("[data-target='visualSlot']", LocalName::from("data-video")),
        None
    );
}
