//! Headless tests of the player stage's video (`add-gui-inline-video` design
//! D11, D12): the media box paints the route's frame in place of the still
//! while the route's core has video, and the stage marks that fact so the
//! stylesheet can keep its layers out of the frame's way. The stage takes the
//! fact as a prop and the widget's route from the root scope, so a test needs
//! no mpv core, no window, and no GL context: the frames themselves are design
//! D9's, and the widget's paint is the window's manual check.

use std::sync::Arc;

use blitz_dom::Document as _;
use blitz_dom::LocalName;
use blitz_traits::shell::{ColorScheme, Viewport};
use dioxus_native::prelude::*;

use dioxus_native::{DioxusDocument, DocumentConfig};

use super::art_stage::{ArtStage, ControlRowHandles};
use crate::art::GuiArtRef;
use crate::bridge::frame::playback::GuiTransportAvailability;
use crate::window::clock::{Clock, FiredTimers, RecordingClock};
use crate::window::components::art_image::ArtEvents;
use crate::window::components::gesture::DragGesture;
use crate::window::playhead::{Playhead, Times};
use crate::window::test_fixture::poll_until_idle;
use crate::window::video_route::VideoRoute;

/// The stage's two facts a test picks: whether the route has video, and the
/// core's auto-hide preference.
#[derive(Clone, Copy)]
struct StageProps {
    /// Whether the window's video route has video (design D11).
    video: bool,
    /// Whether the core-owned auto-hide preference is on (design D5).
    auto_hide: bool,
}

/// The times the fixture drives: a frozen monotonic clock, so the prediction
/// never moves and no test waits (D10).
struct FrozenTimes;

impl Times for FrozenTimes {
    fn now_ms(&self) -> f64 {
        0.0
    }

    fn wall_now_ms(&self) -> i64 {
        0
    }
}

/// The root: the contexts the stage reads, and the stage over a still.
///
/// The route is provided only while the stage paints video, as the window
/// provides it from its root and a run's core reports the display size (design
/// D8, D11): a stage with no video paints the still, exactly as the window
/// before a run does.
fn stage_app(props: StageProps) -> Element {
    let StageProps { video, auto_hide } = props;
    if video {
        provide_context(VideoRoute::with_video(1920, 1080));
    }
    let clock: Arc<dyn Clock> = Arc::new(RecordingClock::new());
    let times: Arc<dyn Times> = Arc::new(FrozenTimes);
    let playhead_clock = Arc::clone(&clock);
    provide_context(use_hook(move || Playhead::new(playhead_clock, times)));
    provide_context(use_hook(ArtEvents::new));
    provide_context(use_hook(FiredTimers::new));
    provide_context(use_hook(DragGesture::new));
    provide_context(Arc::clone(&clock));
    rsx! {
        ArtStage {
            art: GuiArtRef::Image {
                src: "mbv-art://localhost/card/k".to_owned(),
            },
            episode_badge: None,
            chips: None,
            overlay: None,
            paused: false,
            availability: GuiTransportAvailability {
                stop: true,
                next: true,
                previous: false,
            },
            auto_hide,
            video,
            scale: 1.0,
            stage_resize: EventHandler::new(|_: Event<ResizeData>| {}),
            rows: ControlRowHandles::default(),
        }
    }
}

/// One mounted stage over its document.
struct Fixture {
    doc: DioxusDocument,
}

impl Fixture {
    /// Build the stage over a 640 × 900 viewport and resolve its layout, so the
    /// widget's box is the laid-out one.
    fn built(props: StageProps) -> Self {
        let mut doc = DioxusDocument::new(
            VirtualDom::new_with_props(stage_app, props),
            DocumentConfig {
                viewport: Some(Viewport::new(640, 900, 1.0, ColorScheme::Light)),
                ..DocumentConfig::default()
            },
        );
        doc.initial_build();
        doc.inner.borrow_mut().resolve(0.0);
        poll_until_idle(&mut doc);
        Self { doc }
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

/// Contract (`add-gui-inline-video` design D11, task 9.1): the media box paints
/// the route's frame widget while the route's core has video, and the still
/// while it does not, so a run shows its video in the stage and the stage it is
/// not in keeps its artwork.
#[test]
fn the_media_box_paints_the_route_frame_while_the_route_has_video() {
    let playing_video = Fixture::built(StageProps {
        video: true,
        auto_hide: true,
    });

    assert!(
        playing_video.presents("[data-target='visualSlot'] object"),
        "the media box painted no widget over a run's video"
    );
    assert!(
        !playing_video.presents("[data-target='visualSlot'] img"),
        "the media box kept the still under a run's video"
    );

    let still = Fixture::built(StageProps {
        video: false,
        auto_hide: true,
    });

    assert!(
        still.presents("[data-target='visualSlot'] img"),
        "the media box painted no still while the route had no video"
    );
    assert!(
        !still.presents("[data-target='visualSlot'] object"),
        "the media box painted a widget while the route had no video"
    );
}

/// Contract (`add-gui-inline-video` design D12, task 9.2): the stage carries
/// `data-video` only while it paints a run's video, never `"false"`, because
/// the stylesheet's selectors test presence — and it carries it whatever the
/// core's auto-hide preference is, since the video's own rules name it.
#[test]
fn the_stage_marks_its_video_only_while_it_paints_one() {
    let no_auto_hide = Fixture::built(StageProps {
        video: true,
        auto_hide: false,
    });

    assert_eq!(
        no_auto_hide.attr_of("[data-target='visualSlot']", LocalName::from("data-video")),
        Some(String::new()),
        "the stage carried no video attribute while it painted a run's video"
    );
    assert_eq!(
        no_auto_hide.attr_of(
            "[data-target='visualSlot']",
            LocalName::from("data-auto-hide")
        ),
        None,
        "the stage carried the auto-hide attribute with the preference off"
    );

    let still = Fixture::built(StageProps {
        video: false,
        auto_hide: false,
    });

    assert_eq!(
        still.attr_of("[data-target='visualSlot']", LocalName::from("data-video")),
        None,
        "the stage carried the video attribute while it painted a still"
    );
}
