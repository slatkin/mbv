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

use crate::bridge::frame::list::{
    GuiListId, GuiListRowFrame, GuiRowActionsFrame, GuiRowCellsFrame, GuiRowKey, GuiRowRole,
};
use crate::window::components::list::ListRow;
use crate::window::components::list::viewport::{ListMove, RowHeights, RowLayout};

use super::{ListStates, PaintedLayout};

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

/// One fixture row of `role`.
fn row(name: &str, role: GuiRowRole) -> ListRow<GuiRowKey, ()> {
    ListRow::from_frame(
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
            playing: false,
            span: None,
            art: None,
            expandable: false,
            hover_actions: GuiRowActionsFrame {
                actions: Vec::new(),
                toggle: false,
            },
        },
        (),
    )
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
