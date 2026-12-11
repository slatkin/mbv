//! Headless tests of WORKSPACE's contract (`gui-component-architecture` design
//! D3, D4, D7): the table's data rows act as data rows — a press sends `Press`
//! for the row's identity, and a double-click sends `Activate` — while the
//! roles that paint no control take no press. The column grid, the playing
//! bars, and the zebra stripe are the stylesheet's and the painter's work, so
//! no test here paints a row, opens a window, or waits.
//!
//! The table is also an `Enqueue` drag source (`gui-native-drag-and-drop` design
//! D3, task 7.3): those tests mount the level over a laid-out document and
//! dispatch real Blitz pointer events, so the press they send is the press the
//! window sees. No window opens, nothing sleeps, and the acts land in a
//! channel, never in a core.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc;

use blitz_dom::Document as _;
use blitz_dom::UserAgentStylesheet;
use blitz_traits::events::MouseEventButtons;
use blitz_traits::shell::{ColorScheme, Viewport};
use dioxus_native::prelude::dioxus_html::geometry::{
    ClientPoint, ElementPoint, PagePoint, ScreenPoint,
};
use dioxus_native::prelude::dioxus_html::input_data::{
    MouseButton, MouseButtonSet, decode_mouse_button_set,
};
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};
use rstest::rstest;

use super::fit::WorkspaceFit;
use super::sections::fold_sections;
use super::source::WorkspaceCells;
use crate::bridge::frame::list::{
    GuiHomeRowStateFrame, GuiListFrame, GuiListHeaderFrame, GuiListHeadingFrame, GuiListId,
    GuiListRefreshFrame, GuiListRowFrame, GuiListShape, GuiRowActionId, GuiRowActionsFrame,
    GuiRowCellsFrame, GuiRowKey, GuiRowRole,
};
use crate::bridge::intent::{GuiListAct, GuiListIntent};
use crate::window::clock::{Clock, FiredTimers, RecordingClock};
use crate::window::components::art_image::ArtEvents;
use crate::window::components::gesture::DragGesture;
use crate::window::components::list::host::RowHandlers;
use crate::window::components::list::workspace::WorkspaceLook;
use crate::window::components::list::{
    ListRow, ListSink, RowState, WorkspaceView, role_takes_press,
};
use crate::window::components::list_drag::ListDragSession;
use crate::window::input::f32_from_f64;
use crate::window::list_states::ListStates;
use crate::window::swatch::swatch_var;
use crate::window::test_fixture::{PointerKind, pointer, poll_until_idle};
use crate::window::theme::canvas_var;

/// The list the fixture paints.
const LIST: &str = "workspace-list";

/// The data row the fixture presses.
const ROW: &str = "episode";

/// The table's track row: the row that offers Enqueue.
const TRACK: &str = "track";

/// The Audiobooks chapter row: the row that offers Play alone.
const CHAPTER: &str = "chapter";

/// The album label the body paints above its rows.
const LABEL: &str = "label";

/// The album whose section the Tracklist fixture's press opens and closes.
const ALBUM: &str = "Ancillary Justice";

/// The colour fixture's second album: it paints the next swatch.
const NEXT_ALBUM: &str = "Ancillary Mercy";

/// The list instance the fixture's table names.
fn list_id() -> GuiListId {
    GuiListId::new(LIST)
}

/// The data row's key.
fn key() -> GuiRowKey {
    GuiRowKey::new(ROW)
}

/// A bare mouse press: the table's press reads only the click's modifiers, so
/// the point stands at its zero and the press names the primary button.
struct Press;

impl InteractionLocation for Press {
    fn client_coordinates(&self) -> ClientPoint {
        ClientPoint::new(0.0, 0.0)
    }

    fn screen_coordinates(&self) -> ScreenPoint {
        ScreenPoint::new(0.0, 0.0)
    }

    fn page_coordinates(&self) -> PagePoint {
        PagePoint::new(0.0, 0.0)
    }
}

impl InteractionElementOffset for Press {
    fn element_coordinates(&self) -> ElementPoint {
        ElementPoint::new(0.0, 0.0)
    }
}

impl ModifiersInteraction for Press {
    fn modifiers(&self) -> Modifiers {
        Modifiers::default()
    }
}

impl PointerInteraction for Press {
    fn trigger_button(&self) -> Option<MouseButton> {
        Some(MouseButton::Primary)
    }

    fn held_buttons(&self) -> MouseButtonSet {
        decode_mouse_button_set(0)
    }
}

impl HasMouseData for Press {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

/// A press with no modifier held, as a bare click hands one to the row.
fn press() -> MouseEvent {
    MouseEvent::new(Rc::new(MouseData::new(Press)), true)
}

/// One body row keyed `key`, of `role`, titled `title`, offering `actions` on
/// its hover.
fn table_row(
    key: &str,
    role: GuiRowRole,
    title: &str,
    actions: Vec<GuiRowActionId>,
) -> GuiListRowFrame {
    GuiListRowFrame {
        key: GuiRowKey::new(key),
        role,
        depth: 0,
        cells: GuiRowCellsFrame {
            number: Some("1".to_owned()),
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
        hover_actions: GuiRowActionsFrame {
            actions,
            toggle: false,
        },
    }
}

/// The table's data row: one leaf of the body's table.
fn data_row() -> ListRow<GuiRowKey, WorkspaceCells> {
    ListRow::from_frame(
        table_row(ROW, GuiRowRole::Leaf, "Pilot", Vec::new()),
        WorkspaceCells::new(WorkspaceFit::Whole, WorkspaceLook::Table, None),
    )
}

/// A row the playhead is on: the row's play state and its playing fact, as the
/// frame carries them on a now-playing track.
fn playing_row(key: &str, role: GuiRowRole, title: &str) -> GuiListRowFrame {
    GuiListRowFrame {
        play: Some(GuiHomeRowStateFrame::Active { progress: None }),
        playing: true,
        ..table_row(key, role, title, Vec::new())
    }
}

/// The fixture's playing body: the one track row the playhead is on.
fn playing_body() -> GuiListFrame {
    GuiListFrame {
        rows: Arc::from([playing_row(TRACK, GuiRowRole::Leaf, "Pilot")]),
        ..body()
    }
}

/// The body's header: the frame's title line, which neither fixture's tests
/// read.
fn body_header() -> Box<GuiListHeaderFrame> {
    Box::new(GuiListHeaderFrame {
        heading: GuiListHeadingFrame::Title("Ancillary Justice".to_owned()),
        sort: None,
        layout: None,
        columns: Vec::new(),
        choices: Vec::new(),
        filter: None,
        refresh: GuiListRefreshFrame::None,
    })
}

/// The fixture's body: an album label, then a track row — which offers Enqueue
/// — and then an Audiobooks chapter row, which offers Play alone.
fn body() -> GuiListFrame {
    GuiListFrame {
        id: list_id(),
        shape: GuiListShape::Flat,
        selected: Some(GuiRowKey::new(TRACK)),
        header: body_header(),
        rows: Arc::from([
            table_row(LABEL, GuiRowRole::Heading, "Chapter One", Vec::new()),
            table_row(
                TRACK,
                GuiRowRole::Leaf,
                "Pilot",
                vec![GuiRowActionId::Play, GuiRowActionId::Enqueue],
            ),
            table_row(
                CHAPTER,
                GuiRowRole::Leaf,
                "The Fall",
                vec![GuiRowActionId::Play],
            ),
        ]),
        letters: None,
        notice: None,
        open_seed: None,
    }
}

/// A Tracklist body: `albums` in the body's order, each an album header over its
/// one track. The tracks arrive with their headings, so the body's default
/// section is decidable on the first frame.
fn tracklist_body(albums: &[(&str, Option<&str>)]) -> GuiListFrame {
    let mut rows = Vec::new();
    for (album, year) in albums {
        let mut heading = album_heading(album);
        heading.cells.subtitle = year.map(str::to_owned);
        rows.push(heading);
        rows.push(table_row(
            &format!("{album} track"),
            GuiRowRole::Leaf,
            "Track",
            vec![GuiRowActionId::Play, GuiRowActionId::Enqueue],
        ));
    }
    GuiListFrame {
        rows: Arc::from(rows),
        ..body()
    }
}

/// The row's three acts, sent to the test's channel.
fn row_handlers(tx: &mpsc::Sender<GuiListIntent>) -> RowHandlers {
    let tx = tx.clone();
    let sink = ListSink::new(
        list_id(),
        Callback::new(move |intent: GuiListIntent| {
            tx.send(intent).expect("the test's channel is alive");
        }),
        Callback::new(|key: GuiRowKey| key),
    );
    RowHandlers::new(&data_row(), RowState::default(), &sink.sender())
}

/// The one intent the row sent, if any.
fn sent(rx: &mpsc::Receiver<GuiListIntent>) -> Option<GuiListIntent> {
    rx.try_recv().ok()
}

/// Contract (task 13.32): a heading row and a spacer take no press, so the
/// table's section headings are not press targets; a data row takes one.
#[rstest]
#[case::heading(GuiRowRole::Heading, false)]
#[case::spacer(GuiRowRole::Spacer, false)]
#[case::field(GuiRowRole::Field, false)]
#[case::data(GuiRowRole::Leaf, true)]
fn the_row_role_decides_whether_a_row_takes_a_press(
    #[case] role: GuiRowRole,
    #[case] takes_press: bool,
) {
    assert_eq!(role_takes_press(role), takes_press);
}

/// Contract (task 2.8): the table drops the resume run first and the duration
/// next, so a narrow Hero pane keeps the number and the title (design D12).
#[rstest]
#[case::wide(320.0, WorkspaceFit::Whole)]
#[case::middle(228.0, WorkspaceFit::NoRun)]
#[case::narrow(180.0, WorkspaceFit::TitleOnly)]
fn the_measured_width_decides_which_columns_the_table_paints(
    #[case] width: f32,
    #[case] fit: WorkspaceFit,
) {
    assert_eq!(WorkspaceFit::of(width), fit);
}

/// An album header: an expandable heading row titled `title`, keyed by it.
fn album_heading(title: &str) -> GuiListRowFrame {
    GuiListRowFrame {
        expandable: true,
        ..table_row(title, GuiRowRole::Heading, title, Vec::new())
    }
}

/// Contract (change `artist-page-album-sections` design D5): a closed section
/// paints its heading and none of its tracks; the open section paints both.
#[rstest]
#[case::the_first_section(
    Some("Ancillary Justice"),
    vec!["Ancillary Justice", "track-a1", "track-a2", "Ancillary Mercy"]
)]
#[case::the_second_section(
    Some("Ancillary Mercy"),
    vec!["Ancillary Justice", "Ancillary Mercy", "track-b1"]
)]
#[case::every_section_closed(None, vec!["Ancillary Justice", "Ancillary Mercy"])]
fn a_closed_section_paints_its_heading_and_none_of_its_tracks(
    #[case] open: Option<&str>,
    #[case] painted: Vec<&str>,
) {
    let rows = vec![
        album_heading("Ancillary Justice"),
        table_row("track-a1", GuiRowRole::Leaf, "Pilot", Vec::new()),
        table_row("track-a2", GuiRowRole::Leaf, "Second", Vec::new()),
        album_heading("Ancillary Mercy"),
        table_row("track-b1", GuiRowRole::Leaf, "Third", Vec::new()),
    ];

    let folded = fold_sections(&rows, open.map(GuiRowKey::new).as_ref());

    assert_eq!(
        folded.iter().map(|row| row.key.clone()).collect::<Vec<_>>(),
        painted
            .iter()
            .map(|key| GuiRowKey::new(*key))
            .collect::<Vec<_>>(),
        "the fold painted the wrong rows"
    );
}

/// Contract (task 13.32): a press on a data row sends `Press` for that row's
/// identity, so the core picks the row the user pressed.
#[test]
fn a_press_on_a_data_row_sends_press_for_its_row() {
    let (tx, rx) = mpsc::channel();
    let mut vdom = VirtualDom::new_with_props(
        |tx: mpsc::Sender<GuiListIntent>| {
            let handlers = row_handlers(&tx);
            handlers.press.call(press());
            rsx! {}
        },
        tx,
    );
    vdom.rebuild_in_place();

    assert_eq!(
        sent(&rx),
        Some(GuiListIntent::new(list_id(), GuiListAct::Press(key()))),
        "the press sent the wrong act"
    );
}

/// Contract (task 13.32): a double-click on a data row sends `Activate` for
/// that row, so the core runs the row's own destination behaviour.
#[test]
fn a_double_click_on_a_data_row_activates_it() {
    let (tx, rx) = mpsc::channel();
    let mut vdom = VirtualDom::new_with_props(
        |tx: mpsc::Sender<GuiListIntent>| {
            let handlers = row_handlers(&tx);
            handlers.double.call(());
            rsx! {}
        },
        tx,
    );
    vdom.rebuild_in_place();

    assert_eq!(
        sent(&rx),
        Some(GuiListIntent::new(list_id(), GuiListAct::Activate(key()))),
        "the double-click sent the wrong act"
    );
}

/// The fixture CSS: the utilities the table lays out with, so a press lands on
/// the row's own box.
const FIXTURE_CSS: &str = concat!(
    ".flex { display: flex; }",
    ".flex-col { flex-direction: column; }",
    ".flex-1 { flex: 1 1 0%; }",
    ".flex-none { flex: none; }",
    ".grid { display: grid; }",
    ".min-h-0 { min-height: 0; }",
    ".min-w-0 { min-width: 0; }",
    ".items-center { align-items: center; }",
    ".justify-center { justify-content: center; }",
    ".justify-end { justify-content: flex-end; }",
    ".shrink-0 { flex-shrink: 0; }",
    ".w-full { width: 100%; }",
    ".h-full { height: 100%; }",
    ".overflow-hidden { overflow: hidden; }",
    ".relative { position: relative; }",
    ".absolute { position: absolute; }",
    ".text-right { text-align: right; }",
    ".row-hover-host { position: relative; }",
    ".row-hover-actions { display: flex; position: absolute; top: 0; right: 0; bottom: 0; z-index: 1; align-items: center; }",
    "[data-row-action] { width: 24px; height: 24px; }",
    "button { padding: 0; border: 0; }",
);

/// The mounted table's props: the body frame it paints, its look, and the drag
/// handles, the section state, and the acts it hands back.
#[derive(Clone)]
struct TableProps {
    frame: GuiListFrame,
    look: WorkspaceLook,
    handles: Rc<RefCell<Option<(DragGesture, ListDragSession)>>>,
    sections: Rc<RefCell<Option<ListStates>>>,
    sent: Rc<RefCell<Vec<GuiListIntent>>>,
}

/// The mounted table: the contexts a Workspace table reads — its list states
/// and the window's drag gesture and session — and the level itself.
fn table_app(props: TableProps) -> Element {
    let TableProps {
        frame,
        look,
        handles,
        sections,
        sent,
    } = props;
    let states = use_hook(ListStates::new);
    provide_context(states.clone());
    // A season's block paints its image through the shared art painter.
    provide_context(use_hook(ArtEvents::new));
    provide_context(use_hook(FiredTimers::new));
    sections.borrow_mut().replace(states);
    let gesture = use_hook(DragGesture::new);
    provide_context(gesture);
    let clock: Arc<dyn Clock> = Arc::new(RecordingClock::new());
    provide_context(Arc::clone(&clock));
    let session = use_hook(|| ListDragSession::new(Some(gesture), Arc::clone(&clock)));
    provide_context(session.clone());
    handles.borrow_mut().replace((gesture, session));
    let send = use_callback(move |intent: GuiListIntent| sent.borrow_mut().push(intent));
    rsx! {
        WorkspaceView { frame, send, look }
    }
}

/// A mounted Workspace table over a laid-out headless document, with the
/// window's drag handles, its list states, and the acts it sent.
struct PaintedTable {
    doc: DioxusDocument,
    gesture: DragGesture,
    session: ListDragSession,
    sections: ListStates,
    sent: Rc<RefCell<Vec<GuiListIntent>>>,
}

/// The mounted table, laid out with its scroller measured.
fn painted_table(frame: GuiListFrame, look: WorkspaceLook) -> PaintedTable {
    let handles = Rc::new(RefCell::new(None));
    let sections = Rc::new(RefCell::new(None));
    let sent = Rc::new(RefCell::new(Vec::new()));
    let mut doc = DioxusDocument::new(
        VirtualDom::new_with_props(
            table_app,
            TableProps {
                frame,
                look,
                handles: Rc::clone(&handles),
                sections: Rc::clone(&sections),
                sent: Rc::clone(&sent),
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
        .expect("the table handed its drag handles over");
    let sections = sections
        .borrow_mut()
        .take()
        .expect("the table handed its list states over");
    PaintedTable {
        doc,
        gesture,
        session,
        sections,
        sent,
    }
}

impl PaintedTable {
    /// The node ids the selector names, in tree order.
    fn all(&self, selector: &str) -> Vec<blitz_dom::NodeId> {
        self.doc
            .inner()
            .query_selector_all(selector)
            .expect("the selector is valid")
            .into_iter()
            .collect()
    }

    /// The point at the centre of the `index`th row the selector names.
    fn centre(&self, selector: &str, index: usize) -> (f32, f32) {
        let node = self.all(selector)[index];
        let rect = self
            .doc
            .inner()
            .get_client_bounding_rect(node)
            .expect("the row is laid out");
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

    /// One press and release at `x`/`y`, as the shell delivers a click.
    fn click(&mut self, (x, y): (f32, f32)) {
        self.doc
            .handle_ui_event(pointer(PointerKind::Move, x, y, MouseEventButtons::None));
        self.press(x, y);
        self.doc
            .handle_ui_event(pointer(PointerKind::Up, x, y, MouseEventButtons::None));
    }

    /// Let the pending renders and effects land.
    fn settle(&mut self) {
        poll_until_idle(&mut self.doc);
    }
}

/// The `attribute` values of the nodes `selector` matches, in paint order.
fn values(table: &PaintedTable, selector: &str, attribute: &str) -> Vec<String> {
    let nodes = table.all(selector);
    let dom = table.doc.inner();
    nodes
        .into_iter()
        .filter_map(|id| dom.get_node(id))
        .filter_map(|node| node.attr(attribute.into()).map(str::to_owned))
        .collect()
}

/// Whether `intent` is one of the acts a row's own press, double-click, menu, or
/// hover control sends about `key`.
fn names_the_row(intent: &GuiListIntent, key: &GuiRowKey) -> bool {
    match &intent.act {
        GuiListAct::Press(pressed)
        | GuiListAct::Activate(pressed)
        | GuiListAct::Menu(pressed)
        | GuiListAct::Rename(pressed, _)
        | GuiListAct::Drop(pressed, _) => pressed == key,
        GuiListAct::Toggle(toggled, _) => toggled == key,
        GuiListAct::RowAction(acted, _) => acted == key,
        GuiListAct::SetMarks(_)
        | GuiListAct::OpenCollection(_)
        | GuiListAct::Reorder(_, _)
        | GuiListAct::Header(_)
        | GuiListAct::Choose(_, _)
        | GuiListAct::Layout(_)
        | GuiListAct::RowsInView(_)
        | GuiListAct::OpenRowsInView(_) => false,
    }
}

/// The table armed no drag, and none carries a row.
fn assert_no_drag(table: &PaintedTable, message: &str) {
    assert!(!table.session.armed(), "{message}");
    assert_eq!(table.session.carried(), None, "no drag carries any row");
}

/// Contract (`gui-drag-and-drop`, "A Library or Workspace row that offers
/// Enqueue can be dragged", scenario "A Workspace track row is dragged"): a
/// plain primary press on a track row arms the window's drag, carrying that
/// row.
#[test]
fn a_track_row_arms_a_drag() {
    let mut table = painted_table(body(), WorkspaceLook::Table);
    let (x, y) = table.centre("[data-list-row=\"leaf\"]", 0);

    table.press(x, y);
    table.settle();

    assert!(
        table.session.armed() && table.gesture.armed(),
        "the press arms the window's one drag, and its gesture with it"
    );
    assert_eq!(
        table.session.carried(),
        Some(vec![GuiRowKey::new(TRACK)]),
        "the drag carries the pressed track row"
    );
}

/// Contract (design D3, `gui-drag-and-drop` "A row with no Enqueue does not
/// drag"): neither heading painter arms a drag — the base's label line, and the
/// album header the shared host hands to the level (change
/// `artist-page-album-sections` design D6).
#[test]
fn a_heading_row_arms_none() {
    let mut label = painted_table(body(), WorkspaceLook::Table);
    let (x, y) = label.centre("[data-list-row=\"heading\"]", 0);

    label.press(x, y);
    label.settle();

    assert_no_drag(&label, "a heading row arms no drag");

    let mut header = painted_table(
        tracklist_body(&[(ALBUM, Some("2013"))]),
        WorkspaceLook::Tracklist,
    );
    let (x, y) = header.centre("[data-list-row=\"heading\"]", 0);

    header.press(x, y);
    header.settle();

    assert_no_drag(&header, "an album header arms no drag");
}

/// Contract (change `artist-page-album-sections` design D4, D6): a press on an
/// album header opens or closes its section through the window's list state, and
/// sends no list act — a press closes the header the first frame opened, while
/// the state still holds no section.
#[test]
fn a_press_on_an_album_header_toggles_its_section_and_sends_no_act() {
    let mut table = painted_table(
        tracklist_body(&[(ALBUM, Some("2013"))]),
        WorkspaceLook::Tracklist,
    );
    let header = table.centre("[data-list-row=\"heading\"]", 0);

    table.click(header);
    table.settle();

    assert_eq!(
        table.sections.state(&list_id()).sections,
        Some(None),
        "the press did not close the section the first frame opened"
    );
    let sent = table.sent.borrow();
    assert!(
        !sent
            .iter()
            .any(|intent| names_the_row(intent, &GuiRowKey::new(ALBUM))),
        "the header sent the core an act about its row: {:?}",
        *sent
    );
}

/// Contract (change `artist-page-album-sections` design D4): a press on a closed
/// album header opens its section.
#[test]
fn a_press_on_a_closed_album_header_opens_its_section() {
    let mut table = painted_table(
        tracklist_body(&[(ALBUM, Some("2013")), (NEXT_ALBUM, None)]),
        WorkspaceLook::Tracklist,
    );
    let header = table.centre("[data-list-row=\"heading\"]", 1);

    table.click(header);
    table.settle();

    assert_eq!(
        table.sections.state(&list_id()).sections,
        Some(Some(GuiRowKey::new(NEXT_ALBUM))),
        "the press did not open the pressed section"
    );
}

/// Contract (change `artist-page-album-sections` design D1, D6): an album header
/// paints its title in the swatch colour of its position among the body's album
/// headings, so two adjacent headers are told apart.
#[test]
fn an_album_header_paints_the_swatch_of_its_position() {
    let table = painted_table(
        tracklist_body(&[(ALBUM, Some("2013")), (NEXT_ALBUM, None)]),
        WorkspaceLook::Tracklist,
    );

    let titles = values(&table, "[data-list-heading]", "style");

    assert_eq!(
        titles.len(),
        2,
        "the body paints one title per album header"
    );
    assert!(
        titles[0].contains(&format!("color: {}", swatch_var(0))),
        "the first header paints no first swatch: {}",
        titles[0]
    );
    assert!(
        titles[1].contains(&format!("color: {}", swatch_var(1))),
        "the second header paints no second swatch: {}",
        titles[1]
    );
}

/// Contract (design D3, `gui-drag-and-drop` "A row with no Enqueue does not
/// drag"): an Audiobooks chapter row offers Play alone, so a press on it arms
/// no drag.
#[test]
fn an_audiobooks_chapter_row_that_offers_no_enqueue_arms_none() {
    let mut table = painted_table(body(), WorkspaceLook::Table);
    let (x, y) = table.centre("[data-list-row=\"leaf\"]", 1);

    table.press(x, y);
    table.settle();

    assert_no_drag(&table, "a row that offers no Enqueue arms no drag");
}

/// Contract (change `artist-page-album-sections` design D2): the Tracklist look
/// names no columns over its rows, while the Table look still paints them.
#[rstest]
#[case::tracklist(WorkspaceLook::Tracklist, 0)]
#[case::table(WorkspaceLook::Table, 1)]
fn the_tracklist_look_paints_no_column_header_row(
    #[case] look: WorkspaceLook,
    #[case] columns: usize,
) {
    let table = painted_table(tracklist_body(&[(ALBUM, Some("2013"))]), look);

    assert_eq!(
        table.all("[data-workspace-columns]").len(),
        columns,
        "the {look:?} look painted the wrong column header rows"
    );
}

/// Contract (change `artist-page-album-sections` design D2): the playing mark in
/// the number cell alone names a playing row of the Tracklist look, whose title
/// keeps the rest look, while a Table row keeps its emphasised title.
#[rstest]
#[case::tracklist(WorkspaceLook::Tracklist, "text", 400.0)]
#[case::table(WorkspaceLook::Table, "heading", 600.0)]
fn a_tracklist_playing_row_paints_the_playing_mark_and_the_rest_title_look(
    #[case] look: WorkspaceLook,
    #[case] tone: &str,
    #[case] weight: f32,
) {
    let table = painted_table(playing_body(), look);

    assert_eq!(
        table
            .all("[data-list-playing] [data-list-number] .playing-bars")
            .len(),
        1,
        "the playing row paints no playing mark in its number cell"
    );
    let titles = values(&table, "[data-list-title]", "style");
    assert_eq!(titles.len(), 1, "the body paints one title");
    assert!(
        titles[0].contains(&format!("color: {};", canvas_var(tone))),
        "the playing row's title paints no {tone} tone: {}",
        titles[0]
    );
    assert!(
        titles[0].contains(&format!("font-weight: {weight};")),
        "the playing row's title paints no {weight} weight: {}",
        titles[0]
    );
}

mod look;
mod mark;
mod season;
