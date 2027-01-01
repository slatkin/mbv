//! LIBRARY LIST's drag source in a headless document (`gui-native-drag-and-drop`
//! design D3, task 7.2): the level arms the window's drag on a plain primary
//! press of a row that offers Enqueue, because the Library panel passes the
//! source flag to the list it paints. A row that offers no Enqueue arms none,
//! the Search results list — the same level without the panel's flag — arms
//! none, and a press the pointer never moves past the threshold stays the row's
//! own press.
//!
//! The tests mount the level over a laid-out document and dispatch real Blitz
//! pointer events, so the press they send is the press the window sees. No
//! window opens, nothing sleeps, and the acts land in a channel, never in a
//! core.

use crate::core_thread::test_input_channel;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use blitz_dom::Document as _;
use blitz_dom::UserAgentStylesheet;
use blitz_traits::events::MouseEventButtons;
use blitz_traits::shell::{ColorScheme, Viewport};
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};

use crate::bridge::frame::list::{
    GuiListFrame, GuiListHeaderFrame, GuiListHeadingFrame, GuiListId, GuiListRefreshFrame,
    GuiListRowFrame, GuiListShape, GuiRowActionId, GuiRowActionsFrame, GuiRowCellsFrame, GuiRowKey,
    GuiRowRole,
};
use crate::bridge::intent::GuiListAct;
use crate::core_thread::{CoreInput, CoreInputSender, TestInputReceiver};
use crate::window::channel::CoreLink;
use crate::window::clock::{Clock, RecordingClock};
use crate::window::components::gesture::DragGesture;
use crate::window::components::list::LibraryListView;
use crate::window::components::list_drag::ListDragSession;
use crate::window::input::f32_from_f64;
use crate::window::list_states::ListStates;
use crate::window::sections::SectionRef;
use crate::window::test_fixture::{PointerKind, pointer, poll_until_idle};

/// The album row's key: the row a drag carries.
const ALBUM: &str = "album";

/// The Shows Upcoming row's key: the row that offers no Enqueue.
const UPCOMING: &str = "upcoming";

/// The fixture's list instance.
fn list_id() -> GuiListId {
    GuiListId::new("library-drag")
}

/// One item row keyed `key`, offering `actions` on its hover.
fn item_row(key: &str, title: &str, actions: Vec<GuiRowActionId>) -> GuiListRowFrame {
    GuiListRowFrame {
        key: GuiRowKey::new(key),
        role: GuiRowRole::Leaf,
        depth: 0,
        cells: GuiRowCellsFrame {
            number: None,
            title: title.to_owned(),
            subtitle: None,
            facts: Vec::new(),
            trailing: None,
        },
        columns: Vec::new(),
        description: None,
        play: None,
        playing: false,
        span: None,
        art: None,
        expandable: false,
        date_added: None,
        hover_actions: GuiRowActionsFrame {
            actions,
            toggle: false,
        },
    }
}

/// The fixture's list: a Music album row, which offers Enqueue, and a Shows
/// Upcoming row, which offers Play alone.
fn frame() -> GuiListFrame {
    GuiListFrame {
        id: list_id(),
        shape: GuiListShape::Flat,
        selected: Some(GuiRowKey::new(ALBUM)),
        header: Box::new(GuiListHeaderFrame {
            heading: GuiListHeadingFrame::Title("Music".to_owned()),
            sort: None,
            layout: None,
            columns: Vec::new(),
            choices: Vec::new(),
            filter: None,
            refresh: GuiListRefreshFrame::None,
        }),
        rows: Arc::from([
            item_row(
                ALBUM,
                "Ancillary Justice",
                vec![GuiRowActionId::Play, GuiRowActionId::Enqueue],
            ),
            item_row(UPCOMING, "Aurora", vec![GuiRowActionId::Play]),
        ]),
        letters: None,
        notice: None,
        open_seed: None,
        reveal: None,
    }
}

/// The fixture CSS: the utilities the Library list lays out with, and the hover
/// controls' placement from `assets/app.css` shown at rest.
const FIXTURE_CSS: &str = concat!(
    ".flex { display: flex; }",
    ".flex-col { flex-direction: column; }",
    ".flex-1 { flex: 1 1 0%; }",
    ".flex-none { flex: none; }",
    ".min-h-0 { min-height: 0; }",
    ".min-w-0 { min-width: 0; }",
    ".items-center { align-items: center; }",
    ".justify-center { justify-content: center; }",
    ".shrink-0 { flex-shrink: 0; }",
    ".w-full { width: 100%; }",
    ".h-full { height: 100%; }",
    ".overflow-hidden { overflow: hidden; }",
    ".relative { position: relative; }",
    ".text-right { text-align: right; }",
    ".row-hover-host { position: relative; }",
    ".row-hover-actions { display: flex; position: absolute; top: 0; right: 0; bottom: 0; z-index: 1; align-items: center; }",
    "[data-row-action] { width: 24px; height: 24px; }",
    "button { padding: 0; border: 0; }",
);

/// The mounted list's props: the frame it paints, the panel's source flag, the
/// drag handles it hands back, and the core channel it sends through.
#[derive(Clone)]
struct ListProps {
    frame: GuiListFrame,
    drag: bool,
    handles: Rc<RefCell<Option<(DragGesture, ListDragSession)>>>,
    core: CoreInputSender,
}

/// The mounted list: the contexts a Library list reads — its list states, the
/// core link, the window's drag gesture and session — and the list itself.
fn list_app(props: ListProps) -> Element {
    let ListProps {
        frame,
        drag,
        handles,
        core,
    } = props;
    provide_context(use_hook(ListStates::new));
    let link = use_hook(move || CoreLink::new(core));
    provide_context(link);
    let gesture = use_hook(DragGesture::new);
    provide_context(gesture);
    let clock: Arc<dyn Clock> = Arc::new(RecordingClock::new());
    let session = use_hook(|| ListDragSession::new(Some(gesture), Arc::clone(&clock)));
    provide_context(session.clone());
    handles.borrow_mut().replace((gesture, session));
    rsx! {
        LibraryListView { section: SectionRef::new(frame), drag }
    }
}

/// A mounted Library list over a laid-out headless document, with the window's
/// drag handles it armed and the acts that reached the core.
struct PaintedList {
    doc: DioxusDocument,
    gesture: DragGesture,
    session: ListDragSession,
    core: TestInputReceiver,
}

/// The mounted list, laid out with its scroller measured.
fn painted_list(drag: bool) -> PaintedList {
    let handles = Rc::new(RefCell::new(None));
    let (core, received) = test_input_channel();
    let mut doc = DioxusDocument::new(
        VirtualDom::new_with_props(
            list_app,
            ListProps {
                frame: frame(),
                drag,
                handles: Rc::clone(&handles),
                core,
            },
        ),
        DocumentConfig {
            viewport: Some(Viewport::new(600, 600, 1.0, ColorScheme::Light)),
            ua_stylesheets: vec![
                UserAgentStylesheet::default_sheet(),
                UserAgentStylesheet::parse(FIXTURE_CSS),
            ],
            ..DocumentConfig::default()
        },
    );
    doc.initial_build();
    doc.inner.borrow_mut().resolve(0.0);
    poll_until_idle(&mut doc);
    doc.inner.borrow_mut().resolve(0.0);
    poll_until_idle(&mut doc);
    let (gesture, session) = handles
        .borrow_mut()
        .take()
        .expect("the list handed its drag handles over");
    PaintedList {
        doc,
        gesture,
        session,
        core: received,
    }
}

impl PaintedList {
    /// The node ids the selector names, in tree order.
    fn all(&self, selector: &str) -> Vec<blitz_dom::NodeId> {
        self.doc
            .inner()
            .query_selector_all(selector)
            .expect("the selector is valid")
            .into_iter()
            .collect()
    }

    /// The point at the centre of the node's box.
    fn centre(&self, node: blitz_dom::NodeId) -> (f32, f32) {
        let rect = self
            .doc
            .inner()
            .get_client_bounding_rect(node)
            .expect("the node is laid out");
        (
            f32_from_f64(rect.x + rect.width / 2.0),
            f32_from_f64(rect.y + rect.height / 2.0),
        )
    }

    /// The primary press at `x`/`y`.
    fn press(&mut self, x: f32, y: f32) {
        self.doc
            .handle_ui_event(pointer(PointerKind::Down, x, y, MouseEventButtons::Primary));
    }

    /// The release at `x`/`y`.
    fn release(&mut self, x: f32, y: f32) {
        self.doc
            .handle_ui_event(pointer(PointerKind::Up, x, y, MouseEventButtons::None));
    }

    /// Let the pending renders and effects land.
    fn settle(&mut self) {
        poll_until_idle(&mut self.doc);
    }

    /// The acts the list sent to the core, in order.
    fn sent(&self) -> Vec<GuiListAct> {
        self.core
            .try_iter()
            .filter_map(|input| match input {
                CoreInput::List(intent) => Some(intent.act),
                _ => None,
            })
            .collect()
    }
}

/// Contract (`gui-drag-and-drop`, "A Library or Workspace row that offers
/// Enqueue can be dragged"): a plain primary press on an album row the list
/// holds as its pick arms the window's drag, carrying that row — the drag box
/// keeps every row the list does not hold.
#[test]
fn an_album_row_arms_a_drag() {
    let mut list = painted_list(true);
    let rows = list.all("[data-list-row=\"leaf\"]");
    let (x, y) = list.centre(rows[0]);

    list.press(x, y);
    list.settle();

    assert!(
        list.session.armed() && list.gesture.armed(),
        "the press arms the window's one drag, and its gesture with it"
    );
    assert_eq!(
        list.session.carried(),
        Some(vec![GuiRowKey::new(ALBUM)]),
        "the drag carries the pressed album row"
    );
}

/// Contract (`gui-drag-and-drop`, "A row with no Enqueue does not drag"): a
/// press on a Shows Upcoming row, which offers Play alone, arms no drag.
#[test]
fn an_upcoming_row_that_offers_no_enqueue_arms_none() {
    let mut list = painted_list(true);
    let rows = list.all("[data-list-row=\"leaf\"]");
    let (x, y) = list.centre(rows[1]);

    list.press(x, y);
    list.settle();

    assert!(
        !list.session.armed(),
        "a row that offers no Enqueue arms no row move"
    );
    assert_eq!(list.session.carried(), None, "no drag carries any row");
}

/// Contract (design D3): only the Library panel's main list is a source, so the
/// Search results list — the same level without the panel's flag — arms none,
/// even on a row that offers Enqueue.
#[test]
fn the_search_results_list_arms_none() {
    let mut list = painted_list(false);
    let rows = list.all("[data-list-row=\"leaf\"]");
    let (x, y) = list.centre(rows[0]);

    list.press(x, y);
    list.settle();

    assert!(
        !list.session.armed(),
        "a list the panel made no source arms no row move"
    );
    assert_eq!(list.session.carried(), None, "no drag carries any row");
}

/// Contract (`gui-drag-and-drop`, "A click stays a click"): a press the pointer
/// never moves past the threshold stays the row's press, so the release's click
/// reaches the row and the drag takes it not.
#[test]
fn a_press_with_no_motion_stays_a_press() {
    let mut list = painted_list(true);
    let rows = list.all("[data-list-row=\"leaf\"]");
    let (x, y) = list.centre(rows[0]);

    list.press(x, y);
    list.release(x, y);
    list.settle();

    assert_eq!(
        list.sent(),
        vec![GuiListAct::Press(GuiRowKey::new(ALBUM))],
        "the row's own press is the whole click"
    );
    assert!(
        !list.gesture.took_release(),
        "the release of a press that started no drag is the row's click"
    );
}
