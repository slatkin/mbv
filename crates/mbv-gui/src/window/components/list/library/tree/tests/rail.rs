//! Headless tests of TREE's rail scope (`tree-accordion-library-roots` design
//! D7, spec "The letter rail shows inside the open collection only"): the region
//! of painted rows the rail covers, read from the cached rows, their layout, the
//! painted open facts, and the scroll offset. No test paints a list, opens a
//! window, or waits.

use std::collections::HashMap;

use crate::bridge::frame::list::{GuiLetterFrame, GuiLettersFrame, GuiRowKey, GuiRowRole};
use crate::gui_core::GuiListLayout;
use crate::window::components::list::ListRow;
use crate::window::components::list::library::rows::{
    RailEntry, opening_rail_entries, rail_entries,
};
use crate::window::components::list::viewport::{RowHeights, RowLayout};

use super::super::TreeExtra;
use super::super::pinned::rail_region;
use super::{key, role_row};

/// The height every row of the rail fixture paints at, in logical pixels: the
/// scope's arithmetic is the layout's, so a uniform row keeps the offsets exact.
const ROW_HEIGHT: f32 = 20.0;

/// The collections of the rail fixture and their artists, in catalog order.
const COLLECTIONS: [(&str, [(&str, &str); 2]); 2] = [
    ("Jazz", [("A", "Alice"), ("D", "Dizzy")]),
    ("Soul", [("B", "Billie"), ("B", "Brooks")]),
];

/// One painted row of the rail fixture: `name` at `depth` with `role`, opening
/// when `expandable`.
fn row(
    name: &str,
    role: GuiRowRole,
    depth: usize,
    expandable: bool,
) -> ListRow<GuiRowKey, TreeExtra> {
    ListRow::from_frame(role_row(name, role, depth, expandable), TreeExtra::None)
}

/// One letter heading of the rail fixture at `depth`: keyed after its letter and
/// titled with it, as the Music frame sends one.
fn heading(letter: &str, depth: usize) -> ListRow<GuiRowKey, TreeExtra> {
    let mut frame = role_row(
        &format!("letter:{letter}"),
        GuiRowRole::Heading,
        depth,
        false,
    );
    frame.cells.title = letter.to_owned();
    ListRow::from_frame(frame, TreeExtra::None)
}

/// The fixture with `open`'s collections open: every collection's own row, in
/// catalog order, and the letter headings and artist roots of the open ones
/// under it — the rows a Music tree paints (design D5).
fn fixture(open: &[&str]) -> (Vec<ListRow<GuiRowKey, TreeExtra>>, HashMap<GuiRowKey, bool>) {
    let mut rows = Vec::new();
    let mut facts = HashMap::new();
    for (collection, artists) in COLLECTIONS {
        let is_open = open.contains(&collection);
        rows.push(row(collection, GuiRowRole::Collection, 0, true));
        facts.insert(key(collection), is_open);
        if !is_open {
            continue;
        }
        for (letter, artist) in artists {
            rows.push(heading(letter, 1));
            rows.push(row(
                &format!("{}:{artist}", collection.to_lowercase()),
                GuiRowRole::Root,
                1,
                true,
            ));
        }
    }
    (rows, facts)
}

/// The rows the fixture's scope covers with `open` open, keyed by row, scrolled
/// to `top`: `None` where the list paints no rail.
fn scope(open: &[&str], top: f32) -> Option<Vec<String>> {
    let (rows, facts) = fixture(open);
    let layout = RowLayout::new(&rows, RowHeights::uniform(ROW_HEIGHT));
    rail_region(&rows, &facts, &layout, top).map(|region| {
        region
            .iter()
            .map(|row| row.key.as_str().to_owned())
            .collect()
    })
}

/// The rail's letters: A to D, the set the Music frame sends.
fn letters() -> GuiLettersFrame {
    GuiLettersFrame {
        opens: false,
        letters: ['A', 'B', 'C', 'D']
            .into_iter()
            .map(|letter| GuiLetterFrame {
                letter,
                first: None,
            })
            .collect(),
    }
}

/// The rail entries the fixture's letters carry with `open` open, scrolled to
/// `top`: each letter and the row a press scrolls to, `None` where the list
/// paints no rail.
fn entries(open: &[&str], top: f32) -> Option<Vec<RailEntry>> {
    let (rows, facts) = fixture(open);
    let layout = RowLayout::new(&rows, RowHeights::uniform(ROW_HEIGHT));
    rail_region(&rows, &facts, &layout, top)
        .map(|region| rail_entries(region, &letters(), GuiListLayout::Compact))
}

/// Contract (design D7, spec "No collection is open"): a tree with collection
/// rows and no open collection paints no rail.
#[test]
fn a_tree_with_no_open_collection_paints_no_rail() {
    assert_eq!(
        scope(&[], 0.0),
        None,
        "the rail showed with every collection closed"
    );
}

/// Contract (design D7, spec "The view is inside an open collection"): the rail
/// covers the open collection's own rows alone, so a press cannot reach another
/// collection. The fixture puts Jazz at 0 to 100 and Soul's row at 100.
#[test]
fn the_view_inside_an_open_collection_covers_that_collection_alone() {
    assert_eq!(
        scope(&["Jazz"], 30.0),
        Some(
            ["Jazz", "letter:A", "jazz:Alice", "letter:D", "jazz:Dizzy",]
                .map(str::to_owned)
                .to_vec()
        ),
        "the rail did not cover the open collection's own region"
    );
}

/// Contract (design D7): the open collection's own row being first in view is
/// inside it, so its rail shows and covers that collection's region.
#[test]
fn the_open_collections_own_row_in_view_covers_its_region() {
    let covered = scope(&["Jazz"], 0.0).unwrap_or_default();
    assert_eq!(
        covered.first().map(String::as_str),
        Some("Jazz"),
        "the open collection's own row in view lost its rail"
    );
}

/// Contract (design D7, spec "The view is above the open collection"): an open
/// collection that is not the first one keeps its rail while a closed
/// collection's row is first in view.
#[test]
fn an_open_collection_below_a_closed_one_keeps_its_rail() {
    assert_eq!(
        scope(&["Soul"], 0.0)
            .unwrap_or_default()
            .first()
            .map(String::as_str),
        Some("Soul"),
        "the rail did not cover the open collection below the first row"
    );
}

/// Contract (design D7): a tree with no collection row keeps the rail a
/// name-sorted list paints, over every row it has.
#[test]
fn a_tree_without_collection_rows_covers_every_painted_row() {
    let rows = vec![
        heading("A", 0),
        row("artist:Alice", GuiRowRole::Root, 0, true),
        heading("D", 0),
        row("artist:Dizzy", GuiRowRole::Root, 0, true),
    ];
    let layout = RowLayout::new(&rows, RowHeights::uniform(ROW_HEIGHT));
    let covered: Option<Vec<String>> =
        rail_region(&rows, &HashMap::new(), &layout, 0.0).map(|region| {
            region
                .iter()
                .map(|row| row.key.as_str().to_owned())
                .collect()
        });
    assert_eq!(
        covered,
        Some(
            ["letter:A", "artist:Alice", "letter:D", "artist:Dizzy"]
                .map(str::to_owned)
                .to_vec()
        ),
        "a tree with no collection row lost the rows its rail covers"
    );
}

/// Contract (design D7, spec "The view is inside an open collection"): the
/// letters cover the open collection's artists alone, so a letter without one is
/// left out and the others scroll to that collection's own letter headings.
#[test]
fn the_letters_cover_the_open_collections_artists_alone() {
    assert_eq!(
        entries(&["Jazz"], 30.0),
        Some(vec![
            RailEntry {
                letter: 'A',
                first: key("letter:A"),
            },
            RailEntry {
                letter: 'D',
                first: key("letter:D"),
            },
        ]),
        "the letters did not cover the open collection's artists alone"
    );
}

/// Contract (the Shows tree): a rail whose letters name top-level rows offers
/// each letter that has a row while every row is closed, so one press reaches a
/// letter from any place; a letter with no row is left out.
#[test]
fn a_rail_that_opens_rows_offers_each_letter_with_a_row_while_all_are_closed() {
    let (rows, _) = fixture(&[]);
    let letters = GuiLettersFrame {
        opens: true,
        letters: [('J', Some("Jazz")), ('Q', None), ('S', Some("Soul"))]
            .into_iter()
            .map(|(letter, first)| GuiLetterFrame {
                letter,
                first: first.map(key),
            })
            .collect(),
    };

    let offered: Vec<char> = opening_rail_entries(&rows, &letters)
        .iter()
        .map(|entry| entry.letter)
        .collect();

    assert_eq!(offered, ['J', 'S']);
}
