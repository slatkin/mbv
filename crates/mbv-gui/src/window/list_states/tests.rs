//! Headless tests of the list state's painted facts (design D3): a movement
//! key steps by the layout the list last published, and publishes nothing while
//! the list has painted nothing. The window's list state lives in signals, so
//! each test mounts one `VirtualDom` and reads inside its scope.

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
