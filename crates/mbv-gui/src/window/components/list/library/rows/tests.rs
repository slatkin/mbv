//! Headless tests of LIBRARY LIST's A to Z rail (design D6, task 13.29): a
//! letter's press scrolls the list to the first painted row under the letter,
//! so the rail's target is that row's key and never the letter heading above
//! it. The letter's face and the rail's geometry are the stylesheet's work, so
//! no test here paints a letter, opens a window, or waits.
//!
//! A list under a non-name sort carries no rail at all: the frame side owns
//! that state (`gui_library_emby::projection`'s date-ordered list test).

use std::sync::Arc;

use crate::bridge::frame::list::{
    GuiLetterFrame, GuiLettersFrame, GuiListFrame, GuiListHeaderFrame, GuiListHeadingFrame,
    GuiListId, GuiListRefreshFrame, GuiListRowFrame, GuiListShape, GuiRowActionsFrame,
    GuiRowCellsFrame, GuiRowKey, GuiRowRole,
};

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
            expand_all: false,
            collapse_all: false,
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
    }
}

/// Contract: a rail letter's press scrolls the list to the letter's heading,
/// so the heading rests at the top with its first row beneath it; a letter no
/// painted row carries stays disabled.
#[test]
fn a_rail_letter_press_targets_the_letter_heading() {
    let frame = frame();
    let letters = frame.letters.as_ref().expect("the fixture paints a rail");

    let entries = rail_entries(&painted_rows(&frame, "", 0.0), letters);

    assert_eq!(
        entries,
        vec![
            RailEntry {
                letter: 'A',
                first: Some(GuiRowKey::new("letter:A")),
            },
            RailEntry {
                letter: 'B',
                first: Some(GuiRowKey::new("letter:B")),
            },
            RailEntry {
                letter: 'C',
                first: None,
            },
        ]
    );
}
