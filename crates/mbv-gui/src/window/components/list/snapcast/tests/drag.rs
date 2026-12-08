//! The Snapcast screen's drag in a headless document (`gui-native-drag-and-drop`
//! design D16): the screen is an `Onto` drop target accepting only its own
//! `Reorder` drags, and a `Reorder` source whose rows carry the marked
//! Snapclients. The tests mount the view over a laid-out document with the
//! window's drag session provided, dispatch a real Blitz press on a row, and
//! drive the session's motion and release, so the drop they send is the one the
//! window resolves. No window opens, and no test sleeps.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc;

use blitz_dom::Document as _;
use blitz_traits::events::MouseEventButtons;
use blitz_traits::shell::{ColorScheme, Viewport};
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};
use mbv_client_core::SnapcastMoveTarget;

use crate::bridge::frame::list::GuiRowKey;
use crate::bridge::frame::snapcast::GuiSnapcastFrame;
use crate::bridge::intent::GuiRowAnchor;
use crate::core_thread::CoreInput;
use crate::gui_core::GuiSnapcastCommand;
use crate::window::channel::CoreLink;
use crate::window::clock::{Clock, FiredTimers, RecordingClock};
use crate::window::components::art_image::ArtEvents;
use crate::window::components::gesture::{DragGesture, DragPoint};
use crate::window::components::list::viewport::RowLayout;
use crate::window::components::list::{ListRow, SnapcastView};
use crate::window::components::list_drag::ListDragSession;
use crate::window::components::snapcast::{RowMenu, SnapcastControls, StreamPicker};
use crate::window::list_states::ListStates;
use crate::window::menu_anchor::MenuAnchor;
use crate::window::sections::SectionRef;
use crate::window::test_fixture::{PointerKind, attribute_values, pointer, poll_until_idle};

use super::super::view::snapcast_list_id;
use super::{frame, name_cell_point};

/// The handles the root hands back: the list states the viewport is measured
/// through, the window's drag session the test drives, and the commands the
/// screen's controls sent.
type Out = (
    Rc<RefCell<Option<ListStates>>>,
    Rc<RefCell<Option<ListDragSession>>>,
    Rc<RefCell<Vec<GuiSnapcastCommand>>>,
);

/// The root: the contexts the level reads, the window's drag gesture and
/// session provided as the window root provides them, and the level over the
/// fixture frame, with its commands recorded.
fn drag_root(props: (GuiSnapcastFrame, Out)) -> Element {
    let (frame, (states_out, session_out, commands)) = props;
    let states = use_hook(ListStates::new);
    provide_context(states.clone());
    states_out.borrow_mut().replace(states);
    let (sender, _receiver) = mpsc::channel::<CoreInput>();
    provide_context(CoreLink::new(sender));
    provide_context(use_hook(MenuAnchor::new));
    provide_context(use_hook(ArtEvents::new));
    provide_context(use_hook(FiredTimers::new));
    let clock: Arc<dyn Clock> = Arc::new(RecordingClock::new());
    provide_context(Arc::clone(&clock));
    let gesture = use_hook(DragGesture::new);
    provide_context(gesture);
    let session = use_hook(|| ListDragSession::new(Some(gesture), clock));
    provide_context(session.clone());
    session_out.borrow_mut().replace(session);
    let command = use_callback(move |command: GuiSnapcastCommand| {
        commands.borrow_mut().push(command);
    });
    let controls = SnapcastControls {
        command,
        picker: use_signal(|| None::<StreamPicker>),
        row_menu: use_signal(|| None::<RowMenu>),
        latency_draft: use_signal(|| None::<String>),
        marked: use_signal(Vec::<String>::new),
        rename: use_signal(|| None),
        track: use_signal(|| crate::window::components::snapcast::track_width(900.0)),
        narrow: use_signal(|| false),
    };
    let frame = use_hook(|| SectionRef::new(frame));
    rsx! {
        SnapcastView { frame, controls, library_column: 900.0 }
    }
}

/// The mounted screen over `frame`, with the window's drag session handed out:
/// the viewport measured, and the layout resolved twice so the scroller's box
/// and its rows settle.
struct DragScreen {
    doc: DioxusDocument,
    session: ListDragSession,
    commands: Rc<RefCell<Vec<GuiSnapcastCommand>>>,
}

/// Build the screen over `frame`.
fn drag_screen(frame: GuiSnapcastFrame) -> DragScreen {
    let states_out: Rc<RefCell<Option<ListStates>>> = Rc::new(RefCell::new(None));
    let session_out: Rc<RefCell<Option<ListDragSession>>> = Rc::new(RefCell::new(None));
    let commands: Rc<RefCell<Vec<GuiSnapcastCommand>>> = Rc::new(RefCell::new(Vec::new()));
    let mut doc = DioxusDocument::new(
        VirtualDom::new_with_props(
            drag_root,
            (
                frame,
                (
                    Rc::clone(&states_out),
                    Rc::clone(&session_out),
                    Rc::clone(&commands),
                ),
            ),
        ),
        DocumentConfig {
            viewport: Some(Viewport::new(1200, 900, 1.0, ColorScheme::Dark)),
            ..DocumentConfig::default()
        },
    );
    doc.initial_build();
    poll_until_idle(&mut doc);
    let states = states_out
        .borrow()
        .clone()
        .expect("the root built the list state");
    states.measure(
        &snapcast_list_id(),
        &[] as &[ListRow<GuiRowKey, ()>],
        &RowLayout::default(),
        None,
        900.0,
        900.0,
    );
    poll_until_idle(&mut doc);
    doc.inner.borrow_mut().resolve(0.0);
    poll_until_idle(&mut doc);
    doc.inner.borrow_mut().resolve(0.0);
    poll_until_idle(&mut doc);
    let session = session_out
        .borrow_mut()
        .take()
        .expect("the root handed the session over");
    DragScreen {
        doc,
        session,
        commands,
    }
}

impl DragScreen {
    /// The commands the screen's controls sent, in send order.
    fn commands(&self) -> Vec<GuiSnapcastCommand> {
        self.commands.borrow().clone()
    }

    /// The primary press at the centre of the row `row_selector` names.
    fn press_row(&mut self, row_selector: &str) {
        let (x, y) = name_cell_point(&self.doc, row_selector);
        self.doc
            .handle_ui_event(pointer(PointerKind::Down, x, y, MouseEventButtons::Primary));
        poll_until_idle(&mut self.doc);
    }

    /// A motion to the centre of the row `row_selector` names.
    fn move_to_row(&mut self, row_selector: &str) -> DragPoint {
        let (x, y) = name_cell_point(&self.doc, row_selector);
        let at = DragPoint { x, y };
        self.session.pointer_move(at);
        poll_until_idle(&mut self.doc);
        at
    }

    /// The release at `at`, run inside the document's runtime so the drop's
    /// callbacks run where the view built them.
    fn release(&mut self, at: DragPoint) {
        let session = self.session.clone();
        self.doc.vdom.in_runtime(move || {
            let mut session = session;
            session.pointer_up(at);
        });
        poll_until_idle(&mut self.doc);
    }
}

/// Contract (design D16): a press on a Snapclient row arms the window's drag
/// carrying that row, a motion over another group's Snapclient row resolves to
/// `Onto` that group — painting `data-drop-target` on the group's rows — and
/// the release sends one `MoveClients` into that group.
#[test]
fn a_drop_onto_another_groups_snapclient_row_moves_the_client_into_that_group() {
    let mut screen = drag_screen(frame());
    screen.press_row("[data-snapcast-id=\"kitchen\"]");
    assert!(
        screen.session.armed(),
        "the press arms the window's one drag"
    );
    assert_eq!(
        screen.session.carried(),
        Some(vec![GuiRowKey::new("client:kitchen")]),
        "the drag carries the pressed row"
    );

    let at = screen.move_to_row("[data-snapcast-id=\"desk\"]");
    assert_eq!(
        screen.session.hover().map(|hover| hover.anchor),
        Some(GuiRowAnchor::Onto(GuiRowKey::new("group:office"))),
        "the pointer over the Desk row names the Office group"
    );
    assert_eq!(
        attribute_values(&screen.doc, "data-drop-target").len(),
        1,
        "the hovered group's row paints data-drop-target"
    );

    screen.release(at);
    assert_eq!(
        screen.commands(),
        vec![GuiSnapcastCommand::MoveClients {
            ids: vec!["kitchen".to_owned()],
            target: SnapcastMoveTarget::Group("office".to_owned()),
        }],
        "the release moves the dragged Snapclient into the hovered group"
    );
}

/// Contract (design D16, spec `gui-snapcast-screen` *Snapclients move between
/// groups*): a drop on the source group's own row with one carried row is the
/// level's no-op — `drag_move` names no move — so it shows no hover and the
/// release sends nothing.
#[test]
fn a_drop_on_the_source_group_with_one_row_sends_nothing() {
    let mut screen = drag_screen(frame());
    screen.press_row("[data-snapcast-id=\"kitchen\"]");
    assert!(screen.session.armed(), "the press arms the drag");

    let at = screen.move_to_row("[data-snapcast-id=\"living\"]");
    assert_eq!(
        screen.session.hover(),
        None,
        "a drop back on the source group with one row is the no-op"
    );
    assert!(
        attribute_values(&screen.doc, "data-drop-target").is_empty(),
        "the no-op paints no drop target"
    );

    screen.release(at);
    assert_eq!(
        screen.commands(),
        Vec::new(),
        "the no-op release sends nothing"
    );
}

/// Contract (design D5, D16): a release over a row that takes no drop — a
/// stream row names no group — sends nothing, where the old driver moved to the
/// last anchor shown.
#[test]
fn a_release_over_no_group_sends_nothing() {
    let mut screen = drag_screen(frame());
    screen.press_row("[data-snapcast-id=\"kitchen\"]");
    assert!(screen.session.armed(), "the press arms the drag");

    let at = screen.move_to_row("[data-snapcast-stream-id=\"radio\"]");
    assert_eq!(
        screen.session.hover(),
        None,
        "a stream row names no group, so the pointer hovers no target"
    );

    screen.release(at);
    assert_eq!(
        screen.commands(),
        Vec::new(),
        "the release over no group sends nothing"
    );
}
