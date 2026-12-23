//! Tests of the Search results' and the Hero's neutral acts
//! (gui-component-architecture design D7, task 13.16): a Search result opens
//! the item its row names, and a Hero action runs the command of the item the
//! Hero shows, keyed by that item's stable identity rather than a row
//! position. The projections read the seeded `App` and GUI state alone, so no
//! Service, worker, or mock transport runs.

use super::*;
use crate::bridge::frame::hero::GuiHeroActionId;
use crate::bridge::frame::list::GuiRowKey;
use crate::bridge::intent::{GuiHeroAct, GuiListAct, GuiPressMode};
use crate::gui_core::GuiHomeRowId;
use mbv_ui_model::context_menu::FindInLibraryRequest;
use mbv_ui_model::search_sidebar::{GlobalSearchHit, SearchScope, SearchService};
use mbv_ui_msg::QueueInsertAt;
use rstest::rstest;

/// The stub's plain Emby library id.
const MOVIES: &str = "lib-movies";

/// The row key and item id the Search and Emby cases share, so the two
/// resolutions name one item.
const MOVIE: &str = "movie-1";

/// The Search hit's own Service-qualified key, the identity its row paints.
const SEARCH_KEY: &str = "emby:movie-1";

/// One Movie row, addressed by `id`.
fn movie(id: &str) -> EmbyItem {
    let mut item = make_item("Movie One", "Movie");
    item.id = id.to_string();
    item
}

/// One landed Emby hit, keyed by its own Service-qualified key and landing on
/// the Movie row `id` names, with that row's item as its own menu identity.
fn search_hit(id: &str) -> GlobalSearchHit {
    GlobalSearchHit {
        key: SEARCH_KEY.to_owned(),
        service: SearchService::Emby,
        title: "Movie One".to_owned(),
        subtitle: Some("Movie".to_owned()),
        target: FindInLibraryRequest::Emby {
            item_id: id.to_owned(),
            item_type: "Movie".to_owned(),
        },
        menu_item: Some(Box::new(movie(id))),
    }
}

/// A stub `GuiCore` whose Search store holds one landed Emby hit.
fn search_core() -> GuiCore {
    let mut core = GuiCore::new(make_app_stub());
    core.gui_search_query("movie".to_owned(), SearchScope::All);
    let query_id = core.gui.search.query_id;
    core.app_mut().send_gui_search_result_for_test(
        query_id,
        SearchService::Emby,
        vec![search_hit(MOVIE)],
    );
    assert!(core.drain_gui_search_results(), "the result applied");
    core
}

/// Contract (design D7, D2 of `expand-global-search-services`): a double-click
/// on a Search hit activates the key its row carries, and a key the store no
/// longer holds — or a Group heading's — opens nothing.
#[rstest]
#[case::carried_row(
    GuiRowKey::new(SEARCH_KEY),
    Some(GuiLibraryCommand::SearchActivate {
        key: SEARCH_KEY.to_string(),
    }),
)]
#[case::stale_row(GuiRowKey::new("emby:movie-gone"), None)]
#[case::group_heading(GuiRowKey::new("heading:emby"), None)]
fn a_search_result_opens_the_item_its_row_names(
    #[case] key: GuiRowKey,
    #[case] expected: Option<GuiLibraryCommand>,
) {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let core = search_core();

    assert_eq!(
        core.resolve_search_list(GuiPressMode::Plain, &GuiListAct::Activate(key)),
        expected,
        "a result's double-click opens the item that row named"
    );
}

/// Contract (change `expand-global-search-services` design D2): a right press on
/// a Search result never does a left press's work — it opens no hit — while a
/// plain press still opens the item its row names.
#[test]
fn a_right_press_on_a_search_result_opens_no_hit() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let core = search_core();
    let key = GuiRowKey::new(SEARCH_KEY);

    assert_eq!(
        core.resolve_search_list(GuiPressMode::Context, &GuiListAct::Press(key.clone())),
        None,
        "a right press opens nothing"
    );
    assert_eq!(
        core.resolve_search_list(GuiPressMode::Plain, &GuiListAct::Press(key)),
        Some(GuiLibraryCommand::SearchActivate {
            key: SEARCH_KEY.to_string(),
        }),
        "a plain press still opens the hit"
    );
}

/// Contract (change `expand-global-search-services`): a right press on a Search
/// result opens that hit's own row menu, naming the hit the press named, while
/// the press itself still opens no hit (commit 869663eaf).
#[test]
fn a_right_press_on_a_search_result_opens_the_hits_row_menu() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let core = search_core();

    assert_eq!(
        core.resolve_search_list(
            GuiPressMode::Context,
            &GuiListAct::Menu(GuiRowKey::new(SEARCH_KEY)),
        ),
        Some(GuiLibraryCommand::row_menu(GuiLibraryMenuRow::Search(
            SEARCH_KEY.to_string()
        ))),
        "the right press opens the row menu of the hit its row names"
    );
}

/// The destination whose Hero act a case resolves.
#[derive(Clone, Copy, Debug)]
enum Site {
    /// Home, whose Hero shows one Continue watching row.
    Home,
    /// A plain Emby library, whose Hero shows one All-view row.
    Emby,
}

/// A stub `App` whose Home destination holds one Continue watching row.
fn home_app() -> App {
    let mut app = make_app_stub();
    app.seed_home_content_for_test(vec![movie("cw-1")]);
    app.seed_active_tab_for_test(TabSelection::Home);
    crate::gui_core::test_support::stub_gui_state(|gui| {
        gui.home_selection
            .set(GuiHomeRowId::Continue("cw-1".to_owned()));
    });
    app
}

/// A stub `App` whose plain Emby library is the active destination and whose
/// root store holds one landed row.
fn emby_app() -> App {
    let mut app = make_app_stub();
    let mut library = make_item("Movies", "CollectionFolder");
    library.id = MOVIES.into();
    library.collection_type = "movies".into();
    let mut tab = LibraryTab::new(library);
    tab.nav_stack.push(level(MOVIES, "Movies", Vec::new()));
    app.push_library_for_test(tab);
    app.seed_active_tab_for_test(TabSelection::library(ServiceKind::Emby, 0));
    app.seed_gui_emby_roots_for_test(0, vec![movie(MOVIE)]);
    crate::gui_core::test_support::gui_emby_select(&mut app, 0, MOVIE);
    app
}

/// The stub `App` at `site`.
fn app_at(site: Site) -> App {
    match site {
        Site::Home => home_app(),
        Site::Emby => emby_app(),
    }
}

/// The command the active destination at `site` resolves `act` to.
fn hero_resolved(site: Site, act: &GuiHeroAct) -> Option<GuiLibraryCommand> {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = app_at(site);
    with_stub_gui(&mut app, |core| core.resolve_library_hero(act))
}

/// Contract (design D7, D12): Play and Enqueue on a destination's Hero run
/// that item's own play and enqueue commands, and the heart writes the item the
/// Hero shows — none of them names a row position.
#[rstest]
#[case::home_play(
    Site::Home,
    GuiHeroAct::Action(GuiHeroActionId::new("play")),
    GuiLibraryCommand::HomeRow {
        verb: GuiRowVerb::Play,
        row: GuiHomeRowId::Continue("cw-1".to_string()),
    },
)]
#[case::home_enqueue(
    Site::Home,
    GuiHeroAct::Action(GuiHeroActionId::new("enqueue")),
    GuiLibraryCommand::HomeRow {
        verb: GuiRowVerb::Queue(QueueInsertAt::Tail),
        row: GuiHomeRowId::Continue("cw-1".to_string()),
    },
)]
#[case::emby_play(
    Site::Emby,
    GuiHeroAct::Action(GuiHeroActionId::new("play")),
    GuiLibraryCommand::Row {
        dest: GuiRowDestination::Emby { lib_idx: 0 },
        verb: GuiRowVerb::Play,
        id: MOVIE.to_string(),
    },
)]
#[case::emby_enqueue(
    Site::Emby,
    GuiHeroAct::Action(GuiHeroActionId::new("enqueue")),
    GuiLibraryCommand::Row {
        dest: GuiRowDestination::Emby { lib_idx: 0 },
        verb: GuiRowVerb::Queue(QueueInsertAt::Tail),
        id: MOVIE.to_string(),
    },
)]
#[case::emby_heart(
    Site::Emby,
    GuiHeroAct::SetFavourite(true),
    GuiLibraryCommand::SetFavourite {
        item_id: MOVIE.to_string(),
        favourite: true,
    },
)]
fn hero_acts_resolve_the_heros_own_item(
    #[case] site: Site,
    #[case] act: GuiHeroAct,
    #[case] expected: GuiLibraryCommand,
) {
    assert_eq!(
        hero_resolved(site, &act),
        Some(expected),
        "a Hero act runs the command of the item the Hero shows"
    );
}
