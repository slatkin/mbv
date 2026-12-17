//! Tests of the Podcasts destination's neutral frames (change
//! `podcasts-grouped-tree-view` design D3, D4): the list is a tree with its own
//! identity, it opens the band the core holds open, and its header offers the
//! filter field and Refresh alone. The tree's rows paint their bands in the
//! destination's order, narrow `Incoming` by age alone, and key each episode
//! row by the band it hangs under. The fixtures seed a stub `App` alone, so no
//! Service, worker, or mock transport runs.

use super::*;
use crate::art::{art_url, card_path};
use crate::bridge::frame::hero::GuiHeroMetaFrame;
use crate::bridge::frame::list::{GuiRowMediaKind, GuiRowThumbFrame};
use crate::gui_core::gui_library::podcasts::set_podcast_window;
use crate::gui_core::test_support::{gui_podcast_select, stub_gui_state, with_stub_gui};
use mbv_client_core::config::TestStateDirGuard;
use mbv_client_core::make_app_stub;
use mbv_images::{RowSize, abs_row_cache_key};

/// The Podcasts section's neutral frames over the stub `App` a test holds.
fn section_of(app: &mut App) -> GuiLibrarySection {
    with_stub_gui(app, |core| section(core, 1, Some("Podcasts")))
}

/// The row id one episode's frame carries: its encoded identity.
fn episode_key(show: &str, episode: &str) -> String {
    GuiPodcastEpisodeId::new(show.to_owned(), episode.to_owned()).encode()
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

/// The publish instant of an episode published `days` days ago: the age the
/// `Incoming` band's rolling window measures.
fn days_ago(days: u64) -> u64 {
    current_time_secs().saturating_sub(days * 86_400)
}

/// Seed the library's `Incoming` window.
fn seed_window(app: &mut App, window: IncomingWindow) {
    with_stub_gui(app, |core| {
        set_podcast_window(&core.app, &mut core.gui, 1, window);
    });
}

/// A stub `App` whose podcast library 1 holds the shows and the caches a landed
/// catalog and episode fan-out leave: `show-a` with episodes three, ten, and
/// twenty days old plus an undated one (the three-day-old one resuming),
/// `show-b` with one finished two-day-old episode, `show-c` landed holding no
/// episode, and `show-d` whose episode fetch has not landed and whose catalog
/// declares no count.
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
        None,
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
        None,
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
fn tree_rows_of(app: &mut App) -> Vec<GuiListRowFrame> {
    with_stub_gui(app, |core| tree_rows(&core.app, &core.gui, 1))
}

/// The band rows' keys, in paint order.
fn band_keys(rows: &[GuiListRowFrame]) -> Vec<&str> {
    rows.iter()
        .filter(|row| row.role == GuiRowRole::Collection)
        .map(|row| row.key.as_str())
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

/// The row key of one episode under the `Incoming` band.
fn incoming_key(show: &str, episode: &str) -> String {
    keys::incoming_episode(&episode_key(show, episode))
}

/// The row key of one episode under its show's band.
fn show_band_key(show: &str, episode: &str) -> String {
    keys::show_episode(show, &episode_key(show, episode))
}

/// Contract (design D3): the tree paints `Incoming` first with its episodes
/// under it, then the spacer, then one band for each show that holds an episode
/// in the show list's title order — a show whose landed detail holds no episode
/// paints no band.
#[test]
fn the_tree_orders_its_bands_and_hides_a_show_holding_no_episode() {
    let _guard = TestStateDirGuard::new();
    let mut app = podcast_tree_app();

    let rows = tree_rows_of(&mut app);
    let keys: Vec<&str> = rows.iter().map(|row| row.key.as_str()).collect();
    let spacer = keys
        .iter()
        .position(|key| *key == "podcast-spacer:shows")
        .expect("the tree paints its spacer");

    assert_eq!(
        band_keys(&rows),
        [
            "podcast-group:incoming",
            "podcast-group:show:show-a",
            "podcast-group:show:show-b",
            "podcast-group:show:show-d",
        ],
        "Incoming opens the tree and the bands follow the show list's title \
         order with no band for the empty show"
    );
    assert_eq!(
        keys[spacer - 1],
        incoming_key("show-a", "a-3d"),
        "the spacer follows the Incoming band's last episode row"
    );
    assert_eq!(
        keys[spacer + 1],
        "podcast-group:show:show-a",
        "the first show band follows the spacer"
    );
}

/// Contract (design D3): `Incoming` holds exactly the cached episodes the
/// rolling window covers, the band counts them, and the switch marks the
/// active window.
#[test]
fn the_incoming_band_keeps_only_the_episodes_inside_its_window() {
    let _guard = TestStateDirGuard::new();
    let mut app = podcast_tree_app();

    let seven = tree_rows_of(&mut app);
    seed_window(&mut app, IncomingWindow::Days14);
    let fourteen = tree_rows_of(&mut app);
    seed_window(&mut app, IncomingWindow::Days30);
    let thirty = tree_rows_of(&mut app);

    assert_eq!(
        episodes_under(&seven, "podcast-group:incoming"),
        [
            incoming_key("show-b", "b-finished"),
            incoming_key("show-a", "a-3d"),
        ],
        "the default 7d window keeps the last week alone"
    );
    assert_eq!(
        episodes_under(&fourteen, "podcast-group:incoming"),
        [
            incoming_key("show-b", "b-finished"),
            incoming_key("show-a", "a-3d"),
            incoming_key("show-a", "a-10d"),
        ],
        "the 14d window reaches ten days back"
    );
    assert_eq!(
        episodes_under(&thirty, "podcast-group:incoming").len(),
        4,
        "the 30d window holds every dated episode"
    );
    assert_eq!(
        trailing_text(&thirty, "podcast-group:incoming").as_deref(),
        Some("4 episodes"),
        "the band counts the episodes its window keeps"
    );
    let switch = tree_row(&thirty, "podcast-group:incoming")
        .switch
        .as_ref()
        .expect("the Incoming band carries its window switch");
    assert_eq!(
        switch
            .options
            .iter()
            .map(|option| (option.key.as_str(), option.active))
            .collect::<Vec<_>>(),
        [("7d", false), ("14d", false), ("30d", true)],
        "the switch marks the active window"
    );
}

/// Contract (design D3): the window narrows by age alone, so a finished episode
/// and a resuming one stay in `Incoming` with their own play marks, while an
/// episode carrying no publish instant stays out of it.
#[test]
fn the_incoming_band_keeps_a_finished_and_a_resuming_episode_and_drops_an_undated_one() {
    let _guard = TestStateDirGuard::new();
    let mut app = podcast_tree_app();

    let rows = tree_rows_of(&mut app);

    assert_eq!(
        tree_row(&rows, &incoming_key("show-b", "b-finished")).play,
        Some(GuiHomeRowStateFrame::Played),
        "a finished episode keeps its played mark"
    );
    assert_eq!(
        tree_row(&rows, &incoming_key("show-a", "a-3d")).play,
        Some(GuiHomeRowStateFrame::Active { progress: Some(50) }),
        "a resuming episode keeps its resume mark"
    );
    assert!(
        !episodes_under(&rows, "podcast-group:incoming")
            .contains(&incoming_key("show-a", "a-undated")),
        "an episode with no publish instant has no place on a timeline"
    );
}

/// Contract (design D3): both `Incoming` and every show band run their episodes
/// newest first by publish instant, an undated episode last.
#[test]
fn both_bands_order_their_episodes_newest_first() {
    let _guard = TestStateDirGuard::new();
    let mut app = podcast_tree_app();
    seed_window(&mut app, IncomingWindow::Days30);

    let rows = tree_rows_of(&mut app);

    assert_eq!(
        episodes_under(&rows, "podcast-group:incoming"),
        [
            incoming_key("show-b", "b-finished"),
            incoming_key("show-a", "a-3d"),
            incoming_key("show-a", "a-10d"),
            incoming_key("show-a", "a-20d"),
        ],
        "Incoming runs the newest episode first across the shows"
    );
    assert_eq!(
        episodes_under(&rows, "podcast-group:show:show-a"),
        [
            show_band_key("show-a", "a-3d"),
            show_band_key("show-a", "a-10d"),
            show_band_key("show-a", "a-20d"),
            show_band_key("show-a", "a-undated"),
        ],
        "a show band runs newest first too, with its undated episode last"
    );
}

/// Contract (design D3): a show band counts the episodes the show's landed
/// detail caches, and the count its catalog declares while that detail has not
/// landed — no cell while neither names one.
#[test]
fn a_show_band_counts_the_cached_episodes_or_else_the_catalogs_count() {
    let _guard = TestStateDirGuard::new();
    let mut app = podcast_tree_app();

    let unlanded = tree_rows_of(&mut app);
    app.edit_audiobookshelf_browse_state_for_test(1, |state| {
        state
            .shows
            .iter_mut()
            .filter(|show| show.library_item_id == "show-d")
            .for_each(|show| show.num_episodes = Some(3));
    });
    let landed = tree_rows_of(&mut app);

    assert_eq!(
        trailing_text(&landed, "podcast-group:show:show-a").as_deref(),
        Some("4 episodes"),
        "a landed show counts its cached episodes"
    );
    assert_eq!(
        trailing_text(&landed, "podcast-group:show:show-b").as_deref(),
        Some("1 episode"),
        "one episode reads in the singular"
    );
    assert_eq!(
        trailing_text(&unlanded, "podcast-group:show:show-d"),
        None,
        "a show whose count has not landed paints no cell"
    );
    assert_eq!(
        trailing_text(&landed, "podcast-group:show:show-d").as_deref(),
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

    let rows = tree_rows_of(&mut app);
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
            .insert(1, Some(GuiPodcastGroup::Show("show-b".to_owned())));
    });

    let opened = section_of(&mut app).list;

    assert_eq!(closed.open_seed, None, "a closed tree opens no band");
    assert_eq!(
        opened.open_seed.as_ref().map(GuiRowKey::as_str),
        Some("podcast-group:show:show-b"),
        "the frame opens the band the core holds open"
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
    let encoded = GuiPodcastEpisodeId::new("show-b".to_owned(), "b-new".to_owned()).encode();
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
        Some(keys::show_episode("show-b", &encoded).as_str()),
        "the frame marks the row the select command picked"
    );
}
