//! Headless tests of TREE's contract (`gui-component-architecture` design D7,
//! D11): a toggle opens the row it names and sends the `Toggle` act keyed by
//! that row's identity, Collapse all closes every open level, and the rename
//! draft's `Field` row commits the `Rename` act keyed by its row. The open set
//! and the draft are the window's list state, so no test paints a list, opens
//! a window, or waits.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::mpsc;

use dioxus_native::prelude::*;
use rstest::rstest;

use crate::bridge::frame::list::{
    GuiListFrame, GuiListHeaderFrame, GuiListHeadingFrame, GuiListId, GuiListRefreshFrame,
    GuiListRowFrame, GuiListShape, GuiRowActionsFrame, GuiRowCellsFrame, GuiRowKey, GuiRowRole,
};
use crate::bridge::intent::{GuiListAct, GuiListHeaderAct, GuiListIntent};
use crate::core_thread::CoreInput;
use crate::window::channel::CoreLink;
use crate::window::components::list::{ListRow, ListSink};
use crate::window::list_states::{ListStates, RenameDraft};

use super::{TreeExtra, intent_sink, rename_cells, subtree_kept, write_act};

/// The list the fixture paints.
const LIST: &str = "library-list";

/// The tree's top-level parent row.
const TOP: &str = "show";

/// A nested parent row under it.
const NESTED: &str = "season";

/// The playlist the rename draft names.
const PLAYLIST: &str = "playlist";

/// The draft text the rename commits.
const DRAFT: &str = "New name";

/// The fixture's list instance.
fn list_id() -> GuiListId {
    GuiListId::new(LIST)
}

/// The row key of `name`.
fn key(name: &str) -> GuiRowKey {
    GuiRowKey::new(name)
}

/// The act the core link received, if any.
fn sent_act(rx: &mpsc::Receiver<CoreInput>) -> Option<GuiListAct> {
    match rx.try_recv().ok()? {
        CoreInput::List(intent) => Some(intent.act),
        _ => None,
    }
}

/// The draft's `Field` row, as the frame mints it.
fn field_row() -> GuiListRowFrame {
    GuiListRowFrame {
        key: key(PLAYLIST),
        role: GuiRowRole::Field,
        depth: 1,
        cells: GuiRowCellsFrame {
            number: None,
            title: PLAYLIST.to_owned(),
            subtitle: None,
            facts: Vec::new(),
            trailing: None,
        },
        play: None,
        playing: false,
        span: None,
        art: None,
        expandable: false,
        hover_actions: GuiRowActionsFrame {
            actions: Vec::new(),
            toggle: false,
        },
    }
}

/// One leaf row at `depth`, titled with its paint position.
fn depth_row(index: usize, depth: usize) -> GuiListRowFrame {
    GuiListRowFrame {
        key: key(&format!("row-{index}")),
        role: GuiRowRole::Leaf,
        depth,
        cells: GuiRowCellsFrame {
            number: None,
            title: format!("row {index}"),
            subtitle: None,
            facts: Vec::new(),
            trailing: None,
        },
        play: None,
        playing: false,
        span: None,
        art: None,
        expandable: false,
        hover_actions: GuiRowActionsFrame {
            actions: Vec::new(),
            toggle: false,
        },
    }
}

/// A tree frame whose rows sit at `depths`, in paint order.
fn depth_frame(depths: &[usize]) -> GuiListFrame {
    GuiListFrame {
        id: list_id(),
        shape: GuiListShape::Tree,
        selected: None,
        header: Box::new(GuiListHeaderFrame {
            heading: GuiListHeadingFrame::Title("Shows".to_owned()),
            sort: None,
            choices: Vec::new(),
            filter: None,
            refresh: GuiListRefreshFrame::None,
            expand_all: true,
            collapse_all: true,
        }),
        rows: depths
            .iter()
            .enumerate()
            .map(|(index, &depth)| depth_row(index, depth))
            .collect(),
        letters: None,
        notice: None,
    }
}

/// The commit the row's rename input carries.
fn commit_of(row: &ListRow<GuiRowKey, TreeExtra>) -> Callback<()> {
    let TreeExtra::Rename { on_commit, .. } = &row.extra else {
        panic!("the field row painted no rename input");
    };
    *on_commit
}

/// Contract (design D7): a toggle opens the row it names and sends the
/// `Toggle` act for that row's identity.
#[test]
fn a_toggle_opens_its_row_and_sends_its_act() {
    let (tx, rx) = mpsc::channel::<CoreInput>();
    let open = Rc::new(RefCell::new(Vec::new()));
    let captured = Rc::clone(&open);
    let mut vdom = VirtualDom::new_with_props(
        |(tx, captured): (mpsc::Sender<CoreInput>, Rc<RefCell<Vec<GuiRowKey>>>)| {
            let states = use_hook(ListStates::new);
            let link = use_hook(move || CoreLink::new(tx));
            let id = list_id();
            let sink = intent_sink(
                CoreLink::clone(&link),
                id.clone(),
                states.clone(),
                vec![key(TOP), key(NESTED)],
                vec![key(TOP)],
            );
            sink.call(GuiListIntent::new(
                id.clone(),
                GuiListAct::Toggle(key(NESTED), true),
            ));
            *captured.borrow_mut() = states.state(&id).open;
            rsx! {}
        },
        (tx, captured),
    );
    vdom.rebuild_in_place();
    assert_eq!(
        *open.borrow(),
        vec![key(NESTED)],
        "the toggle opened a row other than the one it named"
    );
    assert_eq!(
        sent_act(&rx),
        Some(GuiListAct::Toggle(key(NESTED), true)),
        "the toggle sent the wrong act"
    );
}

/// Contract (design D7): Collapse all closes every open level of the tree.
#[test]
fn collapse_all_closes_every_open_level() {
    let open = Rc::new(RefCell::new(Vec::new()));
    let captured = Rc::clone(&open);
    let mut vdom = VirtualDom::new_with_props(
        |captured: Rc<RefCell<Vec<GuiRowKey>>>| {
            let states = use_hook(ListStates::new);
            let id = list_id();
            states.update(&id, |state| state.open = vec![key(TOP), key(NESTED)]);
            write_act(
                &GuiListAct::Header(GuiListHeaderAct::CollapseAll),
                &states,
                &id,
                &[key(TOP), key(NESTED)],
                &[key(TOP)],
            );
            *captured.borrow_mut() = states.state(&id).open;
            rsx! {}
        },
        captured,
    );
    vdom.rebuild_in_place();
    assert!(open.borrow().is_empty(), "collapse all left a level open");
}

/// Contract (design D6): the subtree scan keeps a parent whose descendant
/// matches, whatever depth order the frame arrives in. The reverse walk starts
/// at the last row's depth, which is a slot the scan must have grown to.
#[rstest]
#[case::one_child(&[0, 1])]
#[case::two_children(&[0, 1, 1])]
#[case::a_grandchild_before_a_child(&[0, 1, 2, 1])]
fn the_subtree_scan_keeps_a_parent_whose_descendant_matches(#[case] depths: &[usize]) {
    let frame = depth_frame(depths);
    let last = depths.len() - 1;
    let matches: Vec<bool> = (0..depths.len()).map(|index| index == last).collect();
    let kept = subtree_kept(&frame, &matches);
    assert!(
        kept[0],
        "the scan lost the top-level parent of a matching row"
    );
    assert!(
        !kept[last],
        "the scan folded the matching row's own match into its subtree fact"
    );
}

/// Contract (design D11): the draft's `Field` row commits the `Rename` act for
/// its own row, and the commit closes the draft.
#[test]
fn the_field_row_commit_sends_rename_for_its_row() {
    let (tx, rx) = mpsc::channel::<CoreInput>();
    let closed = Rc::new(Cell::new(false));
    let captured = Rc::clone(&closed);
    let mut vdom = VirtualDom::new_with_props(
        |(tx, captured): (mpsc::Sender<CoreInput>, Rc<Cell<bool>>)| {
            let states = use_hook(ListStates::new);
            let link = use_hook(move || CoreLink::new(tx));
            let id = list_id();
            let sink = ListSink::new(
                id.clone(),
                Callback::new(move |intent: GuiListIntent| link.list(intent)),
                Callback::new(|key: GuiRowKey| key),
            );
            let draft = RenameDraft {
                key: key(PLAYLIST),
                draft: DRAFT.to_owned(),
            };
            states.set_rename(&id, Some(draft.clone()));
            let mut rows = vec![ListRow::from_frame(field_row(), TreeExtra::None)];
            rename_cells(&mut rows, &draft, &states, &id, &sink);
            commit_of(&rows[0]).call(());
            captured.set(states.state(&id).rename.is_none());
            rsx! {}
        },
        (tx, captured),
    );
    vdom.rebuild_in_place();
    assert_eq!(
        sent_act(&rx),
        Some(GuiListAct::Rename(key(PLAYLIST), DRAFT.to_owned())),
        "the field row committed the wrong act"
    );
    assert!(closed.get(), "the commit left the draft open");
}
