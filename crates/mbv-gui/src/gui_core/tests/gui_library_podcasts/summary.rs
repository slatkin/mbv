//! The Podcasts destination's summary panel (change `library-summary-panel`
//! design D4): the `Recent` tab's rows — the rolling window that keeps and
//! drops them, their newest-first order and the undated episode they leave out,
//! the Hide played filter, the Square card, and the pick the Hero follows — and
//! the window each library of the kind keeps for itself. The fixtures seed a
//! stub `App` alone, so no Service, worker, or mock transport runs.

use super::*;
use crate::bridge::frame::hero::GuiHeroActionId;
use crate::bridge::frame::summary::{GuiSummaryArtShape, GuiSummaryFrame};
use crate::bridge::intent::GuiHeroAct;
use crate::gui_core::gui_library::podcasts::podcast_window;
use mbv_ui_model::feed::IncomingWindow;
use mbv_ui_model::feed_age::current_time_secs;

/// The publish instant of an episode published `days` days ago: the age the
/// `Recent` tab's rolling window measures.
fn days_ago(days: u64) -> u64 {
    current_time_secs().saturating_sub(days * 86_400)
}

/// The row key of one episode on the panel's `Recent` card.
fn recent_key(show: &str, episode: &str) -> String {
    let encoded = GuiPodcastEpisodeId::new(show.to_owned(), episode.to_owned()).encode();
    format!("podcast-recent:{encoded}")
}

/// The row keys the panel paints, in paint order.
fn painted(frame: &GuiSummaryFrame) -> Vec<String> {
    frame
        .rows
        .iter()
        .map(|row| row.key.as_str().to_owned())
        .collect()
}

/// The `Recent` window option the panel marks active.
fn active_window(frame: &GuiSummaryFrame) -> Option<String> {
    frame
        .window_switch
        .as_ref()?
        .options
        .iter()
        .find(|option| option.active)
        .map(|option| option.key.as_str().to_owned())
}

/// A stub `App` whose podcast library 1 holds the caches a landed catalog and
/// episode fan-out leave: `show-a` with episodes three, ten, and twenty days old
/// plus an undated one (the three-day-old one resuming), and `show-b` with one
/// finished two-day-old episode.
fn window_app() -> App {
    let mut app = podcast_app();
    app.seed_gui_podcast_shows_for_test(1, &[("show-a", "Show A"), ("show-b", "Show B")]);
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
    app.seed_gui_podcast_progress_for_test(1, "show-a", "a-3d", 300.0, false);
    app.seed_gui_podcast_progress_for_test(1, "show-b", "b-finished", 1200.0, true);
    app
}

/// The panel the presented destination paints, as the Library section mints it.
fn panel(app: &mut App) -> GuiSummaryFrame {
    with_stub_gui(app, crate::gui_core::GuiCore::gui_library_section)
        .expect("the podcast destination paints its section")
        .summary
        .expect("the podcast destination paints its summary panel")
}

/// Apply one summary-panel act over the destination the tab shows.
fn apply_summary(app: &mut App, act: &crate::bridge::intent::GuiSummaryAct) {
    with_stub_gui(app, |core| core.resolve_library_summary(act));
}

/// Contract (design D4): the panel offers `Recent` alone, carries the
/// `7d` / `14d` / `30d` switch with the seven-day window active, and holds the
/// cached episodes the window covers, newest first, with no undated episode.
#[test]
fn recent_keeps_the_window_and_drops_an_undated_episode() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = window_app();

    let frame = panel(&mut app);

    assert_eq!(
        frame.tabs.iter().map(|tab| tab.tab).collect::<Vec<_>>(),
        [crate::bridge::frame::summary::GuiSummaryTab::Recent],
        "a Podcasts library offers Recent alone"
    );
    assert_eq!(
        frame.window_switch.as_ref().map(|switch| switch
            .options
            .iter()
            .map(|option| option.key.as_str().to_owned())
            .collect::<Vec<_>>()),
        Some(vec!["7d".to_owned(), "14d".to_owned(), "30d".to_owned()]),
        "the Recent tab carries the shared rolling-window switch"
    );
    assert_eq!(
        active_window(&frame).as_deref(),
        Some("7d"),
        "the default seven-day window is the one the switch marks"
    );
    assert_eq!(
        painted(&frame),
        [
            recent_key("show-b", "b-finished"),
            recent_key("show-a", "a-3d"),
        ],
        "the last week's episodes paint newest first, and the undated episode \
         has no place on a timeline"
    );
    assert_eq!(frame.art_shape, GuiSummaryArtShape::Square, "a square card");
    assert_eq!(frame.tabs[0].count, 2, "the tab counts the rows it paints");
}

/// Contract (design D4): the switch's wider window re-narrows the same cached
/// episodes with no fetch, newest first, and still excludes the undated one.
#[test]
fn a_wider_window_adds_the_older_episodes_in_place() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = window_app();

    apply_summary(
        &mut app,
        &crate::bridge::intent::GuiSummaryAct::SetWindow(GuiChoiceKey::new("30d")),
    );
    let frame = panel(&mut app);

    assert_eq!(
        active_window(&frame).as_deref(),
        Some("30d"),
        "the switch marks the window the press stored"
    );
    assert_eq!(
        painted(&frame),
        [
            recent_key("show-b", "b-finished"),
            recent_key("show-a", "a-3d"),
            recent_key("show-a", "a-10d"),
            recent_key("show-a", "a-20d"),
        ],
        "the thirty-day window holds every dated episode, newest first"
    );
}

/// Contract (design D4): Hide played drops the played cards, keeps the resuming
/// one, and the tab counts only the rows the panel shows.
#[test]
fn hide_played_drops_a_played_episode_and_keeps_a_resuming_one() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = window_app();

    apply_summary(
        &mut app,
        &crate::bridge::intent::GuiSummaryAct::SetHidePlayed(true),
    );
    let hidden = panel(&mut app);
    apply_summary(
        &mut app,
        &crate::bridge::intent::GuiSummaryAct::SetHidePlayed(false),
    );
    let shown = panel(&mut app);

    assert_eq!(
        painted(&hidden),
        [recent_key("show-a", "a-3d")],
        "the played card is hidden and the resuming one stays"
    );
    assert_eq!(hidden.tabs[0].count, 1, "the tab counts the rows it paints");
    assert_eq!(
        painted(&shown),
        [
            recent_key("show-b", "b-finished"),
            recent_key("show-a", "a-3d"),
        ],
        "disabling the toggle paints every card again"
    );
}

/// The Library section the presented destination paints.
fn section(app: &mut App) -> crate::bridge::frame::library::GuiLibrarySection {
    with_stub_gui(app, crate::gui_core::GuiCore::gui_library_section)
        .expect("the podcast destination paints its section")
}

/// Contract (design D7): a card's press stores the card's key, the panel marks
/// that card, the tree's frame carries the same pick and paints no row of it, so
/// the tree shows no mark, and the Hero shows the episode the card names — and
/// its Play control plays that episode.
#[test]
fn a_card_press_shows_the_hero_and_leaves_the_tree_unmarked() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = projection_app();
    ensure_gui_destination(&mut app, GuiDestinationKind::Podcasts { lib_idx: 1 });
    let key = recent_key("show-b", "b-new");

    let pressed = resolved(&mut app, &GuiListAct::Press(GuiRowKey::new(key.clone())))
        .expect("the card's press selects the episode it names");
    crate::gui_core::test_support::apply_gui_library_command(&mut app, pressed);

    let painted = section(&mut app);
    let panel = painted.summary.expect("the panel paints");
    let hero = painted.hero.expect("the Hero paints");
    assert_eq!(
        panel.selected.as_ref().map(GuiRowKey::as_str),
        Some(key.as_str()),
        "the panel marks the card the user pressed"
    );
    assert_eq!(
        painted.list.selected.as_ref().map(GuiRowKey::as_str),
        Some(key.as_str()),
        "the tree's frame carries the destination's one pick"
    );
    assert!(
        painted.list.rows.iter().all(|row| row.key.as_str() != key),
        "the tree paints no row of the card, so only the pressed surface highlights"
    );
    assert_eq!(hero.title, "B New", "the Hero shows the pressed episode");
    let play = with_stub_gui(&mut app, |core| {
        core.resolve_library_hero(&GuiHeroAct::Action(GuiHeroActionId::new("play")))
    });
    let identity = GuiPodcastEpisodeId::new("show-b".to_owned(), "b-new".to_owned());
    assert_eq!(
        play,
        Some(GuiLibraryCommand::Row {
            dest: GuiRowDestination::Podcasts { lib_idx: 1 },
            verb: GuiRowVerb::Play,
            id: identity.encode(),
        }),
        "the Hero's Play names the card's episode"
    );
}

/// A stub `App` whose catalog holds two podcast libraries: the stub's own, at
/// index one, and a second of the same kind after it.
fn two_podcast_libraries_app() -> App {
    let mut app = window_app();
    app.push_audiobookshelf_podcast_library_for_test(mbv_audiobookshelf::AudiobookshelfLibrary {
        id: "lib-abs-podcasts-b".into(),
        name: "Podcasts B".into(),
        media_type: "podcast".into(),
    });
    app
}

/// The rolling window each of the two podcast libraries holds.
fn held_windows(app: &mut App) -> (IncomingWindow, IncomingWindow) {
    with_stub_gui(app, |core| {
        (
            podcast_window(&core.app, &core.gui, 1),
            podcast_window(&core.app, &core.gui, 2),
        )
    })
}

/// Contract (design D4, D6): the rolling window is the library's own — each
/// Podcasts library keeps the window its panel stored, the switch marks it, and
/// the launch file names both under their own identities.
#[test]
fn each_podcast_library_keeps_its_own_window() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = two_podcast_libraries_app();

    apply_summary(
        &mut app,
        &crate::bridge::intent::GuiSummaryAct::SetWindow(GuiChoiceKey::new("14d")),
    );
    app.seed_active_tab_for_test(TabSelection::library(ServiceKind::Audiobookshelf, 2));
    apply_summary(
        &mut app,
        &crate::bridge::intent::GuiSummaryAct::SetWindow(GuiChoiceKey::new("30d")),
    );

    assert_eq!(
        held_windows(&mut app),
        (IncomingWindow::Days14, IncomingWindow::Days30),
        "each library keeps the window its own panel stored"
    );
    let saved = with_stub_gui(&mut app, |core| core.gui_launch_state());
    let days: Vec<(&str, mbv_config::GuiLaunchIncomingDays)> = saved
        .incoming_windows
        .iter()
        .map(|window| {
            let mbv_config::TabIdentity::ServiceLibrary { library_id, .. } = &window.destination
            else {
                panic!("a podcast library saves its own service library identity");
            };
            (library_id.as_str(), window.days)
        })
        .collect();
    assert_eq!(
        days,
        [
            (
                "lib-abs-podcasts",
                mbv_config::GuiLaunchIncomingDays::Days14
            ),
            (
                "lib-abs-podcasts-b",
                mbv_config::GuiLaunchIncomingDays::Days30
            ),
        ],
        "the launch file names each library's own window"
    );
}
