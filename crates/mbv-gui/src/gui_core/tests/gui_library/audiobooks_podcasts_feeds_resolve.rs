//! Tests of the Audiobooks, Podcasts, and Feeds destinations' neutral list acts
//! (gui-component-architecture design D7, task 13.14): the core resolves an act
//! keyed by a row's stable identity to the command the destination's own press
//! path sends, so the identity the frame carries is the one the play addresses.
//! The projections read the seeded `App` data alone, so no Service, worker, or
//! mock transport runs.

use super::*;
use crate::bridge::frame::list::GuiRowKey;
use crate::bridge::intent::GuiListAct;

/// The command the active destination resolves `act` to over `app`.
fn resolved(app: &mut App, act: &GuiListAct) -> Option<GuiLibraryCommand> {
    with_stub_gui(app, |core| core.resolve_library_list(act))
}

/// A stub `App` whose book library 0 is the active destination and holds one
/// book.
fn audiobooks_app() -> App {
    let mut app = make_app_stub();
    app.seed_gui_abs_libraries_for_test();
    app.seed_gui_abs_books_for_test(
        0,
        &[("book-a", "A Book", Some("An Author"), "Author", 60.0, None)],
    );
    app.seed_active_tab_for_test(TabSelection::library(ServiceKind::Audiobookshelf, 0));
    app
}

/// A stub `App` whose podcast library 1 is the active destination and holds one
/// show with one episode.
fn podcasts_app() -> App {
    let mut app = make_app_stub();
    app.seed_gui_abs_libraries_for_test();
    app.seed_gui_podcast_shows_for_test(1, &[("show-a", "Show A")]);
    app.seed_gui_podcast_episodes_for_test(
        1,
        "show-a",
        None,
        &[("a-old", "A Old", None, Some(1_700_000_000), Some(600.0))],
    );
    app.seed_active_tab_for_test(TabSelection::library(ServiceKind::Audiobookshelf, 1));
    app
}

/// The key of the podcast tree's episode row that paints `title` (change
/// `podcasts-grouped-tree-view` design D3): the branch-scoped key the core's
/// own section carries, so the act a test sends is the one the window sends.
fn episode_row_key(app: &mut App, title: &str) -> String {
    with_stub_gui(app, GuiCore::gui_library_section)
        .expect("the presented podcast destination paints a section")
        .list
        .rows
        .iter()
        .find(|row| row.depth == 1 && row.cells.title == title)
        .map(|row| row.key.as_str().to_owned())
        .expect("the tree paints the episode row")
}

/// A stub `App` whose Feeds tab is the active destination and holds one
/// subscription whose fetch landed one entry.
fn feeds_app() -> App {
    let mut app = make_app_stub();
    app.seed_gui_feeds_for_test(&[("Feed A", "https://example.test/a")]);
    app.seed_active_tab_for_test(TabSelection::Feeds);
    app.send_gui_feed_fetch_result_for_test(0, &[("a-old", Some(100))]);
    assert!(
        app.drain_feed_tab_results_for_test(),
        "the fetch's result drained"
    );
    app
}

/// Contract (design D7): a double-click on a book row plays the book the row
/// names, addressed by the book's stable id.
#[test]
fn an_audiobooks_book_row_activate_plays_the_book() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = audiobooks_app();
    let key = gui_audiobooks_projection(&mut app, 0).rows[0].id.clone();

    assert_eq!(
        resolved(&mut app, &GuiListAct::Activate(GuiRowKey::new(key))),
        Some(GuiLibraryCommand::Row {
            dest: GuiRowDestination::Abs { lib_idx: 0 },
            verb: GuiRowVerb::Play,
            id: "book-a".to_string(),
        })
    );
}

/// Contract (design D3, D7): a press on an episode row selects the row's
/// branch-scoped key, and a double-click plays the episode the row names,
/// addressed by its `(show, episode)` identity — an episode id alone names no
/// row across shows.
#[test]
fn a_podcasts_episode_row_selects_its_key_and_plays_the_episode_by_its_identity() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = podcasts_app();
    let key = episode_row_key(&mut app, "A Old");
    let identity = GuiPodcastEpisodeId::new("show-a".to_string(), "a-old".to_string());

    assert_eq!(
        resolved(&mut app, &GuiListAct::Press(GuiRowKey::new(key.clone()))),
        Some(GuiLibraryCommand::Row {
            dest: GuiRowDestination::Podcasts { lib_idx: 1 },
            verb: GuiRowVerb::Select,
            id: key.clone(),
        }),
        "a press picks the row by its branch-scoped key"
    );
    assert_eq!(
        resolved(&mut app, &GuiListAct::Activate(GuiRowKey::new(key))),
        Some(GuiLibraryCommand::Row {
            dest: GuiRowDestination::Podcasts { lib_idx: 1 },
            verb: GuiRowVerb::Play,
            id: identity.encode(),
        }),
        "a double-click plays the episode the row names"
    );
}

/// Contract (design D3): a category band and the spacer name no episode, so a
/// press and a right press on them resolve nothing — only an episode row is a
/// pick or a menu.
#[test]
fn a_podcast_band_and_the_spacer_take_no_press_and_no_menu() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = podcasts_app();
    let incoming = GuiRowKey::new("podcast-group:incoming");
    let spacer = GuiRowKey::new("podcast-spacer:shows");

    assert_eq!(
        resolved(&mut app, &GuiListAct::Press(incoming.clone())),
        None,
        "the Incoming band picks no episode"
    );
    assert_eq!(
        resolved(&mut app, &GuiListAct::Menu(incoming)),
        None,
        "the Incoming band opens no row menu"
    );
    assert_eq!(
        resolved(&mut app, &GuiListAct::Press(spacer.clone())),
        None,
        "the spacer picks no episode"
    );
    assert_eq!(
        resolved(&mut app, &GuiListAct::Menu(spacer)),
        None,
        "the spacer opens no row menu"
    );
}

/// Contract (design D3, D4): the rows-in-view report maps each painted episode
/// row to its canonical identity, which the row-art fetch matches, and carries
/// no band or spacer — they paint no thumb.
#[test]
fn the_podcast_rows_in_view_map_a_tree_row_to_its_canonical_identity() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = podcasts_app();
    let key = episode_row_key(&mut app, "A Old");
    let identity = GuiPodcastEpisodeId::new("show-a".to_string(), "a-old".to_string()).encode();

    assert_eq!(
        resolved(
            &mut app,
            &GuiListAct::RowsInView(vec![
                GuiRowKey::new(key),
                GuiRowKey::new("podcast-group:incoming"),
                GuiRowKey::new("podcast-spacer:shows"),
            ])
        ),
        Some(GuiLibraryCommand::RowsInView {
            scope: GuiRowArtScope::Podcasts,
            ids: vec![identity],
        })
    );
}

/// Contract (design D7): a double-click on an entry row plays the entry the row
/// names, addressed by its `(subscription url, guid)` identity — two
/// subscriptions can publish the same guid.
#[test]
fn a_feeds_entry_row_activate_plays_the_entry_by_its_identity() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = feeds_app();
    let key = gui_feeds_projection_seeded(&app).list.rows[0].id.clone();
    let identity = GuiFeedEntryId::new("https://example.test/a".to_string(), "a-old".to_string());

    assert_eq!(
        resolved(&mut app, &GuiListAct::Activate(GuiRowKey::new(key))),
        Some(GuiLibraryCommand::Row {
            dest: GuiRowDestination::Feeds,
            verb: GuiRowVerb::Play,
            id: identity.encode(),
        })
    );
}
