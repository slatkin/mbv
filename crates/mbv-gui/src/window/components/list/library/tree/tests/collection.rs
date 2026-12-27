//! Headless tests of TREE's collection rows (`tree-accordion-library-roots`
//! design D5): the artist roots one depth under a collection stay the roots of
//! their own group, a filter keeps every collection it matches through, and a
//! closed collection paints no letter heading. The frames are the walk's own
//! input, so no test paints a list, opens a window, or waits.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc;

use blitz_dom::Document as _;
use blitz_traits::shell::{ColorScheme, Viewport};
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};
use rstest::rstest;

use crate::bridge::frame::list::{
    GuiFactColumn, GuiListFrame, GuiMetaKindFrame, GuiMetaSegmentFrame, GuiRowActionsFrame,
    GuiRowKey, GuiRowRole,
};
use crate::bridge::intent::{GuiListAct, GuiListIntent};
use crate::core_thread::CoreInput;
use crate::window::channel::CoreLink;
use crate::window::components::list::host::RowHost;
use crate::window::components::list::row::WellEdge;
use crate::window::components::list::viewport::ListRows;
use crate::window::components::list::{ListRow, ListSink, RowState};
use crate::window::list_states::{ListState, ListStates, PaintedLayout};
use crate::window::test_fixture::{MountedBoxes, marked_texts, marked_values};

use super::super::super::heights::library_heights;
use super::super::paint::{TreePaint, painted};
use super::super::rows::{collections, parent_index, selected_ancestors};
use super::super::{TreeExtra, intent_sink, key_activate};
use super::{key, list_id, painted_siblings, painted_wells, role_row, tree_frame};
use crate::window::components::list::geometry::TREE_BAND_ROW_HEIGHT;

/// A Music destination's tree (`tree-accordion-library-roots` design D5): two
/// collections, each over one letter heading, one artist root, that artist's
/// album, and the album's two tracks.
pub(super) fn collection_frame() -> GuiListFrame {
    tree_frame(vec![
        role_row("Jazz", GuiRowRole::Collection, 0, true),
        role_row("A", GuiRowRole::Heading, 1, false),
        role_row("Alice", GuiRowRole::Root, 1, true),
        role_row("Blue", GuiRowRole::Branch, 2, true),
        role_row("Blue 1", GuiRowRole::Leaf, 3, false),
        role_row("Blue 2", GuiRowRole::Leaf, 3, false),
        role_row("Soul", GuiRowRole::Collection, 0, true),
        role_row("B", GuiRowRole::Heading, 1, false),
        role_row("Bob", GuiRowRole::Root, 1, true),
        role_row("Gold", GuiRowRole::Branch, 2, true),
        role_row("Gold 1", GuiRowRole::Leaf, 3, false),
    ])
}

/// The painted rows' titles, in paint order.
fn painted_titles(paint: &TreePaint) -> Vec<String> {
    paint
        .rows
        .iter()
        .map(|row| row.cells.title.clone())
        .collect()
}

/// The extra facts of the painted row `key`.
fn painted_extra(paint: &TreePaint, key: &GuiRowKey) -> TreeExtra {
    paint
        .rows
        .iter()
        .find(|row| &row.key == key)
        .map(|row| row.extra.clone())
        .expect("the tree paints the row")
}

/// Contract (design D5, spec "The artist rows of an open Music collection SHALL
/// be the roots"): the tree's facts key by role and not by depth, so the artist
/// rows under an open collection are the roots of their own group — their album
/// takes the first swatch and their tracks paint one well — while the collection
/// row above them carries neither fact.
#[test]
fn a_collections_artist_roots_get_the_root_group_and_tray() {
    let state = ListState {
        open: vec![key("Jazz"), key("Alice"), key("Blue")],
        ..ListState::default()
    };
    let paint = painted(&collection_frame(), &state, 0);
    assert_eq!(
        painted_siblings(&paint),
        vec![("Blue".to_owned(), 0)],
        "the artist under an open collection did not restart its group's swatches"
    );
    assert_eq!(
        painted_extra(&paint, &key("Jazz")),
        TreeExtra::None,
        "the collection row carried a swatch or a well"
    );
    assert_eq!(
        painted_wells(&paint),
        vec![WellEdge::First, WellEdge::Middle, WellEdge::Last],
        "the artist's album and tracks painted no well of their own"
    );
}

/// Contract (change `movies-grouped-tree-view` design D5): the walk gives a
/// `Root` row the first `shown` of the header's Fact columns with the row's own
/// values, and gives a band or any other role none.
#[test]
fn a_root_row_takes_the_shown_fact_columns_and_a_band_takes_none() {
    let mut frame = tree_frame(vec![
        role_row("Recent", GuiRowRole::Collection, 0, true),
        role_row("Heat", GuiRowRole::Root, 1, false),
    ]);
    frame.header.columns = vec![GuiFactColumn::Year, GuiFactColumn::Runtime];
    frame.rows = Arc::from(
        frame
            .rows
            .iter()
            .cloned()
            .map(|mut row| {
                row.columns = vec![Some(year("1995")), None];
                row
            })
            .collect::<Vec<_>>(),
    );
    let state = ListState {
        open: vec![key("Recent")],
        ..ListState::default()
    };

    let paint = painted(&frame, &state, 1);

    let cells = |name: &str| -> Vec<(GuiFactColumn, Option<String>)> {
        paint
            .rows
            .iter()
            .find(|row| row.key == key(name))
            .map(|row| {
                row.fact_columns
                    .iter()
                    .map(|cell| {
                        (
                            cell.column.kind,
                            cell.value.as_ref().map(|value| value.text.clone()),
                        )
                    })
                    .collect()
            })
            .expect("the tree paints the row")
    };
    assert_eq!(
        cells("Heat"),
        vec![(GuiFactColumn::Year, Some("1995".to_owned()))],
        "the root did not take the one shown column with its value"
    );
    assert_eq!(cells("Recent"), Vec::new(), "a band took a Fact column");
}

/// A Year meta segment.
fn year(text: &str) -> GuiMetaSegmentFrame {
    GuiMetaSegmentFrame {
        text: text.to_owned(),
        kind: GuiMetaKindFrame::Plain,
    }
}

/// Contract (design D5, spec "A filter match under a closed collection opens
/// it"): the filter keeps every collection it matches through, so a match under
/// a collection the user never opened still paints.
#[test]
fn a_filter_match_under_a_closed_collection_opens_it() {
    let state = ListState {
        filter: "Blue 2".to_owned(),
        ..ListState::default()
    };
    let paint = painted(&collection_frame(), &state, 0);
    assert_eq!(
        paint.open.get(&key("Jazz")),
        Some(&true),
        "the filter left the closed collection shut"
    );
    assert!(
        painted_titles(&paint).contains(&"Blue 2".to_owned()),
        "the matching track did not paint under its collection"
    );
}

/// Contract (design D5): a collection row drops a pending letter heading, so the
/// last letter of a closed collection never paints above the next collection
/// row.
#[test]
fn closed_collections_paint_no_letter_heading() {
    let paint = painted(&collection_frame(), &ListState::default(), 0);
    assert_eq!(
        painted_titles(&paint),
        vec!["Jazz".to_owned(), "Soul".to_owned()],
        "a closed collection's letter heading painted above the next collection row"
    );
}

/// The acts the core link received, in the order the tree sent them.
fn sent_acts(rx: &mpsc::Receiver<CoreInput>) -> Vec<GuiListAct> {
    let mut acts = Vec::new();
    while let Ok(input) = rx.try_recv() {
        if let CoreInput::List(intent) = input {
            acts.push(intent.act);
        }
    }
    acts
}

/// Publish the painted facts a tree's key writes read (design D1, D4): the row
/// layout, the painted keys, the painted open facts, and the parent index of
/// `frame` at `state`.
pub(super) fn publish_key_facts(states: &ListStates, frame: &GuiListFrame, state: &ListState) {
    let paint = painted(frame, state, 0);
    let cached = ListRows::new(paint.rows, library_heights(frame), None);
    states.publish_painted(
        &frame.id,
        PaintedLayout {
            layout: cached.layout.clone(),
            keys: Some(cached.rows.iter().map(|row| row.key.clone()).collect()),
            open: Some(Arc::new(paint.open)),
            parents: Some(parent_index(frame)),
        },
    );
}

/// Contract (change `tree-accordion-library-roots` design D10, task 5.7): an
/// Enter open of a collection row reports the collection it leaves open, so the
/// core keeps the open collection and asks a failed one again. Enter is the key
/// path, so the report leaves the level's own write rather than the sink.
#[test]
fn an_enter_open_reports_the_collection() {
    let frame = collection_frame();
    let (tx, rx) = mpsc::channel::<CoreInput>();
    let opened = Rc::new(RefCell::new(Vec::new()));
    let captured = Rc::clone(&opened);
    let mut vdom = VirtualDom::new_with_props(
        |(tx, frame, captured): (
            mpsc::Sender<CoreInput>,
            GuiListFrame,
            Rc<RefCell<Vec<GuiRowKey>>>,
        )| {
            let states = use_hook(ListStates::new);
            let link = use_hook(move || CoreLink::new(tx));
            let id = frame.id.clone();
            publish_key_facts(&states, &frame, &ListState::default());
            key_activate(&states, &id, &key("Jazz"), &frame, &link);
            *captured.borrow_mut() = states.state(&id).open;
            rsx! {}
        },
        (tx, frame, captured),
    );
    vdom.rebuild_in_place();
    assert_eq!(
        *opened.borrow(),
        vec![key("Jazz")],
        "Enter opened no collection row"
    );
    assert_eq!(
        sent_acts(&rx),
        vec![GuiListAct::OpenCollection(Some(key("Jazz")))],
        "the Enter open reported no collection"
    );
}

/// Contract (change `tree-accordion-library-roots` design D10): a toggle under a
/// narrowing filter opens the node in the filter's closed set and leaves the
/// window's open set alone, so no collection is reported — a temporary filter
/// open is never saved.
#[test]
fn a_toggle_under_the_filter_reports_nothing() {
    let frame = collection_frame();
    let (tx, rx) = mpsc::channel::<CoreInput>();
    let mut vdom = VirtualDom::new_with_props(
        |(tx, frame): (mpsc::Sender<CoreInput>, GuiListFrame)| {
            let states = use_hook(ListStates::new);
            let link = use_hook(move || CoreLink::new(tx));
            let id = frame.id.clone();
            let sink = intent_sink(
                CoreLink::clone(&link),
                id.clone(),
                states.clone(),
                parent_index(&frame),
                collections(&frame),
            );
            states.update(&id, |state| state.filter = "Blue 2".to_owned());
            sink.call(GuiListIntent::new(
                id.clone(),
                GuiListAct::Toggle(key("Jazz"), true),
            ));
            assert!(
                states.state(&id).open.is_empty(),
                "a filtered toggle wrote the open set"
            );
            rsx! {}
        },
        (tx, frame),
    );
    vdom.rebuild_in_place();
    assert_eq!(
        sent_acts(&rx),
        vec![GuiListAct::Toggle(key("Jazz"), true)],
        "the filtered toggle reported a collection"
    );
}

/// Contract (change `tree-accordion-library-roots` design D10, spec "The GUI
/// Client SHALL restore the open collection at start"): the frame's seed opens
/// the collection the launch entry saved, so the destination opens with the row
/// the user left open rather than with every collection closed.
#[test]
fn a_frames_open_seed_opens_the_saved_collection() {
    let mut frame = collection_frame();
    frame.open_seed = Some(key("Jazz"));
    let (tx, _rx) = mpsc::channel::<CoreInput>();
    let opened = Rc::new(RefCell::new(Vec::new()));
    let captured = Rc::clone(&opened);
    let mut vdom = VirtualDom::new_with_props(
        |(tx, frame, captured): (
            mpsc::Sender<CoreInput>,
            GuiListFrame,
            Rc<RefCell<Vec<GuiRowKey>>>,
        )| {
            let states = use_hook(ListStates::new);
            let _link = use_hook(move || CoreLink::new(tx));
            let id = frame.id.clone();
            states.apply_open_seed(&id, frame.open_seed.as_ref(), Some(&parent_index(&frame)));
            *captured.borrow_mut() = states.state(&id).open;
            rsx! {}
        },
        (tx, frame, captured),
    );
    vdom.rebuild_in_place();
    assert_eq!(
        *opened.borrow(),
        vec![key("Jazz")],
        "the seed opened no collection"
    );
}

type PendingSeedSnapshots = Rc<RefCell<(Vec<GuiRowKey>, Vec<GuiRowKey>)>>;

/// Contract: a saved seed whose collection has not landed yet stays unspent
/// without forcing another collection open, so when the seeded collection
/// arrives on a later frame it opens.
#[test]
fn a_pending_seed_opens_when_its_collection_arrives() {
    let loading_frame = tree_frame(vec![role_row("Jazz", GuiRowRole::Collection, 0, true)]);
    let loaded_frame = collection_frame();
    let seed = key("Soul");
    let snapshots: PendingSeedSnapshots = Rc::new(RefCell::new((Vec::new(), Vec::new())));
    let captured = Rc::clone(&snapshots);
    let mut vdom = VirtualDom::new_with_props(
        |(loading_frame, loaded_frame, seed, captured): (
            GuiListFrame,
            GuiListFrame,
            GuiRowKey,
            PendingSeedSnapshots,
        )| {
            let states = use_hook(ListStates::new);
            let id = loading_frame.id.clone();
            states.apply_open_seed(&id, Some(&seed), Some(&parent_index(&loading_frame)));
            let during_load = states.state(&id).open;
            states.apply_open_seed(&id, Some(&seed), Some(&parent_index(&loaded_frame)));
            let after_load = states.state(&id).open;
            *captured.borrow_mut() = (during_load, after_load);
            rsx! {}
        },
        (loading_frame, loaded_frame, seed, captured),
    );
    vdom.rebuild_in_place();
    let (during_load, after_load) = snapshots.borrow().clone();
    assert_eq!(
        during_load,
        Vec::<GuiRowKey>::new(),
        "nothing is forced open while the seeded collection is still loading"
    );
    assert_eq!(
        after_load,
        vec![key("Soul")],
        "the seeded collection opens once it arrives"
    );
}

/// Contract (change `tree-accordion-library-roots` design D10, spec "A
/// collection the user closed SHALL stay closed"): the seed applies one time,
/// so the frame that still carries it cannot reopen the collection the user
/// closed — the close is the destination's, and it outlives the stale frame.
#[test]
fn a_collection_the_user_closed_stays_closed() {
    let mut frame = collection_frame();
    frame.open_seed = Some(key("Jazz"));
    let (tx, rx) = mpsc::channel::<CoreInput>();
    let closed = Rc::new(RefCell::new(Vec::new()));
    let captured = Rc::clone(&closed);
    let mut vdom = VirtualDom::new_with_props(
        |(tx, frame, captured): (
            mpsc::Sender<CoreInput>,
            GuiListFrame,
            Rc<RefCell<Vec<GuiRowKey>>>,
        )| {
            let states = use_hook(ListStates::new);
            let link = use_hook(move || CoreLink::new(tx));
            let id = frame.id.clone();
            states.apply_open_seed(&id, frame.open_seed.as_ref(), Some(&parent_index(&frame)));
            let opened = states.state(&id);
            publish_key_facts(&states, &frame, &opened);
            key_activate(&states, &id, &key("Jazz"), &frame, &link);
            states.apply_open_seed(&id, frame.open_seed.as_ref(), Some(&parent_index(&frame)));
            *captured.borrow_mut() = states.state(&id).open;
            rsx! {}
        },
        (tx, frame, captured),
    );
    vdom.rebuild_in_place();
    assert_eq!(
        *closed.borrow(),
        Vec::new(),
        "an older frame reopened the collection the user closed"
    );
    assert_eq!(
        sent_acts(&rx),
        vec![GuiListAct::OpenCollection(None)],
        "the close reported no open collection"
    );
}

/// Regression: when a restored tree selection names a nested row (an album
/// under an artist under a collection), applying the selection seed opens both
/// the collection and the artist once so the selected row is visible, and arms
/// a one-shot reveal; closing the artist afterward keeps it closed.
#[test]
fn a_restored_nested_selection_opens_its_collection_and_artist_once() {
    type OpenPair = Rc<RefCell<(Vec<GuiRowKey>, Vec<GuiRowKey>)>>;
    let mut frame = collection_frame();
    frame.selected = Some(key("Blue"));
    let (tx, _rx) = mpsc::channel::<CoreInput>();
    let observed: OpenPair = Rc::new(RefCell::new((Vec::new(), Vec::new())));
    let captured = Rc::clone(&observed);
    let mut vdom = VirtualDom::new_with_props(
        |(tx, frame, captured): (mpsc::Sender<CoreInput>, GuiListFrame, OpenPair)| {
            let states = use_hook(ListStates::new);
            let link = use_hook(move || CoreLink::new(tx));
            let id = frame.id.clone();
            let (selected, ancestors) =
                selected_ancestors(&frame).expect("Blue is present in the frame");
            let parents = parent_index(&frame);
            states.apply_selection_seed(&id, selected, &ancestors, Some(&parents));
            let after_seed = states.state(&id).open;
            let opened = states.state(&id);
            publish_key_facts(&states, &frame, &opened);
            key_activate(&states, &id, &key("Alice"), &frame, &link);
            states.apply_selection_seed(&id, selected, &ancestors, Some(&parents));
            let after_close = states.state(&id).open;
            *captured.borrow_mut() = (after_seed, after_close);
            rsx! {}
        },
        (tx, frame, captured),
    );
    vdom.rebuild_in_place();
    let (after_seed, after_close) = observed.borrow().clone();
    assert_eq!(
        after_seed,
        vec![key("Jazz"), key("Alice")],
        "restoring a nested album opens both its collection and its artist"
    );
    assert_eq!(
        after_close,
        vec![key("Jazz")],
        "re-applying the seed after the user closes the artist does not reopen it"
    );
}

/// The width the band's fixture paints its row at, in logical pixels: the
/// `400` its viewport names, which the band's row spans.
const BAND_WIDTH_PX: f32 = 400.0;

/// The band's row: an open Shows section carrying its count, as the projection
/// mints one.
fn band_row() -> ListRow<GuiRowKey, TreeExtra> {
    let mut frame = role_row("Recent", GuiRowRole::Collection, 0, true);
    frame.cells.trailing = Some(GuiMetaSegmentFrame {
        text: "12".to_owned(),
        kind: GuiMetaKindFrame::Count,
    });
    frame.hover_actions = GuiRowActionsFrame {
        actions: Vec::new(),
        toggle: true,
    };
    ListRow::from_frame(frame, TreeExtra::None)
}

/// The band's row through the shared row host, with the band painter painting
/// `row`: the tree's level, one row inside a box of the band's layout height and
/// the stylesheet's hover-host positioning rules. The hover controls paint at
/// rest here, as a hovered band shows them, so a test can read their box.
fn band_body(row: ListRow<GuiRowKey, TreeExtra>, open: bool) -> Element {
    let sink = ListSink::new(
        list_id(),
        Callback::new(|_: GuiListIntent| {}),
        Callback::new(|key: GuiRowKey| key),
    );
    rsx! {
        style {
            "html, body {{ margin: 0; padding: 0; }} \
             .row-hover-host {{ position: relative; }} \
             .row-hover-actions {{ display: flex; position: absolute; top: 0; right: 0; bottom: var(--row-divider, 0px); z-index: 1; align-items: center; }}"
        }
        div {
            style: "height: {TREE_BAND_ROW_HEIGHT}px;",
            RowHost::<TreeExtra> {
                row,
                state: RowState {
                    open: Some(open),
                    ..RowState::default()
                },
                height: TREE_BAND_ROW_HEIGHT,
                sender: sink.sender(),
            }
        }
    }
}

/// The band's plain row as its root: the host's `open` prop.
fn band_root(open: bool) -> Element {
    band_body(band_row(), open)
}

/// The painted band, after its first build settled and laid out.
fn band_document(open: bool) -> DioxusDocument {
    band_document_of(band_root, open)
}

/// The band the `root` component paints, after its first build settled and laid
/// out.
fn band_document_of(root: fn(bool) -> Element, open: bool) -> DioxusDocument {
    let config = DocumentConfig {
        viewport: Some(Viewport::new(400, 100, 1.0, ColorScheme::Dark)),
        ..DocumentConfig::default()
    };
    let mut doc = DioxusDocument::new(VirtualDom::new_with_props(root, open), config);
    doc.initial_build();
    doc.lay_out();
    doc
}

/// The band's parts in document order, named by the paint hook each carries.
fn band_order(doc: &DioxusDocument) -> Vec<&'static str> {
    let dom = doc.inner();
    let nodes = dom
        .query_selector_all("[data-band-chevron], [data-list-title], [data-list-trailing]")
        .expect("the selector is valid");
    nodes
        .into_iter()
        .map(|id| {
            let node = dom.get_node(id).expect("the band paints its parts");
            if node.attr("data-band-chevron".into()).is_some() {
                "chevron"
            } else if node.attr("data-list-title".into()).is_some() {
                "label"
            } else {
                "count"
            }
        })
        .collect()
}

/// The `style` of the band's row button.
fn band_button_style(doc: &DioxusDocument) -> String {
    let dom = doc.inner();
    let button = dom
        .query_selector("[data-list-row=\"collection\"]")
        .expect("the selector is valid")
        .expect("the band paints its row button");
    dom.get_node(button)
        .and_then(|node| node.attr("style".into()))
        .unwrap_or_default()
        .to_owned()
}

/// Contract (change `tree-list-visual-hierarchy` design D4, spec "The collection
/// row SHALL paint as a raised band"): an open band paints the down chevron
/// before its upper-cased label, its count directly after the label rather than
/// at the row's right end, and no divider.
#[test]
fn an_open_band_paints_its_chevron_then_label_then_count() {
    let doc = band_document(true);
    assert_eq!(
        band_order(&doc),
        vec!["chevron", "label", "count"],
        "the band painted its parts out of order"
    );
    assert_eq!(
        marked_values(&doc, "data-band-chevron", "data-band-chevron"),
        vec!["chevron-down".to_owned()],
        "the open band painted no down chevron"
    );
    assert_eq!(
        marked_texts(&doc, "data-list-title"),
        vec!["RECENT".to_owned()],
        "the band's label is not its upper-cased title"
    );
    assert_eq!(
        marked_texts(&doc, "data-list-trailing"),
        vec!["12".to_owned()],
        "the band painted no count after its label"
    );
    assert!(
        !band_button_style(&doc).contains("border-bottom"),
        "the band painted a divider"
    );
    // Regression (band hover chevron jutted 2 px above the raised band into the
    // top gap while aligning at the bottom): the hover actions box must span
    // the 30 px raised band, never the 2 px gap above it.
    let (_, button_y, _, button_h) = doc.box_rect("data-list-row=\"collection\"");
    let (_, actions_y, _, actions_h) = doc.box_rect("data-row-hover-actions");
    assert_eq!(
        (actions_y, actions_h),
        (button_y, button_h),
        "the band's hover actions box did not match the raised band's vertical bounds"
    );
    assert_eq!(
        (button_y, button_h),
        (2.0, TREE_BAND_ROW_HEIGHT - 2.0),
        "the raised band did not sit below its 2 px top gap"
    );
    // The band's control stays at the row's own trailing end.
    let (actions_x, _, actions_w, _) = doc.box_rect("data-row-hover-actions");
    assert_eq!(
        actions_x + actions_w,
        BAND_WIDTH_PX,
        "the band's hover control did not reach its own trailing end"
    );
}

/// A letter-group band row (`A-C`, `#`, etc.) painted through the host.
fn letter_group_row(title: &str) -> ListRow<GuiRowKey, TreeExtra> {
    let mut frame = role_row(title, GuiRowRole::Collection, 0, true);
    frame.letter_group = true;
    frame.cells.trailing = Some(GuiMetaSegmentFrame {
        text: "12".to_owned(),
        kind: GuiMetaKindFrame::Count,
    });
    frame.hover_actions = GuiRowActionsFrame {
        actions: Vec::new(),
        toggle: true,
    };
    ListRow::from_frame(frame, TreeExtra::None)
}

/// A painted letter-group header document for `title` and `open`.
fn letter_group_document(title: &'static str, open: bool) -> DioxusDocument {
    #[derive(Props, Clone, Copy, PartialEq)]
    struct Props {
        title: &'static str,
        open: bool,
    }
    fn root(props: Props) -> Element {
        band_body(letter_group_row(props.title), props.open)
    }
    let config = DocumentConfig {
        viewport: Some(Viewport::new(400, 100, 1.0, ColorScheme::Dark)),
        ..DocumentConfig::default()
    };
    let mut doc = DioxusDocument::new(
        VirtualDom::new_with_props(root, Props { title, open }),
        config,
    );
    doc.initial_build();
    doc.lay_out();
    doc
}

/// One node's inline `style` attribute from a CSS selector.
fn node_style(doc: &DioxusDocument, selector: &str) -> String {
    let dom = doc.inner();
    let id = dom
        .query_selector(selector)
        .expect("the selector is valid")
        .expect("the selector matched no node");
    dom.get_node(id)
        .and_then(|node| node.attr("style".into()))
        .unwrap_or_default()
        .to_owned()
}

/// Contract: a letter-group header replaces the chevron with a 16 px Lucide
/// folder icon (`folder` collapsed, `folder-open` expanded, always `--ef-fg`)
/// at x = 12 px, paints a 46 × 22 px tile (4 px radius) at x = 36 px vertically
/// centred in the 30 px band with the state's solid fill and label colour, and
/// leaves the count outside 10 px to the tile's right.
#[rstest]
#[case::ac_collapsed(
    "A-C",
    false,
    "folder",
    "collapsed",
    "var(--ef-bg4)",
    "var(--canvas-letter-tile-fg)"
)]
#[case::ac_expanded(
    "A-C",
    true,
    "folder-open",
    "expanded",
    "var(--ef-green)",
    "var(--ef-bg-dim)"
)]
#[case::other_collapsed(
    "#",
    false,
    "folder",
    "collapsed",
    "var(--ef-bg4)",
    "var(--canvas-letter-tile-fg)"
)]
#[case::other_expanded(
    "#",
    true,
    "folder-open",
    "expanded",
    "var(--ef-green)",
    "var(--ef-bg-dim)"
)]
fn a_letter_group_band_paints_folder_icon_tile_and_count(
    #[case] title: &'static str,
    #[case] open: bool,
    #[case] icon: &str,
    #[case] tile_state: &str,
    #[case] tile_bg: &str,
    #[case] label_fg: &str,
) {
    let doc = letter_group_document(title, open);
    assert!(
        doc.inner()
            .query_selector("[data-band-chevron]")
            .expect("the selector is valid")
            .is_none(),
        "a letter-group header must not paint a chevron"
    );
    assert_eq!(
        marked_values(&doc, "data-band-folder", "data-band-folder"),
        vec![icon.to_owned()],
        "the letter-group header painted the wrong folder icon"
    );
    assert!(
        doc.inner()
            .query_selector(&format!("svg.lucide-{icon}"))
            .expect("the selector is valid")
            .is_some(),
        "the folder icon did not render the Lucide {icon} svg"
    );
    assert_eq!(
        marked_values(&doc, "data-band-tile", "data-band-tile"),
        vec![tile_state.to_owned()],
        "the tile did not reflect the expanded state"
    );
    assert_eq!(
        marked_texts(&doc, "data-list-title"),
        vec![title.to_owned()],
        "the tile label did not match the group title"
    );
    assert_eq!(
        marked_texts(&doc, "data-list-trailing"),
        vec!["12".to_owned()],
        "the count did not paint outside the tile"
    );
    let icon_style = node_style(&doc, &format!("svg.lucide-{icon}"));
    assert!(
        icon_style.contains("color: var(--ef-fg);"),
        "the folder icon did not use --ef-fg: {icon_style}"
    );
    assert!(
        !icon_style.contains("rotate"),
        "the folder icon must not rotate: {icon_style}"
    );
    let tile_style = node_style(&doc, "[data-band-tile]");
    assert!(
        tile_style.contains(&format!("background: {tile_bg};")),
        "the tile background mismatch: {tile_style}"
    );
    assert!(
        tile_style.contains("border-radius: 4px;"),
        "the tile radius must be 4px: {tile_style}"
    );
    let label_style = node_style(&doc, "[data-list-title]");
    assert!(
        label_style.contains(&format!("color: {label_fg};")),
        "the tile label colour mismatch: {label_style}"
    );
    let (icon_x, icon_y, icon_w, icon_h) = doc.box_rect(&format!("data-band-folder=\"{icon}\""));
    let (tile_x, tile_y, tile_w, tile_h) =
        doc.box_rect(&format!("data-band-tile=\"{tile_state}\""));
    let (count_x, _, _, _) = doc.box_rect("data-list-trailing");
    let (_, button_y, _, button_h) = doc.box_rect("data-list-row=\"collection\"");
    assert_eq!((icon_x, icon_w, icon_h), (12.0, 16.0, 16.0));
    assert_eq!(icon_y, button_y + (button_h - 16.0) / 2.0);
    assert_eq!((tile_x, tile_w, tile_h), (36.0, 46.0, 22.0));
    assert_eq!(tile_y, button_y + (button_h - 22.0) / 2.0);
    assert_eq!(count_x, tile_x + tile_w + 10.0);
}
