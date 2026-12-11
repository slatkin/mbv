//! A season's body (change `shows-hero-season-sections` design D5, D6): the
//! `Seasons` body's open header paints the season's own image and its overview
//! cut to its block, the level adds the block's height to that one row, and
//! neither the block nor the row's own controls toggle the section. The body's
//! leaves paint the detailed episode row — the
//! episode's name and runtime over its description, cut to two lines, with the
//! playing mark and the shared play marks. The paint is the painter's work, so
//! no test opens a window or sleeps.

use super::*;

use crate::art::{GuiArtRef, art_url};
use crate::bridge::frame::list::{
    GuiMetaKindFrame, GuiMetaSegmentFrame, GuiRowMediaKind, GuiRowThumbFrame,
};

use crate::window::components::list::workspace::heights::{
    DESCRIPTION_CUT_HEIGHT, DESCRIPTION_LINE_HEIGHT, SECTION_HEADER_HEIGHT, workspace_heights,
};
use crate::window::components::list::workspace::section_header::{
    SECTION_BLOCK_HEIGHT, SECTION_BLOCK_OVERVIEW_CUT_HEIGHT_PX,
};

/// The season the fixture paints open, and the season that stays closed beside
/// it.
const SEASON: &str = "Season 1";
const NEXT_SEASON: &str = "Season 2";

/// The open season's overview, which its block paints cut to its box.
const OVERVIEW: &str = "The colony's first winter, told from the far shore.";

/// The episodes the season bodies paint: the one that plays, the one that is
/// played, and the one that is partly played.
const PLAYING: &str = "pilot";
const PLAYED: &str = "second";
const PART_PLAYED: &str = "third";

/// An episode's runtime, as its row paints it at its trailing end.
const RUNTIME: &str = "48 min";

/// The description one episode row carries, cut to its two lines.
const DESCRIPTION: &str =
    "The colony wakes to a winter nobody planned for, and the far shore answers.";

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
/// section paints its block under the title line — the season's own image and
/// its overview — and the row is as tall as the title line and the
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
    // The overview is one elided line no longer: the wrapped cut ends the text it
    // hides in `…` at the box's own width, and the box keeps a fixed line height,
    // the cut's height, and hidden overflow for the frames before it reports that
    // width, because Blitz paints no line clamp (design D5). A document that
    // reports no width paints the whole text, which the data hook carries here.
    let cut = values(&open, "[data-list-section-overview]", "style")
        .pop()
        .expect("the block paints its overview");
    for named in [
        format!("line-height: {DESCRIPTION_LINE_HEIGHT}px"),
        format!("max-height: {SECTION_BLOCK_OVERVIEW_CUT_HEIGHT_PX}px"),
        "overflow: hidden".to_owned(),
    ] {
        assert!(
            cut.contains(&named),
            "the block's overview keeps no clip for the frames before it measures, which needs {named}: {cut}"
        );
    }
    assert!(
        !values(&open, "[data-list-section-overview]", "class")
            .iter()
            .any(|class| class.contains("truncate")),
        "the block's overview still truncates to one line"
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

/// One episode row: a leaf keyed `key`, titled `title`, with the Service's
/// `description` while one exists and the row's carried play state.
fn episode(
    key: &str,
    title: &str,
    description: Option<&str>,
    play: Option<GuiHomeRowStateFrame>,
) -> GuiListRowFrame {
    let mut row = table_row(
        key,
        GuiRowRole::Leaf,
        title,
        vec![GuiRowActionId::Play, GuiRowActionId::Enqueue],
    );
    row.cells.trailing = Some(GuiMetaSegmentFrame {
        text: RUNTIME.to_owned(),
        kind: GuiMetaKindFrame::Time,
    });
    row.description = description.map(str::to_owned);
    row.play = play;
    row
}

/// A `Seasons` body of one season over `episodes`, so the body opens that
/// season's section and paints its rows.
fn season_body(episodes: Vec<GuiListRowFrame>) -> GuiListFrame {
    let mut rows = vec![season_heading(SEASON)];
    rows.extend(episodes);
    GuiListFrame {
        rows: Arc::from(rows),
        ..body()
    }
}

/// Contract (change `shows-hero-season-sections` design D6): the `Seasons`
/// look's leaf paints the episode's name and its runtime over the episode's
/// description, and the description is a wrapped cut of two lines — the shared
/// ellipsis, the line height, the cut's height, and hidden overflow for the
/// frames before the box measures its width. A row whose Service gave no
/// description keeps the detailed row's height.
#[test]
fn a_detailed_episode_row_paints_its_name_runtime_and_cut_description() {
    let table = painted_table(
        season_body(vec![
            episode(PLAYING, "Pilot", Some(DESCRIPTION), None),
            episode(PLAYED, "Second", None, None),
        ]),
        WorkspaceLook::Seasons,
    );

    assert_eq!(
        values(
            &table,
            "[data-list-row=\"leaf\"] .row-hover-face",
            "aria-label"
        ),
        vec!["Pilot".to_owned(), "Second".to_owned()],
        "the detailed rows do not paint the episodes' names"
    );
    assert_eq!(
        values(
            &table,
            "[data-list-row=\"leaf\"] [data-list-trailing]",
            "data-list-trailing"
        ),
        vec![RUNTIME.to_owned(), RUNTIME.to_owned()],
        "the detailed rows do not paint the episodes' runtimes"
    );
    assert_eq!(
        values(&table, "[data-list-description]", "data-list-description"),
        vec![DESCRIPTION.to_owned()],
        "the detailed row does not paint the episode's description"
    );
    // The description is cut to two lines by the wrapped cut, which ends the text
    // it hides in `…` at the box's own width; the box keeps the line height, the
    // cut's height, and hidden overflow for the frames before it reports that
    // width.
    let cut = values(&table, "[data-list-description]", "style")
        .pop()
        .expect("the described row paints its description");
    for named in [
        format!("line-height: {DESCRIPTION_LINE_HEIGHT}px"),
        format!("max-height: {DESCRIPTION_CUT_HEIGHT}px"),
        "overflow: hidden".to_owned(),
    ] {
        assert!(
            cut.contains(&named),
            "the description keeps no clip for the frames before it measures, which needs {named}: {cut}"
        );
    }
    let detailed = workspace_heights(WorkspaceLook::Seasons).leaf;
    assert_eq!(
        painted_height(&table, "[data-list-row=\"leaf\"]", 0),
        detailed,
        "the described row is not the detailed row's height"
    );
    assert_eq!(
        painted_height(&table, "[data-list-row=\"leaf\"]", 1),
        detailed,
        "a row without a description paints another height"
    );
}

/// Contract (change `shows-hero-season-sections` design D6, the spec's "A season
/// band's playing row shows only the mark" and "A played episode keeps its
/// mark"): the detailed row's playing mark shows while it plays, its title keeps
/// the rest look, the shared play marks carry the played and the in-progress
/// facts, the hover controls stand beside the runtime, and the row arms the
/// list's own drag carrying it.
#[test]
fn a_detailed_episode_row_paints_the_playing_mark_and_the_shared_play_marks() {
    let mut playing = episode(
        PLAYING,
        "Pilot",
        None,
        Some(GuiHomeRowStateFrame::Active { progress: None }),
    );
    playing.playing = true;
    // The list's pick is the playing episode, so a plain press on it is the
    // press that arms the window's drag (design D3).
    let body = GuiListFrame {
        selected: Some(GuiRowKey::new(PLAYING)),
        ..season_body(vec![
            playing,
            episode(PLAYED, "Second", None, Some(GuiHomeRowStateFrame::Played)),
            episode(
                PART_PLAYED,
                "Third",
                None,
                Some(GuiHomeRowStateFrame::Active { progress: Some(40) }),
            ),
        ])
    };
    let mut table = painted_table(body, WorkspaceLook::Seasons);

    assert_eq!(
        table.all("[data-list-playing] .playing-bars").len(),
        1,
        "the playing row paints no playing mark"
    );
    assert_eq!(
        table.all("[data-list-number]").len(),
        0,
        "the season band paints a number cell"
    );
    let titles = values(&table, "[data-list-playing] [data-list-title]", "style");
    assert!(
        titles[0].contains(&format!("color: {};", canvas_var("text"))),
        "the playing row's title does not keep the rest tone: {}",
        titles[0]
    );
    assert!(
        titles[0].contains("font-weight: 400;"),
        "the playing row's title is emphasised: {}",
        titles[0]
    );
    assert_eq!(
        table.all("[data-play-mark=\"played\"]").len(),
        1,
        "the played episode paints no played mark"
    );
    assert_eq!(
        table.all("[data-progress=\"40\"]").len(),
        1,
        "the partly played episode paints no progress"
    );
    assert_eq!(
        table
            .all("[data-list-row=\"leaf\"] [data-row-action=\"play\"]")
            .len(),
        3,
        "the detailed rows paint no Play control"
    );
    assert_eq!(
        table
            .all("[data-list-row=\"leaf\"] [data-row-action=\"queue\"]")
            .len(),
        3,
        "the detailed rows paint no Enqueue control"
    );

    let (x, y) = table.centre("[data-list-row=\"leaf\"]", 0);
    table.press(x, y);
    table.settle();

    assert_eq!(
        table.session.carried(),
        Some(vec![GuiRowKey::new(PLAYING)]),
        "the detailed row arms no drag carrying it"
    );
}

/// The keys one sent act's `RowsInView` names, if it is one.
fn reported_keys(intent: &GuiListIntent) -> Option<Vec<GuiRowKey>> {
    match &intent.act {
        GuiListAct::RowsInView(keys) => Some(keys.clone()),
        _ => None,
    }
}

/// Contract (PR #1129 review): the body's in-view report names the open
/// season's header alone — the only row whose paint carries an image — so a
/// closed season's header fetches no poster until its section opens.
#[test]
fn the_in_view_report_names_only_the_open_seasons_header() {
    // A body of several seasons opens none: no report names a season header.
    let closed = painted_table(seasons_body(&[SEASON, NEXT_SEASON]), WorkspaceLook::Seasons);
    assert!(
        !closed
            .sent
            .borrow()
            .iter()
            .any(|intent| reported_keys(intent)
                .is_some_and(|keys| keys.contains(&GuiRowKey::new(SEASON))
                    || keys.contains(&GuiRowKey::new(NEXT_SEASON)))),
        "a closed season's header rode the in-view report: {:?}",
        *closed.sent.borrow()
    );

    // A body of one season opens it by default: the report names that header
    // and nothing beside it.
    let open = painted_table(seasons_body(&[SEASON]), WorkspaceLook::Seasons);
    let named = open
        .sent
        .borrow()
        .iter()
        .rev()
        .find_map(reported_keys)
        .expect("the open season's header rode the in-view report");
    assert_eq!(
        named,
        vec![GuiRowKey::new(SEASON)],
        "the report named more than the open season's header: {:?}",
        *open.sent.borrow()
    );
}
