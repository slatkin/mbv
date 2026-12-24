//! Headless tests of LIBRARY LIST's A to Z rail (design D6, task 13.29): a
//! letter's press scrolls the list to the first painted row under the letter,
//! so the rail's target is that row's key and never the letter heading above
//! it. The letter's face and the rail's geometry are the stylesheet's work, so
//! the rail's own test paints no letter and opens no window.
//!
//! A list under a non-name sort carries no rail at all: the frame side owns
//! that state (`gui_library_emby::projection`'s date-ordered list test).
//!
//! The Large List layout's painted structure (gui-library-first-layout design
//! D9, task 5.1) is the one test here that paints: the row model the level
//! builds carries the frame's layout, and the base's row host paints the
//! media-shaped art box and the one description line from it. The fixture is
//! the level's frame and the shared row host, with no window and no wait.

use std::sync::Arc;

use blitz_dom::Document as _;
use blitz_traits::shell::{ColorScheme, Viewport};
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};
use rstest::rstest;

use crate::bridge::frame::list::{
    GuiFactColumn, GuiLetterFrame, GuiLettersFrame, GuiListFrame, GuiListHeaderFrame,
    GuiListHeadingFrame, GuiListId, GuiListRefreshFrame, GuiListRowFrame, GuiListShape,
    GuiMetaKindFrame, GuiMetaSegmentFrame, GuiRowActionId, GuiRowActionsFrame, GuiRowCellsFrame,
    GuiRowKey, GuiRowMediaKind, GuiRowRole, GuiRowThumbFrame,
};
use crate::bridge::intent::GuiListIntent;
use crate::gui_core::GuiListLayout;
use crate::window::components::list::host::RowHost;
use crate::window::components::list::{ListRow, ListSink, RowState};
use crate::window::test_fixture::{marked_texts, marked_values, poll_until_idle};

use super::super::heights::library_heights;
use super::{RailEntry, painted_rows, rail_entries};

/// One letter heading, as a projection mints it: a `Heading` row titled with
/// the letter.
fn heading(letter: char) -> GuiListRowFrame {
    row(
        &format!("letter:{letter}"),
        &letter.to_string(),
        GuiRowRole::Heading,
    )
}

/// One row titled `title` under `key`, of the given role.
fn row(key: &str, title: &str, role: GuiRowRole) -> GuiListRowFrame {
    GuiListRowFrame {
        key: GuiRowKey::new(key),
        role,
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
            actions: Vec::new(),
            toggle: false,
        },
    }
}

/// The fixture's list: `A`'s heading and two rows, then `B`'s heading and one
/// row, with a rail whose `C` no row carries.
fn frame() -> GuiListFrame {
    GuiListFrame {
        id: GuiListId::new("library-list"),
        shape: GuiListShape::Flat,
        selected: None,
        header: Box::new(GuiListHeaderFrame {
            heading: GuiListHeadingFrame::Title("Audiobooks".to_owned()),
            sort: None,
            layout: None,
            columns: Vec::new(),
            choices: Vec::new(),
            filter: None,
            refresh: GuiListRefreshFrame::None,
            view_switch: None,
        }),
        rows: Arc::from([
            heading('A'),
            row("a-1", "Ancillary Justice", GuiRowRole::Leaf),
            row("a-2", "Aurora", GuiRowRole::Leaf),
            heading('B'),
            row("b-1", "Blindsight", GuiRowRole::Leaf),
        ]),
        letters: Some(GuiLettersFrame {
            letters: vec![
                GuiLetterFrame {
                    letter: 'A',
                    first: Some(GuiRowKey::new("a-1")),
                },
                GuiLetterFrame {
                    letter: 'B',
                    first: Some(GuiRowKey::new("b-1")),
                },
                GuiLetterFrame {
                    letter: 'C',
                    first: None,
                },
            ],
        }),
        notice: None,
        open_seed: None,
        reveal: None,
    }
}

/// Contract: a rail letter's press scrolls the list to the letter's heading,
/// so the heading rests at the top with its first row beneath it; a letter no
/// painted row carries is left out.
#[test]
fn a_rail_letter_press_targets_the_letter_heading() {
    let frame = frame();
    let letters = frame.letters.as_ref().expect("the fixture paints a rail");

    let entries = rail_entries(
        &painted_rows(&frame, "", 0.0),
        letters,
        GuiListLayout::Compact,
    );

    assert_eq!(
        entries,
        vec![
            RailEntry {
                letter: 'A',
                first: GuiRowKey::new("letter:A"),
            },
            RailEntry {
                letter: 'B',
                first: GuiRowKey::new("letter:B"),
            },
        ]
    );
}

/// The description the fixture's first item carries.
const DESCRIPTION: &str = "A ship, a crew, and a war that outlived them.";

/// The width the fixture's rows fit their Fact columns into, in logical pixels:
/// wide enough for the Date column at the Large layout's 96 px art box, and too
/// narrow for the Description column, which the layout drops before the fit.
const ROW_WIDTH: f32 = 500.0;

/// The Large layout's item row height, in logical pixels (design D9).
const LARGE_HEIGHT: f32 = 112.0;

/// One item row of the fixture: `title`, `description`, and its art thumb.
fn item(
    key: &str,
    title: &str,
    description: Option<&str>,
    art: GuiRowThumbFrame,
) -> GuiListRowFrame {
    let mut built = row(key, title, GuiRowRole::Leaf);
    built.description = description.map(str::to_owned);
    built.art = Some(art);
    built.columns = vec![
        Some(crate::bridge::frame::list::GuiMetaSegmentFrame {
            text: "2024".to_owned(),
            kind: crate::bridge::frame::list::GuiMetaKindFrame::Date,
        }),
        Some(crate::bridge::frame::list::GuiMetaSegmentFrame {
            text: DESCRIPTION.to_owned(),
            kind: crate::bridge::frame::list::GuiMetaKindFrame::Date,
        }),
    ];
    built
}

/// The Large layout's fixture: one heading, a video item with a description
/// whose image is still loading, and an audio item with no description and no
/// art source. The header names the Date and Description columns, so the fit
/// and the layout dropping the description are both painted.
fn large_frame() -> GuiListFrame {
    let mut frame = frame();
    frame.header = Box::new(GuiListHeaderFrame {
        heading: GuiListHeadingFrame::Title("Movies".to_owned()),
        sort: None,
        layout: Some(GuiListLayout::Large),
        columns: vec![GuiFactColumn::Date, GuiFactColumn::Description],
        choices: Vec::new(),
        filter: None,
        refresh: GuiListRefreshFrame::None,
        view_switch: None,
    });
    frame.letters = None;
    frame.rows = Arc::from([
        heading('A'),
        item(
            "a-1",
            "Ancillary Justice",
            Some(DESCRIPTION),
            GuiRowThumbFrame::Loading(GuiRowMediaKind::Video),
        ),
        item(
            "a-2",
            "Aurora",
            None,
            GuiRowThumbFrame::NoSource(GuiRowMediaKind::Audio),
        ),
    ]);
    frame
}

/// The root: the frame's painted rows through the base's row host, at the
/// Large layout's height.
fn large_rows() -> Element {
    let frame = large_frame();
    let mut rows = painted_rows(&frame, "", ROW_WIDTH).into_iter();
    rows.next().expect("the fixture paints its heading");
    let described = rows.next().expect("the fixture paints its video item");
    let bare = rows.next().expect("the fixture paints its audio item");
    let sink = ListSink::new(
        GuiListId::new("library-list"),
        Callback::new(|_: GuiListIntent| {}),
        Callback::new(|key: GuiRowKey| key),
    );
    let sender = sink.sender();
    rsx! {
        for row in [described, bare] {
            RowHost::<()> {
                row,
                state: RowState::default(),
                height: LARGE_HEIGHT,
                sender: sender.clone(),
            }
        }
    }
}

/// The fixture's document, after its first build settled.
fn large_document() -> DioxusDocument {
    let config = DocumentConfig {
        viewport: Some(Viewport::new(1200, 900, 1.0, ColorScheme::Dark)),
        ..DocumentConfig::default()
    };
    let mut doc = DioxusDocument::new(VirtualDom::new(large_rows), config);
    doc.initial_build();
    poll_until_idle(&mut doc);
    doc
}

/// Contract (gui-library-first-layout design D9, task 5.1): the Large layout
/// paints 112 px rows, a media-shaped art box on every thumb state — 64 × 96 px
/// for a video item and 96 × 96 px for an audio one — and one description line
/// under the title block's content on an item that carries a description, and
/// no description node on an item that carries none. The layout drops the
/// Description Fact column, whose line takes its place.
#[test]
fn a_large_row_paints_its_shaped_thumb_and_one_description_line() {
    let frame = large_frame();
    let heights = library_heights(&frame);
    assert_eq!(
        (heights.root, heights.leaf),
        (LARGE_HEIGHT, LARGE_HEIGHT),
        "the Large layout's item rows are not 112 px"
    );
    assert_eq!(
        (heights.heading, heights.spacer),
        (28.0, 20.0),
        "a heading or a spacer row changed height with the layout"
    );

    let doc = large_document();
    let boxes = marked_values(&doc, "data-list-thumb", "style");
    assert_eq!(
        boxes.len(),
        2,
        "each Large item row paints one art box: {boxes:?}"
    );
    assert!(
        boxes[0].contains("width: 64px") && boxes[0].contains("height: 96px"),
        "the video row's art box is not 64 × 96 px: {:?}",
        boxes[0]
    );
    assert!(
        boxes[1].contains("width: 96px") && boxes[1].contains("height: 96px"),
        "the audio row's art box is not 96 × 96 px: {:?}",
        boxes[1]
    );
    assert_eq!(
        marked_values(&doc, "data-list-thumb", "data-list-thumb"),
        vec!["loading".to_owned(), "none".to_owned()],
        "the fixture's art states changed"
    );

    assert_eq!(
        marked_texts(&doc, "data-list-description"),
        vec![DESCRIPTION.to_owned()],
        "the Large rows did not paint exactly the described item's one line"
    );
    assert_eq!(
        marked_values(&doc, "data-list-fact-column", "data-list-fact-column"),
        vec!["date".to_owned(), "date".to_owned()],
        "the Large layout painted a Description Fact column or dropped another"
    );
    assert!(
        marked_values(&doc, "data-list-title", "data-list-title").len() == 2,
        "the fixture's two item rows lost their titles"
    );
}

/// One Shows section row of the fixture: a top-level `Collection` row that
/// opens, carries its count in the trailing cell, and offers `actions` beside
/// its toggle.
fn section_row(actions: Vec<GuiRowActionId>) -> GuiListRowFrame {
    let mut built = row(
        "shows-section:favourites",
        "Favourites",
        GuiRowRole::Collection,
    );
    built.cells.trailing = Some(GuiMetaSegmentFrame {
        text: "2 favourites".to_owned(),
        kind: GuiMetaKindFrame::Count,
    });
    built.expandable = true;
    built.hover_actions = GuiRowActionsFrame {
        actions,
        toggle: true,
    };
    built
}

/// A document whose root runs one section row through the base's row host.
fn section_document(actions: Vec<GuiRowActionId>) -> DioxusDocument {
    let mut doc = DioxusDocument::new(
        VirtualDom::new_with_props(
            |actions: Vec<GuiRowActionId>| {
                // The sink is the level's, so it is made where a level makes one.
                let sink = ListSink::new(
                    GuiListId::new("shows:0:tree"),
                    Callback::new(|_: GuiListIntent| {}),
                    Callback::new(|key: GuiRowKey| key),
                );
                rsx! {
                    RowHost::<()> {
                        row: ListRow::from_frame(section_row(actions), ()),
                        state: RowState::default(),
                        height: LARGE_HEIGHT,
                        sender: sink.sender(),
                    }
                }
            },
            actions,
        ),
        DocumentConfig::default(),
    );
    doc.initial_build();
    poll_until_idle(&mut doc);
    doc
}

/// The `style` of the one painted row host.
fn host_style(doc: &DioxusDocument) -> String {
    let dom = doc.inner();
    let host = dom
        .query_selector(".row-hover-host")
        .expect("the selector is valid")
        .expect("the row host paints");
    dom.get_node(host)
        .and_then(|node| node.attr("style".into()))
        .unwrap_or_default()
        .to_owned()
}

/// Contract (user request 2026-12-14): a flat Library row takes the tree root
/// row's style, so a row reads alike on every screen: no divider under it, the
/// shared 14 px inset, and the tree's mono 11 px meta in its grey.
#[test]
fn a_flat_row_paints_the_tree_root_rows_style() {
    let doc = section_document(Vec::new());

    let host = host_style(&doc);
    assert!(
        host.contains("--row-divider: 0px;"),
        "the flat row paints a divider: {host:?}"
    );
    let button = marked_values(&doc, "data-list-row", "style");
    assert!(
        button[0].contains("padding: 0 14px;") && !button[0].contains("border-bottom"),
        "the flat row box is not the tree root's: {button:?}"
    );
    assert_eq!(
        marked_values(&doc, "data-list-trailing", "style"),
        vec!["font-size: 11px; color: var(--ef-grey0);".to_owned()],
        "the flat row's meta is not the tree's"
    );
}

/// Contract (user bug report): a section row's count stays in view while the
/// pointer rests on the row. A row whose only hover control is its toggle keeps
/// the visible trail class and moves the control clear of the count
/// (`--row-hover-end`); a row with actions of its own still covers the trailing
/// text, as the shared hover look has it do.
#[rstest]
#[case::only_the_toggle(Vec::new(), false)]
#[case::with_actions(vec![GuiRowActionId::Play], true)]
fn a_section_row_keeps_its_count_clear_of_its_hover_controls(
    #[case] actions: Vec<GuiRowActionId>,
    #[case] covered: bool,
) {
    let doc = section_document(actions);

    assert_eq!(
        marked_texts(&doc, "data-list-trailing"),
        vec!["2 favourites".to_owned()],
        "the section row keeps its count painted"
    );
    let classes = marked_values(&doc, "data-list-trailing", "class");
    assert_eq!(
        classes[0].contains("row-hover-trail"),
        covered,
        "the trail hid under the hover controls it does not have: {classes:?}"
    );
    let style = host_style(&doc);
    assert_eq!(
        style.contains("--row-hover-end:"),
        !covered,
        "the hover controls were not placed clear of the kept count: {style:?}"
    );
}

/// The list an OPDS catalog mints (change `add-opds-ebook-reader`, design D4):
/// one book row per result, under a field that searches the catalog.
fn searched_frame(value: Option<&str>) -> GuiListFrame {
    let mut frame = frame();
    frame.rows = Arc::from([
        row("book-1", "Dune", GuiRowRole::Leaf),
        row("book-2", "Emma", GuiRowRole::Leaf),
    ]);
    frame.letters = None;
    frame.header.filter = Some(crate::bridge::frame::list::GuiListFilterFrame {
        placeholder: "Search books".to_owned(),
        label: "Search books".to_owned(),
        search: true,
        value: value.map(ToOwned::to_owned),
    });
    frame
}

/// Contract (design D4, *Inline search*): a server-backed list paints every row
/// the catalog answered, even while its field holds text — the catalog already
/// narrowed them, so the window narrows nothing itself. A list whose field is
/// its own keeps narrowing, as every Library list does.
#[rstest]
#[case::server_backed(Some("dune"), Some("dune"), 2)]
#[case::server_backed_with_a_stale_box(Some("dune"), Some("nothing matches"), 2)]
#[case::local_filter(None, Some("dune"), 1)]
fn a_server_backed_search_paints_every_row_the_catalog_sent(
    #[case] value: Option<&str>,
    #[case] filter: Option<&str>,
    #[case] painted: usize,
) {
    let mut frame = searched_frame(value);
    if value.is_none() {
        frame
            .header
            .filter
            .as_mut()
            .expect("the fixture paints a field")
            .search = false;
    }
    let filter = filter.expect("the fixture types into the field");
    let rows = painted_rows(&frame, filter, 800.0);
    assert_eq!(
        rows.len(),
        painted,
        "a server-backed list narrows nothing: {rows:?}"
    );
}
