//! The drag preview layer's painted structure (`gui-native-drag-and-drop`
//! task 6.5, design D8): a started drag paints one card carrying the pressed
//! row's title, its subtitle, and the count of the rows it carries beyond it, at
//! the pointer minus the grab offset; a press that never started a drag paints
//! no card at all. The clamp of the grab offset is the pure function's own
//! contract, so its cases are a table. No test opens a window, sleeps, or
//! reaches the core.

use std::rc::Rc;
use std::sync::Arc;

use blitz_dom::Document as _;
use blitz_traits::shell::{ColorScheme, Viewport};
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};
use rstest::rstest;

use super::{CARD_HEIGHT_PX, DragPreviewLayer, origin};
use crate::art::{GuiArtRef, art_url};
use crate::bridge::frame::list::{GuiListId, GuiRowKey, GuiRowMediaKind, GuiRowThumbFrame};
use crate::bridge::intent::GuiListDrop;
use crate::window::clock::{Clock, FiredTimers, RecordingClock};
use crate::window::components::art_image::ArtEvents;
use crate::window::components::gesture::{DragGesture, DragPoint};
use crate::window::components::list_drag::{DragKind, DragPreview, DragSource, ListDragSession};
use crate::window::test_fixture::{marked_texts, marked_values, poll_until_idle};

/// The press point, in the window's logical points.
const PRESS: DragPoint = DragPoint { x: 300.0, y: 200.0 };

/// The motion past the threshold, which starts the drag and moves the card.
const MOVED: DragPoint = DragPoint { x: 320.0, y: 210.0 };

/// The offset the fixture's drag grabbed the pressed row at.
const GRAB: DragPoint = DragPoint { x: 40.0, y: 24.0 };

/// The card's top-left corner the fixture's pointer and grab name.
const CORNER: DragPoint = DragPoint {
    x: MOVED.x - GRAB.x,
    y: MOVED.y - GRAB.y,
};

/// The pressed row's title.
const TITLE: &str = "Ancillary Justice";

/// The pressed row's kind.
const SUBTITLE: &str = "Video";

/// What the fixture's session holds: no drag at all, a press the pointer never
/// moved past the threshold, and a drag the motion started (design D8).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Fixture {
    None,
    Armed,
    Started,
}

/// The root's props: the drag the fixture arms.
#[derive(Clone, Copy)]
struct HostProps {
    fixture: Fixture,
}

/// The root: the contexts the card reads, and the window's gesture and session
/// in its own scope, which is where a source level's arm and its callbacks find
/// the runtime. It arms the fixture's payload at the press, and a started fixture
/// also drives the motion past the threshold, as a row's press and the root's
/// `onpointermove` do.
fn host(props: HostProps) -> Element {
    let HostProps { fixture } = props;
    let events = use_hook(ArtEvents::new);
    let fired = use_hook(FiredTimers::new);
    let clock: Arc<dyn Clock> = Arc::new(RecordingClock::new());
    provide_context(events);
    provide_context(fired);
    provide_context(Arc::clone(&clock));
    let session = use_hook(move || {
        let mut gesture = DragGesture::new();
        let mut session = ListDragSession::new(Some(gesture), clock);
        if fixture != Fixture::None {
            session.arm(PRESS, source());
        }
        if fixture == Fixture::Started {
            gesture.pointer_move(MOVED);
        }
        session
    });
    provide_context(session);
    rsx! {
        DragPreviewLayer {}
    }
}

/// The fixture's document, after its first build settled.
fn built(fixture: Fixture) -> DioxusDocument {
    let config = DocumentConfig {
        viewport: Some(Viewport::new(1200, 900, 1.0, ColorScheme::Dark)),
        ..DocumentConfig::default()
    };
    let mut doc = DioxusDocument::new(
        VirtualDom::new_with_props(host, HostProps { fixture }),
        config,
    );
    doc.initial_build();
    poll_until_idle(&mut doc);
    doc
}

/// The card the fixture's drag shows: one video row's art, its title and kind,
/// and the two further rows it carries.
fn preview() -> DragPreview {
    DragPreview {
        art: Some(GuiRowThumbFrame::Image {
            art: GuiArtRef::Image {
                src: art_url("card/low-resolution"),
            },
            square: false,
            media: GuiRowMediaKind::Video,
        }),
        title: TITLE.to_owned(),
        subtitle: Some(SUBTITLE.to_owned()),
        more: 2,
    }
}

/// The payload a Library row's press arms (design D3): the row it carries, what
/// the drag means, the card it shows, and the offset it was grabbed at.
fn source() -> DragSource {
    DragSource::new(
        GuiListId::new("library-list"),
        vec![GuiRowKey::new("a-1")],
        DragKind::Enqueue,
        preview(),
        GRAB,
        Rc::new(|_: GuiListDrop| {}),
    )
}

/// The number of painted nodes `selector` matches.
fn count(doc: &DioxusDocument, selector: &str) -> usize {
    doc.inner()
        .query_selector_all(selector)
        .unwrap_or_default()
        .len()
}

/// Contract (task 6.5; design D8): a started drag paints one card at the pointer
/// minus the grab offset, carrying the pressed row's title, its kind, and the
/// count of the rows it carries beyond that row.
#[test]
fn a_started_drag_paints_one_card_with_the_title_the_subtitle_and_the_count() {
    let doc = built(Fixture::Started);

    assert_eq!(
        count(&doc, "[data-drag-preview]"),
        1,
        "the started drag did not paint exactly one card"
    );
    assert_eq!(
        marked_texts(&doc, "data-drag-preview-title"),
        vec![TITLE.to_owned()],
        "the card did not paint the pressed row's title"
    );
    assert_eq!(
        marked_texts(&doc, "data-drag-preview-subtitle"),
        vec![SUBTITLE.to_owned()],
        "the card did not paint the pressed row's subtitle"
    );
    assert_eq!(
        marked_texts(&doc, "data-drag-preview-more"),
        vec!["+2".to_owned()],
        "the card did not paint the two further rows it carries"
    );
    let style = marked_values(&doc, "data-drag-preview", "style");
    // The `position` belongs to the assertion: without it the card is `static`,
    // so its insets are ignored and it paints at the window's top-left instead
    // of under the pointer (the review's blocking finding on 27f15a3ec).
    let corner = format!(
        "position: absolute; left: {}px; top: {}px;",
        CORNER.x, CORNER.y
    );
    assert!(
        style
            .first()
            .is_some_and(|style| style.starts_with(&corner)),
        "the card is not at the pointer minus the grab: {style:?}"
    );
}

/// Contract (task 6.5; design D8): a drag that has not started paints no card —
/// a press the pointer never moved past the threshold is still a click — and a
/// window with no drag paints none either.
#[test]
fn no_started_drag_paints_no_card() {
    let armed = built(Fixture::Armed);
    assert_eq!(
        count(&armed, "[data-drag-preview]"),
        0,
        "a press that never crossed the threshold painted a card"
    );
    let idle = built(Fixture::None);
    assert_eq!(
        count(&idle, "[data-drag-preview]"),
        0,
        "a window with no drag painted a card"
    );
}

/// Contract (design D8): the grab offset is held inside the card's own bounds —
/// `grab.x` in `[8, 232]` and `grab.y` in the card's height — so a press far from
/// a wide row's leading edge leaves the card under the pointer.
#[rstest]
#[case::inside(PRESS, GRAB, DragPoint { x: PRESS.x - GRAB.x, y: PRESS.y - GRAB.y })]
#[case::grab_left_of_the_card(PRESS, DragPoint { x: 0.0, y: 24.0 }, DragPoint { x: PRESS.x - 8.0, y: PRESS.y - GRAB.y })]
#[case::grab_right_of_the_card(PRESS, DragPoint { x: 300.0, y: 24.0 }, DragPoint { x: PRESS.x - 232.0, y: PRESS.y - GRAB.y })]
#[case::grab_below_the_card(PRESS, DragPoint { x: 40.0, y: 84.0 }, DragPoint { x: PRESS.x - GRAB.x, y: PRESS.y - CARD_HEIGHT_PX })]
fn the_grab_offset_is_held_inside_the_card(
    #[case] pointer: DragPoint,
    #[case] grab: DragPoint,
    #[case] expected: DragPoint,
) {
    assert_eq!(origin(pointer, grab), expected);
}
