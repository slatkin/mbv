//! A season's open block (change `shows-hero-season-sections` design D5): the
//! `Seasons` body's open header paints the season's own image, its overview,
//! and its facts under its title line, the level adds the block's height to
//! that one row, and neither the block nor the row's own controls toggle the
//! section. The paint is the painter's work, so no test opens a window or
//! sleeps.

use super::*;

use crate::art::{GuiArtRef, art_url};
use crate::bridge::frame::list::{
    GuiMetaKindFrame, GuiMetaSegmentFrame, GuiRowMediaKind, GuiRowThumbFrame,
};

use crate::window::components::list::workspace::heights::SECTION_HEADER_HEIGHT;
use crate::window::components::list::workspace::section_header::SECTION_BLOCK_HEIGHT;

/// The season the fixture paints open, and the season that stays closed beside
/// it.
const SEASON: &str = "Season 1";
const NEXT_SEASON: &str = "Season 2";

/// The open season's overview, which its block paints cut to its box.
const OVERVIEW: &str = "The colony's first winter, told from the far shore.";

/// The season's art: one portrait poster, as the Service names a Season's own
/// image.
fn season_art() -> GuiRowThumbFrame {
    GuiRowThumbFrame::Image {
        art: GuiArtRef::Image {
            src: art_url("card/season-1"),
        },
        square: true,
        media: GuiRowMediaKind::Video,
    }
}

/// One season header: an expandable heading titled `name`, with the season's
/// episode count, its overview, its art, and its own Play, Enqueue, and Shuffle.
fn season_heading(name: &str) -> GuiListRowFrame {
    let mut heading = album_heading(name);
    heading.art = Some(season_art());
    heading.description = Some(OVERVIEW.to_owned());
    heading.cells.subtitle = Some("10 episodes".to_owned());
    heading.cells.facts = vec![GuiMetaSegmentFrame {
        text: "2011".to_owned(),
        kind: GuiMetaKindFrame::Date,
    }];
    heading.hover_actions = GuiRowActionsFrame {
        actions: vec![
            GuiRowActionId::Play,
            GuiRowActionId::Enqueue,
            GuiRowActionId::Shuffle,
        ],
        toggle: false,
    };
    heading
}

/// A `Seasons` body: one section per season in `seasons`, each a season header
/// over its one episode row. A body of one season opens that section by
/// default, and a body of several seasons opens none.
fn seasons_body(seasons: &[&str]) -> GuiListFrame {
    let mut rows = Vec::new();
    for season in seasons {
        rows.push(season_heading(season));
        rows.push(table_row(
            &format!("{season} episode"),
            GuiRowRole::Leaf,
            "Pilot",
            Vec::new(),
        ));
    }
    GuiListFrame {
        rows: Arc::from(rows),
        ..body()
    }
}

/// The laid-out height of the `index`th node `selector` names, in logical
/// pixels.
fn painted_height(table: &PaintedTable, selector: &str, index: usize) -> f32 {
    let node = table.all(selector)[index];
    let rect = table
        .doc
        .inner()
        .get_client_bounding_rect(node)
        .expect("the row is laid out");
    f32_from_f64(rect.height)
}

/// Contract (change `shows-hero-season-sections` design D5): a season's open
/// section paints its block under the title line — the season's own image, its
/// overview, and its facts — and the row is as tall as the title line and the
/// block together, while a closed season paints its title line alone.
#[test]
fn a_season_block_paints_the_season_and_its_height() {
    let closed = painted_table(seasons_body(&[SEASON, NEXT_SEASON]), WorkspaceLook::Seasons);

    assert_eq!(
        closed.all("[data-list-section-block]").len(),
        0,
        "a closed season paints a block"
    );
    assert_eq!(
        painted_height(&closed, "[data-list-row=\"heading\"]", 0),
        SECTION_HEADER_HEIGHT,
        "a closed header's row is not the title line alone"
    );

    let open = painted_table(seasons_body(&[SEASON]), WorkspaceLook::Seasons);

    assert_eq!(
        open.all("[data-list-section-block]").len(),
        1,
        "the open season paints no block"
    );
    assert_eq!(
        open.all("[data-list-section-image]").len(),
        1,
        "the block paints no season image"
    );
    assert_eq!(
        values(
            &open,
            "[data-list-section-overview]",
            "data-list-section-overview"
        ),
        vec![OVERVIEW.to_owned()],
        "the block does not carry the season's overview"
    );
    assert_eq!(
        painted_height(&open, "[data-list-row=\"heading\"]", 0),
        SECTION_HEADER_HEIGHT + SECTION_BLOCK_HEIGHT,
        "the open header's row adds no block height"
    );
}

/// Contract (change `shows-hero-season-sections` design D5, the spec's "A
/// season's control opens no section"): the block and the row's own controls
/// sit outside the title line's press, so a press on either opens or closes no
/// section, while a control's press runs the season's own action.
#[test]
fn a_press_on_a_season_block_or_control_toggles_no_section() {
    let mut table = painted_table(seasons_body(&[SEASON]), WorkspaceLook::Seasons);

    table.click(table.centre("[data-list-section-block]", 0));
    table.settle();

    assert_eq!(
        table.sections.state(&list_id()).sections,
        None,
        "a press on the block closed the open season"
    );

    table.click(table.centre("[data-row-action=\"play\"]", 0));
    table.settle();

    assert_eq!(
        table.sections.state(&list_id()).sections,
        None,
        "a press on a season control toggled the section"
    );
    assert!(
        table.sent.borrow().contains(&GuiListIntent::new(
            list_id(),
            GuiListAct::RowAction(GuiRowKey::new(SEASON), GuiRowActionId::Play)
        )),
        "the season's Play control sent no act: {:?}",
        *table.sent.borrow()
    );
}
