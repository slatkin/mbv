//! Headless tests of TREE's painted structure (change
//! `tree-list-visual-hierarchy` design D1, D2, D6, D7): the inset a root, a
//! branch, and a leaf indent by, the well's segment and its 14 px swatch, the
//! facts beside the title, and the chevron and divider none of them paints. Each
//! test mounts one row through the shared row host and reads the painted
//! document, so no window opens and nothing waits.

use blitz_dom::Document as _;
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};

use crate::bridge::frame::list::{
    GuiFactColumn, GuiHomeRowStateFrame, GuiMetaKindFrame, GuiMetaSegmentFrame, GuiRowKey,
    GuiRowRole,
};
use crate::bridge::intent::GuiListIntent;
use crate::window::components::list::host::RowHost;
use crate::window::components::list::row::{FactColumnCell, WellEdge};
use crate::window::components::list::{ListRow, ListSink, RowState};
use crate::window::test_fixture::{attribute_values, marked_values, poll_until_idle};

use super::super::super::fact_columns::row_column;
use crate::window::components::list::geometry::TREE_ROOT_ROW_HEIGHT;

use super::super::geometry::{TREE_BRANCH_ROW_HEIGHT, TREE_LEAF_ROW_HEIGHT};
use super::super::{TreeExtra, WellInset};
use super::{list_id, role_row};

/// A tree root's row: the row the tree's level 1 paints, with the inset fact
/// the walk records on it.
fn root_row(inset: WellInset, name: &str) -> ListRow<GuiRowKey, TreeExtra> {
    let frame = role_row(name, GuiRowRole::Root, 1, true);
    ListRow::from_frame(
        frame,
        TreeExtra::Item {
            sibling: None,
            well: None,
            inset,
            under_branch: false,
            icon: None,
        },
    )
}

/// The tree's two kinds of root in one host: the row under a band, and the row
/// of a tree that has no band.
fn roots_root() -> Element {
    let sink = ListSink::new(
        list_id(),
        Callback::new(|_: GuiListIntent| {}),
        Callback::new(|key: GuiRowKey| key),
    );
    rsx! {
        div {
            RowHost::<TreeExtra> {
                row: root_row(WellInset::Banded, "show"),
                state: RowState::default(),
                height: TREE_ROOT_ROW_HEIGHT,
                sender: sink.sender(),
            }
            RowHost::<TreeExtra> {
                row: root_row(WellInset::Top, "playlist"),
                state: RowState::default(),
                height: TREE_ROOT_ROW_HEIGHT,
                sender: sink.sender(),
            }
        }
    }
}

/// The painted roots, after their first build settled.
fn roots_document() -> DioxusDocument {
    let mut doc = DioxusDocument::new(VirtualDom::new(roots_root), DocumentConfig::default());
    doc.initial_build();
    poll_until_idle(&mut doc);
    doc
}

/// The `style` of every painted row button of `role`, in document order.
fn row_button_styles(doc: &DioxusDocument, role: &str) -> Vec<String> {
    let dom = doc.inner();
    let selector = format!("[data-list-row=\"{role}\"]");
    let buttons = dom
        .query_selector_all(&selector)
        .expect("the selector is valid");
    buttons
        .into_iter()
        .map(|id| {
            dom.get_node(id)
                .and_then(|node| node.attr("style".into()))
                .unwrap_or_default()
                .to_owned()
        })
        .collect()
}

/// Contract (change `tree-list-visual-hierarchy` design D1, D2, D6): a root
/// indents by its own inset — 30 px under a band, 14 px at depth 0 — and no root
/// paints a divider.
#[test]
fn a_root_indents_by_its_inset_and_paints_no_divider() {
    let styles = row_button_styles(&roots_document(), "root");
    assert_eq!(styles.len(), 2, "the tree painted no pair of root rows");
    assert!(
        styles[0].contains("padding: 0 14px 0 30px;"),
        "the root under a band painted no level-1 indent: {}",
        styles[0]
    );
    assert!(
        styles[1].contains("padding: 0 14px 0 14px;"),
        "the depth-0 root painted no tree inset: {}",
        styles[1]
    );
    assert!(
        styles.iter().all(|style| !style.contains("border-bottom")),
        "a root painted a divider: {styles:?}"
    );
}

/// A branch's row: an open season carrying its year and its episode count, as
/// the projection mints one, under a band.
fn branch_row() -> ListRow<GuiRowKey, TreeExtra> {
    let mut frame = role_row("Season one", GuiRowRole::Branch, 1, true);
    frame.cells.subtitle = Some("1998".to_owned());
    frame.cells.facts = vec![GuiMetaSegmentFrame {
        text: "12 episodes".to_owned(),
        kind: GuiMetaKindFrame::Count,
    }];
    ListRow::from_frame(
        frame,
        TreeExtra::Item {
            sibling: Some(0),
            well: Some(WellEdge::Only),
            inset: WellInset::Banded,
            under_branch: false,
            icon: None,
        },
    )
}

/// The branch through the shared row host, with the branch painter painting it:
/// the tree's level, one row.
fn branch_root() -> Element {
    let sink = ListSink::new(
        list_id(),
        Callback::new(|_: GuiListIntent| {}),
        Callback::new(|key: GuiRowKey| key),
    );
    rsx! {
        RowHost::<TreeExtra> {
            row: branch_row(),
            state: RowState {
                open: Some(true),
                ..RowState::default()
            },
            height: TREE_BRANCH_ROW_HEIGHT,
            sender: sink.sender(),
        }
    }
}

/// The painted branch, after its first build settled.
fn branch_document() -> DioxusDocument {
    let mut doc = DioxusDocument::new(VirtualDom::new(branch_root), DocumentConfig::default());
    doc.initial_build();
    poll_until_idle(&mut doc);
    doc
}

/// The `style` of the painted node `selector` names.
fn painted_style(doc: &DioxusDocument, selector: &str) -> String {
    let dom = doc.inner();
    let node = dom
        .query_selector(selector)
        .expect("the selector is valid")
        .expect("the row paints the node");
    dom.get_node(node)
        .and_then(|node| node.attr("style".into()))
        .unwrap_or_default()
        .to_owned()
}

/// The `class` of the painted node `selector` names.
fn painted_class(doc: &DioxusDocument, selector: &str) -> String {
    let dom = doc.inner();
    let node = dom
        .query_selector(selector)
        .expect("the selector is valid")
        .expect("the row paints the node");
    dom.get_node(node)
        .and_then(|node| node.attr("class".into()))
        .unwrap_or_default()
        .to_owned()
}

/// The `style` of every box above the painted `selector`, nearest first: the
/// strip is the box the row's button sits in, whatever the painter nests there.
fn ancestor_styles(doc: &DioxusDocument, selector: &str) -> Vec<String> {
    let dom = doc.inner();
    let Ok(Some(start)) = dom.query_selector(selector) else {
        return Vec::new();
    };
    let mut styles = Vec::new();
    let mut above = dom.get_node(start).and_then(|node| node.parent);
    while let Some(id) = above {
        let Some(node) = dom.get_node(id) else {
            break;
        };
        if let Some(style) = node.attr("style".into()) {
            styles.push(style.to_owned());
        }
        above = node.parent;
    }
    styles
}

/// Whether the painted nodes `selector` and `other` are children of one box.
fn share_a_box(doc: &DioxusDocument, selector: &str, other: &str) -> bool {
    let dom = doc.inner();
    let parent_of = |selector: &str| -> Option<blitz_dom::NodeId> {
        dom.query_selector(selector)
            .ok()
            .flatten()
            .and_then(|id| dom.get_node(id))
            .and_then(|node| node.parent)
    };
    match (parent_of(selector), parent_of(other)) {
        (Some(box_id), Some(other_box)) => box_id == other_box,
        _ => false,
    }
}

/// Contract (change `tree-list-visual-hierarchy` design D2, D7): a branch paints
/// one line of the well — a strip at its root's inset, the well's segment inside
/// it, and the 14 px swatch, the title, and the facts on that one line — with no
/// state chevron and no divider.
#[test]
fn a_branch_paints_its_well_line_with_no_chevron_or_divider() {
    let doc = branch_document();
    assert_eq!(
        marked_values(&doc, "data-tree-well", "data-tree-well"),
        vec!["only".to_owned()],
        "the branch painted no well segment of its own"
    );
    assert!(
        painted_style(&doc, "[data-tree-well]").contains("height: 34px;"),
        "the well's segment did not hold the row and the well's floor padding"
    );
    assert_eq!(
        attribute_values(&doc, "data-tree-swatch"),
        vec!["1".to_owned()],
        "the branch painted no swatch"
    );
    assert!(
        painted_style(&doc, "[data-tree-swatch]").contains("width: 14px; height: 14px;"),
        "the swatch is not the well's 14 px square"
    );
    assert!(
        share_a_box(&doc, "[data-list-title]", "[data-list-facts]"),
        "the title and the facts did not paint on one line"
    );
    assert_eq!(
        marked_values(&doc, "data-list-facts", "data-list-facts"),
        vec!["1998 · 12 episodes".to_owned()],
        "the branch painted no facts line"
    );
    assert!(
        painted_class(&doc, "[data-list-facts]").contains("truncate"),
        "the facts line does not cut with an ellipsis"
    );
    assert!(
        painted_style(&doc, "[data-list-facts]")
            .contains("flex-shrink: 1; min-width: 0; max-width: 50%;"),
        "the facts line does not give way to the title"
    );
    let strip = ancestor_styles(&doc, "[data-list-row=\"branch\"]");
    assert!(
        strip
            .iter()
            .any(|style| style.contains("padding: 4px 0 4px 30px")
                && style.contains("background: var(--ef-bg0)")),
        "the strip did not start at its root's inset: {strip:?}"
    );
    assert!(
        matches!(doc.inner().query_selector("svg"), Ok(None)),
        "the branch painted a state chevron"
    );
    assert!(
        !painted_style(&doc, "[data-list-row=\"branch\"]").contains("border-bottom"),
        "the branch painted a divider"
    );
}

/// A leaf's row: an episode under a branch when `under_branch`, and the item
/// directly under a root otherwise, both in a well run of their own.
fn leaf_row(under_branch: bool, name: &str) -> ListRow<GuiRowKey, TreeExtra> {
    let depth = if under_branch { 2 } else { 1 };
    ListRow::from_frame(
        role_row(name, GuiRowRole::Leaf, depth, false),
        TreeExtra::Item {
            sibling: None,
            well: Some(WellEdge::Only),
            inset: WellInset::Banded,
            under_branch,
            icon: None,
        },
    )
}

/// The tree's two kinds of leaf in one host: the episode under a branch, and the
/// item directly under a root.
fn leaves_root() -> Element {
    let sink = ListSink::new(
        list_id(),
        Callback::new(|_: GuiListIntent| {}),
        Callback::new(|key: GuiRowKey| key),
    );
    rsx! {
        div {
            RowHost::<TreeExtra> {
                row: leaf_row(true, "Episode one"),
                state: RowState::default(),
                height: TREE_LEAF_ROW_HEIGHT,
                sender: sink.sender(),
            }
            RowHost::<TreeExtra> {
                row: leaf_row(false, "Item"),
                state: RowState::default(),
                height: TREE_LEAF_ROW_HEIGHT,
                sender: sink.sender(),
            }
        }
    }
}

/// The painted leaves, after their first build settled.
fn leaves_document() -> DioxusDocument {
    let mut doc = DioxusDocument::new(VirtualDom::new(leaves_root), DocumentConfig::default());
    doc.initial_build();
    poll_until_idle(&mut doc);
    doc
}

/// Contract (change `tree-list-visual-hierarchy` design D2, D7): a leaf under a
/// branch indents one swatch step (24 px) past the well's own 14 px inset, and a
/// leaf directly under a root keeps the well's inset.
#[test]
fn a_leaf_indents_under_a_branch_and_not_under_a_root() {
    let styles = row_button_styles(&leaves_document(), "leaf");
    assert_eq!(styles.len(), 2, "the tree painted no pair of leaf rows");
    assert!(
        styles[0].contains("padding: 0 14px 0 38px;"),
        "the leaf under a branch painted no swatch indent: {}",
        styles[0]
    );
    assert!(
        styles[1].contains("padding: 0 14px 0 14px;"),
        "the leaf under a root painted no well inset: {}",
        styles[1]
    );
}

/// Contract (change `movies-grouped-tree-view` design D5): a root that carries
/// Fact column cells paints each cell's box between its title and its trail,
/// and a root that carries none paints none.
#[test]
fn a_root_paints_its_fact_columns_between_the_title_and_the_trail() {
    let mut with_columns = root_row(WellInset::Banded, "show");
    with_columns.fact_columns = vec![FactColumnCell {
        column: row_column(GuiFactColumn::Year),
        value: None,
    }];
    let doc = root_document(with_columns);

    assert_eq!(
        attribute_values(&doc, "data-list-fact-column"),
        ["year"],
        "the root did not paint its Fact column cell"
    );
    let bare = root_document(root_row(WellInset::Banded, "show"));
    assert!(
        attribute_values(&bare, "data-list-fact-column").is_empty(),
        "a root with no cells painted a Fact column"
    );
}

/// One root row through the shared row host, after its first build settled.
fn root_document(row: ListRow<GuiRowKey, TreeExtra>) -> DioxusDocument {
    let mut doc = DioxusDocument::new(
        VirtualDom::new_with_props(
            |row: ListRow<GuiRowKey, TreeExtra>| {
                let sink = ListSink::new(
                    list_id(),
                    Callback::new(|_: GuiListIntent| {}),
                    Callback::new(|key: GuiRowKey| key),
                );
                rsx! {
                    RowHost::<TreeExtra> {
                        row,
                        state: RowState::default(),
                        height: TREE_ROOT_ROW_HEIGHT,
                        sender: sink.sender(),
                    }
                }
            },
            row,
        ),
        DocumentConfig::default(),
    );
    doc.initial_build();
    poll_until_idle(&mut doc);
    doc
}

/// Contract: a playing tree row paints the animated playing mark — replacing
/// the number inside its number cell on a numbered leaf, and before the title
/// on an unnumbered leaf or root row.
#[test]
fn a_playing_tree_row_paints_playing_bars_in_its_number_cell_or_before_its_title() {
    let mut numbered_leaf = leaf_row(false, "trk-1");
    numbered_leaf.cells.number = Some("3".to_owned());
    numbered_leaf.playing = true;
    let numbered_doc = root_document(numbered_leaf);
    assert_eq!(
        numbered_doc
            .inner()
            .query_selector_all("[data-list-playing] [data-list-number] .playing-bars")
            .expect("the selector is valid")
            .len(),
        1,
        "a numbered tree leaf replaces its number with the playing bars mark"
    );

    let mut unnumbered_leaf = leaf_row(false, "pl-1");
    unnumbered_leaf.cells.number = None;
    unnumbered_leaf.playing = true;
    let unnumbered_doc = root_document(unnumbered_leaf);
    assert_eq!(
        unnumbered_doc
            .inner()
            .query_selector_all("[data-list-playing] .playing-bars")
            .expect("the selector is valid")
            .len(),
        1,
        "an unnumbered tree leaf paints the playing bars mark before its title"
    );

    let mut playing_root = root_row(WellInset::Banded, "movie-1");
    playing_root.playing = true;
    let root_doc = root_document(playing_root);
    assert_eq!(
        root_doc
            .inner()
            .query_selector_all("[data-list-playing] .playing-bars")
            .expect("the selector is valid")
            .len(),
        1,
        "a playing tree root row paints the playing bars mark before its title"
    );
}

/// The painted play mark and title markers of a root row, in document order:
/// `"mark"` for the play mark, `"title"` for the title.
fn root_markers(doc: &DioxusDocument) -> Vec<&'static str> {
    let dom = doc.inner();
    dom.query_selector_all("[data-play-mark], [data-list-title]")
        .expect("the selector is valid")
        .into_iter()
        .map(|id| {
            let has_mark = dom
                .get_node(id)
                .and_then(|node| node.attr("data-play-mark".into()))
                .is_some();
            if has_mark { "mark" } else { "title" }
        })
        .collect()
}

/// Contract (change `tree-list-visual-hierarchy` design D6, episode tray): a
/// banded root that carries a play state paints its play mark before its title,
/// and a banded root with no play state paints no play mark.
#[test]
fn a_banded_root_with_a_play_state_paints_its_mark_before_its_title() {
    let mut episode = root_row(WellInset::Banded, "episode-1");
    episode.play = Some(GuiHomeRowStateFrame::Played);
    let episode_doc = root_document(episode);
    assert_eq!(
        root_markers(&episode_doc),
        ["mark", "title"],
        "a banded root with a play state paints its play mark before its title"
    );

    let plain_doc = root_document(root_row(WellInset::Banded, "show"));
    assert!(
        attribute_values(&plain_doc, "data-play-mark").is_empty(),
        "a banded root with no play state paints no play mark"
    );
}
