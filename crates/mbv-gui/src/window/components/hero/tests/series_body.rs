//! The look a Hero body's sections paint (change `shows-hero-season-sections`
//! design D4, D6): the frame's own `section_rows` names the look, so a Music
//! track list's body paints the `Tracklist` look and a Shows series' body the
//! `Seasons` one. The looks' stylesheet values are the stylesheet's work, so no
//! test opens a window, sleeps, or reaches the core.

use super::*;

use crate::bridge::frame::list::{
    GuiListRowFrame, GuiRowActionsFrame, GuiRowCellsFrame, GuiRowRole,
};

/// The series body's identity: the list whose sections the fixture's Hero
/// paints.
const SERIES_BODY: &str = "series-body";

/// One row of the body: a season header over the episode under it.
fn section_row(key: &str, role: GuiRowRole, expandable: bool) -> GuiListRowFrame {
    GuiListRowFrame {
        key: GuiRowKey::new(key),
        role,
        expandable,
        art: None,
        cells: GuiRowCellsFrame {
            facts: Vec::new(),
            number: None,
            subtitle: None,
            title: key.to_owned(),
            trailing: None,
        },
        columns: Vec::new(),
        depth: 0,
        description: None,
        hover_actions: GuiRowActionsFrame {
            actions: Vec::new(),
            toggle: false,
        },
        play: None,
        playing: false,
        span: None,
    }
}

/// A series Hero whose body is one season section over its episode, stating the
/// rows its sections hold as `rows`. The heading carries no title, so the body
/// paints bare and the level's look reaches the document.
fn series(rows: GuiSectionRowsFrame) -> GuiHeroFrame {
    GuiHeroFrame {
        body: GuiHeroBodyFrame::Tracklist {
            list: GuiListFrame {
                id: GuiListId::new(SERIES_BODY),
                rows: vec![
                    section_row("shows-season:1", GuiRowRole::Heading, true),
                    section_row("ep-1", GuiRowRole::Leaf, false),
                ]
                .into(),
                ..body_with(GuiListHeadingFrame::Title(String::new()))
            },
            sections_landed: true,
            section_seed: None,
            section_rows: rows,
        },
        ..hero()
    }
}

/// Contract (change `shows-hero-season-sections` design D4, D6): the body's
/// `section_rows` decides the look — a Shows season's detailed rows paint the
/// `Seasons` look's root mark, and a Music track list's plain rows keep the
/// `Tracklist` one.
#[test]
fn the_frames_section_rows_name_the_bodys_look() {
    let seasons = Fixture::built(series(GuiSectionRowsFrame::Detailed));
    assert_eq!(
        attribute_values(&seasons.doc, "data-workspace-seasons"),
        [String::new()],
        "a series body did not paint the Seasons look"
    );
    assert!(
        attribute_values(&seasons.doc, "data-workspace-tracklist").is_empty(),
        "a series body painted the Tracklist look"
    );

    let tracklist = Fixture::built(series(GuiSectionRowsFrame::Plain));
    assert_eq!(
        attribute_values(&tracklist.doc, "data-workspace-tracklist"),
        [String::new()],
        "a Music body did not paint the Tracklist look"
    );
    assert!(
        attribute_values(&tracklist.doc, "data-workspace-seasons").is_empty(),
        "a Music body painted the Seasons look"
    );
}
