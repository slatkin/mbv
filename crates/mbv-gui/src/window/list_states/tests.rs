//! Headless tests of the list state's painted facts (design D3): a movement
//! key steps by the layout the list last published, and publishes nothing while
//! the list has painted nothing; a rail jump leaves its target below the band a
//! tree pins at the viewport's top. The window's list state lives in signals, so
//! each test mounts one `VirtualDom`, does its work in that scope, and asserts on
//! what the scope wrote back outside it — a panic inside a component is captured,
//! not failed.

use std::cell::RefCell;
use std::rc::Rc;

use dioxus_native::prelude::*;
use rstest::rstest;

use crate::bridge::frame::list::{
    GuiListId, GuiListRowFrame, GuiRowActionsFrame, GuiRowCellsFrame, GuiRowKey, GuiRowRole,
};
use crate::window::components::list::ListRow;
use crate::window::components::list::viewport::{ListMove, RowHeights, RowLayout};

use super::{ListState, ListStates, PaintedLayout, default_section};

/// The list the fixture names.
const LIST: &str = "list";

/// The tree's top-level row height.
const ROOT_HEIGHT: f32 = 56.0;

/// A tree leaf's row height.
const LEAF_HEIGHT: f32 = 28.0;

/// The fixture's row heights: a root and its leaves.
const HEIGHTS: RowHeights = RowHeights {
    root: ROOT_HEIGHT,
    branch: LEAF_HEIGHT,
    leaf: LEAF_HEIGHT,
    heading: LEAF_HEIGHT,
    spacer: 0.0,
    field: 0.0,
};

/// The fixture's list instance.
fn list_id() -> GuiListId {
    GuiListId::new(LIST)
}

/// One fixture body row of `role`, marked `playing` and/or `expandable`.
fn frame_row(name: &str, role: GuiRowRole, playing: bool, expandable: bool) -> GuiListRowFrame {
    GuiListRowFrame {
        key: GuiRowKey::new(name),
        role,
        depth: 0,
        cells: GuiRowCellsFrame {
            number: None,
            title: name.to_owned(),
            subtitle: None,
            facts: Vec::new(),
            trailing: None,
        },
        columns: Vec::new(),
        description: None,
        play: None,
        playing,
        span: None,
        art: None,
        expandable,
        hover_actions: GuiRowActionsFrame {
            actions: Vec::new(),
            toggle: false,
        },
    }
}

/// One fixture row of `role`.
fn row(name: &str, role: GuiRowRole) -> ListRow<GuiRowKey, ()> {
    ListRow::from_frame(frame_row(name, role, false, false), ())
}

/// An artist page body's album header.
fn album(name: &str) -> GuiListRowFrame {
    frame_row(name, GuiRowRole::Heading, false, true)
}

/// One track row of an album section, at the playhead or not.
fn track(name: &str, playing: bool) -> GuiListRowFrame {
    frame_row(name, GuiRowRole::Leaf, playing, false)
}

/// The fixture's rows: one root row over two leaves.
fn rows() -> Vec<ListRow<GuiRowKey, ()>> {
    vec![
        row("root", GuiRowRole::Root),
        row("leaf-1", GuiRowRole::Leaf),
        row("leaf-2", GuiRowRole::Leaf),
    ]
}

/// Contract (design D3): a movement key with nothing published leaves the
/// scroll exactly where it was, because the list shows no row to measure.
#[test]
fn a_step_with_nothing_published_leaves_the_scroll_untouched() {
    let mut vdom = VirtualDom::new(|| {
        let states = use_hook(ListStates::new);
        let id = list_id();
        states.set_scroll(&id, ROOT_HEIGHT + 2.0 * LEAF_HEIGHT, ROOT_HEIGHT);
        states.step_painted(&id, ListMove::Down);
        assert_eq!(
            states.scroll(&id).scroll_top,
            ROOT_HEIGHT,
            "a step with nothing published moved the scroll"
        );
        rsx! {}
    });
    vdom.rebuild_in_place();
}

/// Contract (design D3): a step measures against the published layout's
/// covering row, so a key over a leaf steps by the leaf's height, not the
/// root's.
#[test]
fn a_step_uses_the_published_layouts_covering_row() {
    let mut vdom = VirtualDom::new(|| {
        let states = use_hook(ListStates::new);
        let id = list_id();
        let layout = RowLayout::new(&rows(), HEIGHTS);
        states.publish_painted(
            &id,
            PaintedLayout {
                layout,
                keys: None,
                open: None,
                parents: None,
            },
        );
        states.set_scroll(&id, ROOT_HEIGHT + 2.0 * LEAF_HEIGHT, ROOT_HEIGHT);
        states.step_painted(&id, ListMove::Down);
        assert_eq!(
            states.scroll(&id).scroll_top,
            ROOT_HEIGHT + LEAF_HEIGHT,
            "the step did not move by the covering leaf's height"
        );
        rsx! {}
    });
    vdom.rebuild_in_place();
}

/// What the reveal test reads back: the offset the jump wrote and the target's
/// top in the painted rows.
type RevealAnswer = Rc<RefCell<Option<(f32, f32)>>>;

/// Contract (design D3 of `tree-accordion-library-roots`): a rail jump leaves its
/// target at the viewport's top, and the band of one pinned row a tree keeps there
/// moves the jump's offset up by that row's height, so the target lands below the
/// band rather than under it.
#[test]
fn a_reveal_keeps_its_target_below_the_pinned_band() {
    let answer: RevealAnswer = Rc::new(RefCell::new(None));
    let captured = Rc::clone(&answer);
    let mut vdom = VirtualDom::new_with_props(
        |captured: RevealAnswer| {
            let states = use_hook(ListStates::new);
            let id = list_id();
            let rows = rows();
            let layout = RowLayout::new(&rows, HEIGHTS);
            let target = GuiRowKey::new("leaf-2");
            let index = rows
                .iter()
                .position(|row| row.key == target)
                .expect("the fixture paints the target");
            let (top, _) = layout.span(index).expect("the layout laid the target out");
            states.reveal(&id, &rows, &layout, &target, ROOT_HEIGHT);
            *captured.borrow_mut() = Some((states.scroll(&id).scroll_top, top));
            rsx! {}
        },
        captured,
    );
    vdom.rebuild_in_place();
    let (scroll_top, top) = answer.borrow().expect("the reveal test ran");
    assert_eq!(
        scroll_top,
        top - ROOT_HEIGHT,
        "the jump did not keep its target below one pinned row"
    );
}

/// The section fact a case starts from or expects, in the three states the
/// list state tells apart: no frame has seeded it, the seed is spent with every
/// section closed, and one album's section is open.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Sections {
    Unseeded,
    Closed,
    Open(String),
}

/// Write `sections` into `state`, as a frame's seed or a press does.
fn apply(state: &mut ListState, sections: &Sections) {
    state.sections = match sections {
        Sections::Unseeded => None,
        Sections::Closed => Some(None),
        Sections::Open(key) => Some(Some(GuiRowKey::new(key.as_str()))),
    };
}

/// The section fact `state` holds, in the case vocabulary.
fn read(state: &ListState) -> Sections {
    match state.sections.clone() {
        None => Sections::Unseeded,
        Some(None) => Sections::Closed,
        Some(Some(key)) => Sections::Open(key.as_str().to_owned()),
    }
}

/// What a section test reads back from its mounted scope.
type Held = Rc<RefCell<Option<Sections>>>;

/// Run `write` against a store that starts from `before`, in a mounted scope,
/// and answer the section fact it leaves. The list state lives in signals, so a
/// store must be built in a scope of its own.
fn section_case(
    before: Sections,
    write: impl Fn(&ListStates, &GuiListId) + Clone + 'static,
) -> Sections {
    let answer: Held = Rc::new(RefCell::new(None));
    let captured = Rc::clone(&answer);
    let mut vdom = VirtualDom::new_with_props(
        move || {
            let states = use_hook(ListStates::new);
            let id = list_id();
            states.update(&id, |state| apply(state, &before));
            write(&states, &id);
            *captured.borrow_mut() = Some(read(&states.state(&id)));
            rsx! {}
        },
        (),
    );
    vdom.rebuild_in_place();
    answer.borrow_mut().take().expect("the section test ran")
}

/// Contract (change `artist-page-album-sections` design D4): the default opens
/// the playing album, else the single album, else none.
#[rstest]
#[case::playing_album(
    vec![album("A"), track("a1", true), album("B"), track("b1", false)],
    Some("A")
)]
#[case::no_playing_row_one_album(
    vec![album("A"), track("a1", false), track("a2", false)],
    Some("A")
)]
#[case::no_playing_row_two_albums(
    vec![album("A"), track("a1", false), album("B"), track("b1", false)],
    None
)]
#[case::no_album_heading(vec![track("a1", true)], None)]
fn the_default_section_opens_the_playing_album_else_the_only_one(
    #[case] rows: Vec<GuiListRowFrame>,
    #[case] expected: Option<&str>,
) {
    assert_eq!(
        default_section(&rows),
        expected.map(GuiRowKey::new),
        "the default section named the wrong album"
    );
}

/// Contract (change `artist-page-album-sections` design D4): a toggle opens one
/// section and closes the open one, and a press on the open section closes it.
#[rstest]
#[case::nothing_open(Sections::Unseeded, "B", Sections::Open("B".to_owned()))]
#[case::another_section(
    Sections::Open("A".to_owned()),
    "B",
    Sections::Open("B".to_owned())
)]
#[case::the_open_section(Sections::Open("A".to_owned()), "A", Sections::Closed)]
fn a_toggle_opens_one_section_and_closes_the_open_one(
    #[case] before: Sections,
    #[case] press: &str,
    #[case] after: Sections,
) {
    let press = GuiRowKey::new(press);
    let held = section_case(before, move |states, id| states.toggle_section(id, &press));
    assert_eq!(held, after, "the toggle left the wrong section open");
}

/// Contract (change `artist-page-album-sections` design D4): the first frame's
/// default opens the section, and a state that already holds a section fact
/// keeps it — a closed section stays closed under a later seed.
#[rstest]
#[case::unseeded(Sections::Unseeded, Some("A"), Sections::Open("A".to_owned()))]
#[case::already_open(
    Sections::Open("B".to_owned()),
    Some("A"),
    Sections::Open("B".to_owned())
)]
#[case::closed_by_the_user(Sections::Closed, Some("A"), Sections::Closed)]
fn seeding_opens_the_default_only_while_no_section_fact_is_held(
    #[case] before: Sections,
    #[case] default: Option<&str>,
    #[case] after: Sections,
) {
    let default = default.map(GuiRowKey::new);
    let held = section_case(before, move |states, id| {
        states.seed_sections(id, default.clone());
    });
    assert_eq!(held, after, "the seed left the wrong section open");
}
