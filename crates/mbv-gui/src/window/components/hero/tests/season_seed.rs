//! The section a Hero body's frame seeds (change `shows-hero-season-sections`
//! design D9, task 5.2): a tree season press opens that season's section ahead
//! of the body's default and without waiting for the season's rows, and one
//! press opens it once. The parts' looks are the stylesheet's work, so no test
//! opens a window, sleeps, or reaches the core.

use super::*;

use crate::bridge::frame::hero::GuiSectionSeed;

/// The series body's identity: the list whose season sections the Hero seeds.
const SERIES_BODY: &str = "series-body";

/// The seasons the fixture's series carries, in the body's own order.
const SEASONS: [&str; 3] = ["Season 1", "Season 2", "Season 3"];

/// The season the fixture's tree press opened: the second one.
const PRESSED: usize = 1;

/// The body's key for one of its season sections.
fn season_key(season: usize) -> GuiRowKey {
    GuiRowKey::new(format!("shows-season:{}", SEASONS[season]))
}

/// One season's heading: the expandable `Heading` row the series body builds
/// per season.
fn season_row(season: usize) -> GuiListRowFrame {
    GuiListRowFrame {
        expandable: true,
        switch: None,
        ..plain_row(season_key(season), GuiRowRole::Heading, SEASONS[season])
    }
}

/// The one episode row under `season`, at the playhead while the body says so.
fn episode_row(season: usize, playing: bool) -> GuiListRowFrame {
    GuiListRowFrame {
        playing,
        switch: None,
        ..plain_row(
            GuiRowKey::new(format!("episode:{}:1", SEASONS[season])),
            GuiRowRole::Leaf,
            &format!("{} Episode 1", SEASONS[season]),
        )
    }
}

/// The series Hero whose body seeds `PRESSED`'s section with the tree press
/// numbered `press`: the season at the playhead is `playing`'s, and the season
/// lists have landed while `sections_landed` says so.
fn seeded_series(playing: Option<usize>, press: u64, sections_landed: bool) -> GuiHeroFrame {
    let mut rows = Vec::new();
    for season in 0..SEASONS.len() {
        rows.push(season_row(season));
        rows.push(episode_row(season, playing == Some(season)));
    }
    GuiHeroFrame {
        body: GuiHeroBodyFrame::Tracklist {
            list: GuiListFrame {
                id: GuiListId::new(SERIES_BODY),
                shape: GuiListShape::Tree,
                rows: rows.into(),
                ..body()
            },
            sections_landed,
            section_seed: Some(GuiSectionSeed {
                key: season_key(PRESSED),
                press,
            }),
            section_rows: GuiSectionRowsFrame::Detailed,
        },
        ..hero()
    }
}

/// The series Hero whose body seeds a season the body no longer lists (PR
/// #1129 review): the frame's rows name the fixture's three seasons, and the
/// seed names a fourth the detail dropped mid-session.
fn stale_seeded_series(playing: Option<usize>, press: u64, sections_landed: bool) -> GuiHeroFrame {
    let mut frame = seeded_series(playing, press, sections_landed);
    let GuiHeroBodyFrame::Tracklist {
        section_seed: Some(seed),
        ..
    } = &mut frame.body
    else {
        panic!("the fixture's series body carries a seed");
    };
    seed.key = GuiRowKey::new("shows-season:Season 4");
    frame
}

/// Contract (change `shows-hero-season-sections` design D9, task 5.2): a tree
/// season press opens that season's section and no other, ahead of the body's
/// default and without waiting for the season rows; the press opens it once, so
/// a later frame of the same press leaves a section the user closed shut, and a
/// second press opens it again.
#[test]
fn a_seeded_section_opens_once_per_press() {
    let lists = |fixture: &Fixture| fixture.lists.state(&GuiListId::new(SERIES_BODY));
    let body = GuiListId::new(SERIES_BODY);
    let mut fixture = Fixture::built(seeded_series(None, 1, false));
    assert_eq!(
        lists(&fixture).sections,
        Some(Some(season_key(PRESSED))),
        "a tree season press did not open its season's section before the rows landed"
    );

    // The seasons' rows arrive and the playhead moves into the first season:
    // the body's default would open that season, and the press's seed holds.
    fixture.pick(seeded_series(Some(0), 1, true), Some(GuiRowKey::new(ITEM)));
    assert_eq!(
        lists(&fixture).sections,
        Some(Some(season_key(PRESSED))),
        "the body's default moved the seeded section"
    );

    // The user presses the open season's header, closing its section.
    let store = fixture.lists.clone();
    fixture.in_runtime(move || store.set_section(&body, None));
    assert_eq!(
        lists(&fixture).sections,
        Some(None),
        "the press did not close the seeded section"
    );

    // A later frame of the same press, now with the playhead in the last
    // season, reopens nothing.
    fixture.pick(seeded_series(Some(2), 1, true), Some(GuiRowKey::new(ITEM)));
    assert_eq!(
        lists(&fixture).sections,
        Some(None),
        "a later frame of the same press reopened the section the user closed"
    );

    // A second press on the same season opens it again.
    fixture.pick(seeded_series(Some(2), 2, true), Some(GuiRowKey::new(ITEM)));
    assert_eq!(
        lists(&fixture).sections,
        Some(Some(season_key(PRESSED))),
        "a second press on the same season did not open its section again"
    );
}

/// Contract (PR #1129 review): a seed whose key names no heading row of the
/// body's frame is stale — the detail dropped or renumbered the season
/// mid-session — and the window applies none of it, so the body's default
/// still decides once the sections land, instead of the stale seed wedging
/// every section shut for the session.
#[test]
fn a_stale_seed_that_names_no_heading_opens_nothing() {
    let lists = |fixture: &Fixture| fixture.lists.state(&GuiListId::new(SERIES_BODY));

    // The first frame carries the stale seed: no section opens.
    let mut fixture = Fixture::built(stale_seeded_series(None, 1, false));
    assert_eq!(
        lists(&fixture).sections,
        None,
        "a seed for a season the body no longer lists opened a section"
    );

    // The seasons' rows land with the playhead in the first season: the body's
    // default decides, where the applied stale seed would have held it shut.
    fixture.pick(
        stale_seeded_series(Some(0), 1, true),
        Some(GuiRowKey::new(ITEM)),
    );
    assert_eq!(
        lists(&fixture).sections,
        Some(Some(season_key(0))),
        "the stale seed wedged the body shut against the default"
    );
}
