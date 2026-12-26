//! Tests of the Podcasts destination's neutral frames (change
//! `podcasts-grouped-tree-view` design D3, D4; change `library-summary-panel`
//! design D4): the list is a tree with its own identity, it opens the band the
//! core holds open, and its header offers the filter field and Refresh alone.
//! The tree's rows paint one band per show that holds an episode — no library
//! wide band and no spacer, which the summary panel paints now — in the
//! destination's order, and key each episode row by the band it hangs under. The
//! fixtures seed a stub `App` alone, so no Service, worker, or mock transport
//! runs.

use super::*;
use crate::art::{art_url, card_path};
use crate::bridge::frame::hero::GuiHeroMetaFrame;
use crate::bridge::frame::library::{GuiRowArtFrame, GuiRowMediaKindFrame, row_thumb_frame};
use crate::bridge::frame::list::{GuiRowMediaKind, GuiRowThumbFrame};
use crate::gui_core::GuiDestinationKind;
use crate::gui_core::GuiPodcastEpisodeId;
use crate::gui_core::gui_library::launch::destinations::destination_identity;
use crate::gui_core::gui_library::list_layout::{GuiListLayout, summary_row_layout};
use crate::gui_core::test_support::{gui_podcast_select, stub_gui_state, with_stub_gui};
use mbv_audiobookshelf::AudiobookshelfLibrary;
use mbv_client_core::config::TestStateDirGuard;
use mbv_client_core::make_app_stub;
use mbv_emby_model::test_support::make_item;
use mbv_images::{RowSize, abs_row_cache_key};
use mbv_ui_model::feed::IncomingWindow;

use crate::gui_core::gui_library::emby_projection::neutral::{
    PLAIN_COLUMNS, item_row as emby_item_row,
};
use crate::gui_core::gui_library::emby_projection::rows::plain_row;

/// The Podcasts section's neutral frames over the stub `App` a test holds.
fn section_of(app: &mut App) -> GuiLibrarySection {
    with_stub_gui(app, |core| section(core, 1, Some("Podcasts")))
}

/// The text of each Hero meta entry, in paint order: the entry's segments
/// joined.
fn meta_text(meta: &[GuiHeroMetaFrame]) -> Vec<String> {
    meta.iter()
        .map(|entry| {
            entry
                .segments
                .iter()
                .map(|segment| segment.text.as_str())
                .collect()
        })
        .collect()
}

/// A stub `App` whose podcast library 1 holds two shows and their cached
/// episodes, over an Audiobookshelf setup whose closed loopback port never
/// leaves the process because the stub enables no image protocol: the data a
/// landed show catalog and episode fan-out leave.
fn podcast_app() -> App {
    let mut app = make_app_stub();
    app.seed_gui_abs_libraries_for_test();
    app.config_for_test(|config| {
        config.audiobookshelf_setup =
            Some(mbv_config::AudiobookshelfSetup::new("http://127.0.0.1:1"));
    });
    app.seed_gui_podcast_shows_for_test(1, &[("show-a", "Show A"), ("show-b", "Show B")]);
    app.seed_gui_podcast_episodes_for_test(
        1,
        "show-a",
        Some("show-a-cover"),
        &[
            (
                "a-old",
                "A Old",
                Some("The A show's older episode."),
                Some(1_700_000_000),
                Some(600.0),
            ),
            ("a-undated", "A Undated", None, None, Some(600.0)),
        ],
    );
    app.seed_gui_podcast_episodes_for_test(
        1,
        "show-b",
        Some("show-b-cover"),
        &[(
            "b-new",
            "B New",
            Some("The B show's newest episode."),
            Some(1_800_000_000),
            Some(1200.0),
        )],
    );
    app
}

/// Contract (design D3, D6): the selected episode's Hero titles itself with the
/// episode's own name, and its meta line starts with the show's name, then the
/// episode's own short facts.
#[test]
fn the_episode_hero_titles_the_episode_and_opens_the_meta_line_with_the_show() {
    let _guard = TestStateDirGuard::new();
    let mut app = podcast_app();
    gui_podcast_select(
        &mut app,
        1,
        &mbv_ui_msg::PodcastEpisodeTarget::new("show-b".into(), "b-new".into()),
    );

    let hero = section_of(&mut app)
        .hero
        .expect("the episode's Hero paints");

    assert_eq!(hero.title, "B New", "the episode's own name is the title");
    assert!(
        !hero.title_link,
        "a Podcasts Hero names no library place, so no title is a link"
    );
    assert_eq!(
        meta_text(&hero.meta),
        ["Show B".to_owned(), "20:00".to_owned()],
        "the show's name leads the meta line and the duration follows it"
    );
    assert_eq!(
        hero.body,
        GuiHeroBodyFrame::None,
        "Podcasts paints no Hero list band"
    );
}

/// The publish instant of an episode published `days` days ago.
fn days_ago(days: u64) -> u64 {
    mbv_ui_model::feed_age::current_time_secs().saturating_sub(days * 86_400)
}

/// A stub `App` whose podcast library 1 holds the shows and the caches a landed
/// catalog and episode fan-out leave: `show-a` with episodes three, ten, and
/// twenty days old plus an undated one (the three-day-old one resuming),
/// `show-b` with one finished two-day-old episode, `show-c` landed holding no
/// episode, and `show-d` whose episode fetch has not landed and whose catalog
/// declares no count. `show-a` and `show-b` declare a cover, so a row of theirs
/// reads its show's art.
fn podcast_tree_app() -> App {
    let mut app = make_app_stub();
    app.seed_gui_abs_libraries_for_test();
    app.config_for_test(|config| {
        config.audiobookshelf_setup =
            Some(mbv_config::AudiobookshelfSetup::new("http://127.0.0.1:1"));
    });
    app.seed_gui_podcast_shows_for_test(
        1,
        &[
            ("show-a", "Show A"),
            ("show-b", "Show B"),
            ("show-c", "Show C"),
            ("show-d", "Show D"),
        ],
    );
    app.seed_gui_podcast_episodes_for_test(
        1,
        "show-a",
        Some("show-a-cover"),
        &[
            ("a-3d", "Three days", None, Some(days_ago(3)), Some(600.0)),
            ("a-10d", "Ten days", None, Some(days_ago(10)), Some(600.0)),
            (
                "a-20d",
                "Twenty days",
                None,
                Some(days_ago(20)),
                Some(600.0),
            ),
            ("a-undated", "Undated", None, None, Some(600.0)),
        ],
    );
    app.seed_gui_podcast_episodes_for_test(
        1,
        "show-b",
        Some("show-b-cover"),
        &[(
            "b-finished",
            "Finished",
            None,
            Some(days_ago(2)),
            Some(1200.0),
        )],
    );
    app.seed_gui_podcast_episodes_for_test(1, "show-c", None, &[]);
    app.seed_gui_podcast_progress_for_test(1, "show-a", "a-3d", 300.0, false);
    app.seed_gui_podcast_progress_for_test(1, "show-b", "b-finished", 1200.0, true);
    app
}

/// The tree's rows over the stub `App` a test holds.
fn tree_rows_of(app: &App) -> Vec<GuiListRowFrame> {
    tree_rows(app, 1)
}

/// The row key of one show's band.
fn band_key(show: &str) -> String {
    PodcastGroupKey::new(show.to_owned()).row()
}

/// The band rows' keys, in paint order.
fn band_keys(rows: &[GuiListRowFrame]) -> Vec<String> {
    rows.iter()
        .filter(|row| row.role == GuiRowRole::Collection)
        .map(|row| row.key.as_str().to_owned())
        .collect()
}

/// The episode row keys under the band `band`, in paint order.
fn episodes_under(rows: &[GuiListRowFrame], band: &str) -> Vec<String> {
    let mut seen_band = false;
    let mut keys = Vec::new();
    for row in rows {
        if row.role == GuiRowRole::Collection || row.role == GuiRowRole::Spacer {
            if seen_band {
                break;
            }
            seen_band = row.key.as_str() == band;
            continue;
        }
        if seen_band {
            keys.push(row.key.as_str().to_owned());
        }
    }
    keys
}

/// The row keyed `key`.
fn tree_row<'a>(rows: &'a [GuiListRowFrame], key: &str) -> &'a GuiListRowFrame {
    rows.iter()
        .find(|row| row.key.as_str() == key)
        .expect("the tree paints the row")
}

/// The trailing cell's text of the row keyed `key`.
fn trailing_text(rows: &[GuiListRowFrame], key: &str) -> Option<String> {
    tree_row(rows, key)
        .cells
        .trailing
        .as_ref()
        .map(|segment| segment.text.clone())
}

/// The row key of one episode under its show's band.
fn show_band_key(show: &str, episode: &str) -> String {
    PodcastRowKey::Show(GuiPodcastEpisodeId::new(
        show.to_owned(),
        episode.to_owned(),
    ))
    .to_string()
}

/// The row key of one episode on the summary panel's `Recent` card.
fn recent_card_key(show: &str, episode: &str) -> String {
    PodcastRowKey::Recent(GuiPodcastEpisodeId::new(
        show.to_owned(),
        episode.to_owned(),
    ))
    .to_string()
}

/// The art the per-row build read for the show `show` at `layout`: the value
/// every row of that show carries (design D5).
fn show_art(app: &App, show: &str, layout: Option<GuiListLayout>) -> GuiRowArt {
    let show = app
        .audiobookshelf_browse_state(1)
        .and_then(|state| {
            state
                .shows
                .iter()
                .find(|candidate| candidate.library_item_id == show)
        })
        .expect("the stub catalog lists the show");
    row_art(app, layout, catalog_show_row_source(show).as_ref())
}

/// The thumb such a row paints: the one `item_row` wraps the art in.
fn show_thumb(art: &GuiRowArt) -> GuiRowThumbFrame {
    row_thumb_frame(&GuiRowArtFrame::from(art), GuiRowMediaKindFrame::Audio)
}

/// Every episode row's key and painted thumb, in paint order: the tree's rows
/// with its band rows left out, or the panel's cards.
fn episode_thumbs(rows: &[GuiListRowFrame]) -> Vec<(String, Option<GuiRowThumbFrame>)> {
    rows.iter()
        .filter(|row| row.role != GuiRowRole::Collection)
        .map(|row| (row.key.as_str().to_owned(), row.art.clone()))
        .collect()
}

/// Seed both row-size classes' cached images for the tree fixture's covered
/// shows, so a row's art names the show it paints.
fn seed_show_images(app: &mut App) {
    let server = app
        .audiobookshelf_server_url()
        .expect("the app names its Audiobookshelf server");
    for (show, size) in [
        ("show-a", RowSize::Compact),
        ("show-a", RowSize::Tile),
        ("show-b", RowSize::Compact),
        ("show-b", RowSize::Tile),
    ] {
        app.seed_card_image_for_test(
            abs_row_cache_key(&server, show, 0, size),
            image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(
                72,
                72,
                image::Rgba([20, 40, 60, 255]),
            )),
        );
    }
}

/// Widen the Podcasts panel's rolling window to thirty days in the stub state,
/// so every dated episode of the tree fixture lands on the `Recent` card.
fn widen_recent_window(app: &App) {
    let identity = destination_identity(app, GuiDestinationKind::Podcasts { lib_idx: 1 })
        .expect("the stub names one Podcasts destination");
    stub_gui_state(|gui| gui.set_incoming_window(identity, IncomingWindow::Days30));
}

/// Contract (design D3; change `library-summary-panel` design D4): the tree
/// paints one band for each show that holds an episode, in the show list's
/// title order — a show whose landed detail holds no episode paints no band —
/// and no library-wide band and no spacer above them.
#[test]
fn the_tree_orders_its_show_bands_and_hides_a_show_holding_no_episode() {
    let _guard = TestStateDirGuard::new();
    let app = podcast_tree_app();

    let rows = tree_rows_of(&app);

    assert_eq!(
        band_keys(&rows),
        [band_key("show-a"), band_key("show-b"), band_key("show-d")],
        "the bands follow the show list's title order with no band for the empty \
         show, and no library-wide band opens the tree"
    );
    assert!(
        rows.iter().all(|row| row.role != GuiRowRole::Spacer),
        "the tree paints no spacer above its bands"
    );
}

/// Contract (design D3): a show band keeps each episode's own play mark, so a
/// finished episode reads played and a resuming one reads its progress.
#[test]
fn a_show_band_keeps_each_episodes_own_play_mark() {
    let _guard = TestStateDirGuard::new();
    let app = podcast_tree_app();

    let rows = tree_rows_of(&app);

    assert_eq!(
        tree_row(&rows, &show_band_key("show-b", "b-finished")).play,
        Some(GuiHomeRowStateFrame::Played),
        "a finished episode keeps its played mark"
    );
    assert_eq!(
        tree_row(&rows, &show_band_key("show-a", "a-3d")).play,
        Some(GuiHomeRowStateFrame::Active { progress: Some(50) }),
        "a resuming episode keeps its resume mark"
    );
}

/// Contract (design D3): a show band runs its episodes newest first by publish
/// instant, an undated episode last.
#[test]
fn a_show_band_orders_its_episodes_newest_first() {
    let _guard = TestStateDirGuard::new();
    let app = podcast_tree_app();

    let rows = tree_rows_of(&app);

    assert_eq!(
        episodes_under(&rows, &band_key("show-a")),
        [
            show_band_key("show-a", "a-3d"),
            show_band_key("show-a", "a-10d"),
            show_band_key("show-a", "a-20d"),
            show_band_key("show-a", "a-undated"),
        ],
        "a show band runs newest first, with its undated episode last"
    );
}

/// Contract (design D3): a show band counts the episodes the show's landed
/// detail caches, and the count its catalog declares while that detail has not
/// landed — no cell while neither names one.
#[test]
fn a_show_band_counts_the_cached_episodes_or_else_the_catalogs_count() {
    let _guard = TestStateDirGuard::new();
    let mut app = podcast_tree_app();

    let unlanded = tree_rows_of(&app);
    app.edit_audiobookshelf_browse_state_for_test(1, |state| {
        state
            .shows
            .iter_mut()
            .filter(|show| show.library_item_id == "show-d")
            .for_each(|show| show.num_episodes = Some(3));
    });
    let landed = tree_rows_of(&app);

    assert_eq!(
        trailing_text(&landed, &band_key("show-a")).as_deref(),
        Some("4 episodes"),
        "a landed show counts its cached episodes"
    );
    assert_eq!(
        trailing_text(&landed, &band_key("show-b")).as_deref(),
        Some("1 episode"),
        "one episode reads in the singular"
    );
    assert_eq!(
        trailing_text(&unlanded, &band_key("show-d")),
        None,
        "a show whose count has not landed paints no cell"
    );
    assert_eq!(
        trailing_text(&landed, &band_key("show-d")).as_deref(),
        Some("3 episodes"),
        "an unlanded show paints the count its catalog declares"
    );
}

/// Contract (gui-delineated-rows design D4, D5): an episode row shows the
/// parent show's cover through the compact Service-scoped row key, under the
/// audio media kind a show whose cover never lands falls back to.
#[test]
fn an_episode_row_shows_the_parent_shows_cover() {
    let _guard = TestStateDirGuard::new();
    let mut app = podcast_app();
    let server = app
        .audiobookshelf_server_url()
        .expect("the app names its Audiobookshelf server");
    let key = abs_row_cache_key(&server, "show-b", 0, RowSize::Compact);
    app.seed_card_image_for_test(
        key.clone(),
        image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(
            72,
            72,
            image::Rgba([20, 40, 60, 255]),
        )),
    );

    let rows = tree_rows_of(&app);
    let art = tree_row(&rows, &show_band_key("show-b", "b-new"))
        .art
        .clone();

    assert_eq!(
        art,
        Some(GuiRowThumbFrame::Image {
            art: crate::art::GuiArtRef::Image {
                src: art_url(&card_path(&key)),
            },
            square: true,
            media: GuiRowMediaKind::Audio,
        })
    );
}

/// Contract (design D5): one art read serves a whole show, so every episode row
/// under the show's band and every `Recent` card of that show paints the art the
/// per-row build read for that show, and each band keeps its children's keys and
/// order.
#[test]
fn a_shows_art_serves_every_row_of_that_show() {
    let _guard = TestStateDirGuard::new();
    let mut app = podcast_tree_app();
    seed_show_images(&mut app);
    widen_recent_window(&app);

    let section = section_of(&mut app);
    let panel = section.summary.as_ref().expect("the Podcasts panel paints");
    let layout = summary_row_layout(panel.mode);
    let a_band = Some(show_thumb(&show_art(&app, "show-a", None)));
    let b_band = Some(show_thumb(&show_art(&app, "show-b", None)));
    let a_card = Some(show_thumb(&show_art(&app, "show-a", layout)));
    let b_card = Some(show_thumb(&show_art(&app, "show-b", layout)));

    assert_eq!(
        episode_thumbs(&section.list.rows),
        [
            (show_band_key("show-a", "a-3d"), a_band.clone()),
            (show_band_key("show-a", "a-10d"), a_band.clone()),
            (show_band_key("show-a", "a-20d"), a_band.clone()),
            (show_band_key("show-a", "a-undated"), a_band),
            (show_band_key("show-b", "b-finished"), b_band),
        ],
        "every episode row of a band paints the band's show art, in the band's order"
    );
    assert_eq!(
        episode_thumbs(&panel.rows),
        [
            (recent_card_key("show-b", "b-finished"), b_card),
            (recent_card_key("show-a", "a-3d"), a_card.clone()),
            (recent_card_key("show-a", "a-10d"), a_card.clone()),
            (recent_card_key("show-a", "a-20d"), a_card),
        ],
        "every Recent card of one show paints that show's art"
    );
}

/// Contract (design D3): the Podcasts list is a tree with its own identity, so
/// its window state — the open set, the scroll, the filter — is the tree's and
/// not the retired flat list's, and it paints no letter rail.
#[test]
fn the_frame_is_a_tree_keyed_by_its_own_id() {
    let _guard = TestStateDirGuard::new();
    let mut app = podcast_app();

    let list = section_of(&mut app).list;

    assert_eq!(list.shape, GuiListShape::Tree);
    assert_eq!(list.id.to_string(), "podcasts:1:tree");
    assert_eq!(list.letters, None, "a tree paints no letter rail");
}

/// Contract (design D3, D4): the frame opens the band the core holds open one
/// time, and names no band while every group is closed.
#[test]
fn the_frame_opens_the_group_the_core_holds_open() {
    let _guard = TestStateDirGuard::new();
    let mut app = podcast_app();
    let closed = section_of(&mut app).list;
    stub_gui_state(|gui| {
        gui.podcast_open_groups
            .set(1, Some(PodcastGroupKey::new("show-b".to_owned())));
    });

    let opened = section_of(&mut app).list;

    assert_eq!(closed.open_seed, None, "a closed tree opens no band");
    assert_eq!(
        opened.open_seed.as_ref().map(GuiRowKey::as_str),
        Some(band_key("show-b").as_str()),
        "the frame opens the band the core holds open"
    );
}

/// Contract (design D7): the frame carries every band's child rows whatever band
/// is open. The window's `/` filter and its open nodes both run over the frame's
/// rows, and the core cannot see the filter text, so a closed band's episodes
/// reach the window through the frame alone: with one band open, a closed band
/// keeps its children, newest first.
#[test]
fn an_open_band_keeps_every_closed_bands_children_in_the_frame() {
    let _guard = TestStateDirGuard::new();
    let mut app = podcast_tree_app();
    stub_gui_state(|gui| {
        gui.podcast_open_groups
            .set(1, Some(PodcastGroupKey::new("show-b".to_owned())));
    });

    let list = section_of(&mut app).list;

    assert_eq!(
        list.open_seed.as_ref().map(GuiRowKey::as_str),
        Some(band_key("show-b").as_str()),
        "the core holds show B's band open"
    );
    assert_eq!(
        episodes_under(&list.rows, &band_key("show-a")),
        [
            show_band_key("show-a", "a-3d"),
            show_band_key("show-a", "a-10d"),
            show_band_key("show-a", "a-20d"),
            show_band_key("show-a", "a-undated"),
        ],
        "the closed band's children stay in the frame, newest first"
    );
}

/// Contract (design D3): the header's filter field names the rows the tree
/// lists.
#[test]
fn the_header_offers_the_episode_filter() {
    let _guard = TestStateDirGuard::new();
    let mut app = podcast_app();

    let filter = section_of(&mut app).list.header.filter;

    assert_eq!(
        filter,
        Some(GuiListFilterFrame {
            placeholder: "Filter episodes".to_owned(),
            label: "Filter episodes".to_owned(),
            search: false,
            value: None,
        })
    );
}

/// Contract (design D3): the header paints its refresh control.
#[test]
fn the_header_offers_refresh() {
    let _guard = TestStateDirGuard::new();
    let mut app = podcast_app();

    let header = section_of(&mut app).list.header;

    assert_eq!(header.refresh, GuiListRefreshFrame::Idle);
}

/// Contract (design D3): a tree offers no sort control, no List layout, no Fact
/// column, and no dropdown — an episode row trails its publish date and keeps
/// its other facts on a second line.
#[test]
fn the_header_offers_no_flat_list_control() {
    let _guard = TestStateDirGuard::new();
    let mut app = podcast_app();

    let header = section_of(&mut app).list.header;

    assert_eq!(header.sort, None, "a tree paints no sort control");
    assert_eq!(header.layout, None, "a tree paints no List layout");
    assert!(header.columns.is_empty(), "a tree names no Fact column");
    assert!(header.choices.is_empty(), "a tree paints no dropdown");
}

/// Contract (design D3, D6): the frame marks the branch-scoped row key the core
/// holds picked, so the window highlights the row the user pressed, and marks
/// none while nothing is picked.
#[test]
fn the_frame_marks_the_picked_episode_row() {
    let _guard = TestStateDirGuard::new();
    let mut app = podcast_app();
    let row_key = show_band_key("show-b", "b-new");
    let closed = section_of(&mut app).list.selected;
    gui_podcast_select(
        &mut app,
        1,
        &mbv_ui_msg::PodcastEpisodeTarget::new("show-b".into(), "b-new".into()),
    );

    let painted = section_of(&mut app).list.selected;

    assert_eq!(closed, None, "nothing is picked on open");
    assert_eq!(
        painted.as_ref().map(GuiRowKey::as_str),
        Some(row_key.as_str()),
        "the frame marks the row the select command picked"
    );
}

/// Contract (user request 2026-12-18): a card's date line is the date its own
/// Service dates the item by, as the one short row date — Emby's `DateCreated`
/// on an `EmbyItem`'s row, and a podcast episode's publish instant on its row,
/// which is the date the row trails — so no card paints another date in its
/// place. One card's contract spans both Services, so it rides the one test
/// module that sees both row builders.
#[test]
fn the_card_row_carries_each_services_own_date() {
    let _guard = TestStateDirGuard::new();
    let app = make_app_stub();

    let mut item = make_item("Pilot", "Episode");
    item.date_added = "2026-09-21T19:39:41.0000000Z".into();
    let emby_card = emby_item_row(&plain_row(&app, None, &item, None), &PLAIN_COLUMNS);

    let episode = AudiobookshelfDownloadedEpisode {
        library_item_id: "show-a".into(),
        episode_id: "a-new".into(),
        title: "A New".into(),
        description: None,
        published_at: Some(1_700_000_000),
        duration_seconds: Some(600.0),
    };
    let state = AudiobookshelfBrowseState::new(AudiobookshelfLibrary {
        id: "lib".into(),
        name: "Podcasts".into(),
        media_type: "podcast".into(),
    });
    let podcast_card = episode_row(
        &state,
        EpisodeRow {
            art: GuiRowArt::NoSource,
            show: None,
            episode: &episode,
            key: "card".into(),
            place: EpisodePlace::Card,
            playing: false,
        },
    );

    assert_eq!(
        emby_card.date_added.as_deref(),
        Some("21 Sep"),
        "an Emby card's date line is the item's DateCreated"
    );
    assert_eq!(
        podcast_card.date_added.as_deref(),
        Some("14 Nov"),
        "a podcast card's date line is the episode's publish date"
    );
}
