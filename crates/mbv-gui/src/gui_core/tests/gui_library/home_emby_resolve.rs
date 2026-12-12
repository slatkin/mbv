//! Tests of the Home and plain Emby destinations' neutral list acts
//! (gui-component-architecture design D7, task 13.13): the core resolves an
//! Activate keyed by a row's stable identity to the play command the
//! destination's own double-click runs, and the Favourites view resolves the
//! same item id through the shared play command. The feed-group home-video
//! library's one header dropdown resolves its Favourites entry to the
//! Favourites view and a category entry to the collection toggle. The
//! projections read the seeded `App` and GUI state alone, so no Service,
//! worker, or mock transport runs.

use super::*;
use crate::bridge::frame::list::{GuiChoiceId, GuiChoiceKey, GuiRowKey};
use crate::bridge::intent::{GuiHeroAct, GuiListAct};
use crate::gui_core::GuiHomeRowId;
use crate::gui_core::gui_library::GuiSectionRequest;
use rstest::rstest;

/// The stub's plain Emby library id.
const MOVIES: &str = "lib-movies";

/// The stub's feed-group home-video library id.
const YOUTUBE: &str = "lib-youtube";

/// The root folder of the home-video library's listing.
const CHANNEL: &str = "f-1";

/// The row key and item id the Emby and Favourites cases share, so the two
/// resolutions name one item.
const MOVIE: &str = "movie-1";

/// The destination whose list act a case resolves.
#[derive(Clone, Copy, Debug)]
enum Site {
    /// Home, over one Continue watching row.
    Home,
    /// A plain Emby library, over one All-view row.
    Emby,
    /// The same plain Emby library, whose view is Favourites.
    Favourites,
}

/// One Movie row, addressed by `id`.
fn movie(id: &str) -> EmbyItem {
    let mut item = make_item("Movie One", "Movie");
    item.id = id.to_string();
    item
}

/// One root folder of the home-video library's listing.
fn folder(id: &str) -> EmbyItem {
    let mut item = make_item("Channel 1", "Folder");
    item.id = id.to_string();
    item.is_folder = true;
    item
}

/// A stub `App` whose home-video library is the active destination in the
/// feed-group mode, with its root listing holding one folder.
fn home_video_app() -> App {
    let mut app = make_app_stub();
    let mut library = make_item("YouTube", "CollectionFolder");
    library.id = YOUTUBE.into();
    library.collection_type = "homevideos".into();
    library.is_folder = true;
    let mut tab = LibraryTab::new(library);
    tab.nav_stack
        .push(level(YOUTUBE, "YouTube", vec![folder(CHANNEL)]));
    app.push_library_for_test(tab);
    app.seed_active_tab_for_test(TabSelection::library(ServiceKind::Emby, 0));
    app.config_for_test(|config| config.feed_view_libraries.push("youtube".into()));
    app
}

/// A stub `App` whose Home destination holds one Continue watching row.
fn home_app() -> App {
    let mut app = make_app_stub();
    app.seed_home_content_for_test(vec![movie("cw-1")]);
    app.seed_active_tab_for_test(TabSelection::Home);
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
    app
}

/// The stub `App` at `site`.
fn app_at(site: Site) -> App {
    match site {
        Site::Home => home_app(),
        Site::Emby => emby_app(),
        Site::Favourites => {
            let app = emby_app();
            crate::gui_core::test_support::stub_gui_state(|gui| {
                gui.favourites.insert(
                    MOVIES.to_string(),
                    GuiSectionRequest::landed(vec![movie(MOVIE)]),
                );
                gui.library_views.insert(0, GuiLibraryView::Favourites);
            });
            app
        }
    }
}

/// The command the active destination at `site` resolves `act` to.
fn resolved(site: Site, act: &GuiListAct) -> Option<GuiLibraryCommand> {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = app_at(site);
    with_stub_gui(&mut app, |core| core.resolve_library_list(act))
}

/// Contract (user request 2026-11-29): the Home Hero's linked title opens the
/// selected row's place in its library, through the same item-navigation
/// command the queue menu's "Go to Library" entry runs.
#[test]
fn the_home_hero_title_opens_the_selected_rows_library_place() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = home_app();
    crate::gui_core::test_support::stub_gui_state(|gui| {
        gui.home_selection
            .set(crate::gui_core::GuiHomeRowId::Continue("cw-1".to_owned()));
    });

    assert_eq!(
        with_stub_gui(&mut app, |core| core
            .resolve_library_hero(&GuiHeroAct::Title)),
        Some(GuiLibraryCommand::GoToLibrary {
            item_id: "cw-1".to_string(),
            item_type: "Movie".to_string(),
        }),
        "the title act resolves the selected row's library navigation"
    );
}

/// Contract (design D7): a double-click on a Home row plays that row; a
/// double-click on a plain Emby library row plays that item; and a double-click
/// on a Favourites row plays the same item through the shared play command.
#[rstest]
#[case::home_continue(
    Site::Home,
    GuiRowKey::new("home-continue:cw-1"),
    GuiLibraryCommand::HomeRow {
        verb: GuiRowVerb::Play,
        row: GuiHomeRowId::Continue("cw-1".to_string()),
    },
)]
#[case::emby_row(
    Site::Emby,
    GuiRowKey::new(MOVIE),
    GuiLibraryCommand::Row {
        dest: GuiRowDestination::Emby { lib_idx: 0 },
        verb: GuiRowVerb::Play,
        id: MOVIE.to_string(),
    },
)]
#[case::favourites_row(
    Site::Favourites,
    GuiRowKey::new(MOVIE),
    GuiLibraryCommand::Play {
        item_id: MOVIE.to_string(),
    },
)]
fn activate_resolves_the_rows_own_play(
    #[case] site: Site,
    #[case] key: GuiRowKey,
    #[case] expected: GuiLibraryCommand,
) {
    assert_eq!(
        resolved(site, &GuiListAct::Activate(key)),
        Some(expected),
        "a row's double-click resolves the play command its own path runs"
    );
}

/// Contract (user requirement, one view dropdown): the home-video header's one
/// dropdown resolves its Favourites entry to the destination's Favourites view
/// and a category entry to the collection toggle.
#[rstest]
#[case::favourites(
    GuiLibraryView::Favourites.key(),
    GuiLibraryCommand::LibrarySetView {
        lib_idx: 0,
        view: GuiLibraryView::Favourites,
    },
)]
#[case::category(
    CHANNEL,
    GuiLibraryCommand::CollectionToggle {
        target: GuiCollectionTarget::EmbyFeed(0),
        key: CHANNEL.to_string(),
    },
)]
fn the_home_video_dropdown_resolves_its_entries(
    #[case] entry: &str,
    #[case] expected: GuiLibraryCommand,
) {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = home_video_app();
    let act = GuiListAct::Choose(GuiChoiceId::new("collections"), GuiChoiceKey::new(entry));

    assert_eq!(
        with_stub_gui(&mut app, |core| core.resolve_library_list(&act)),
        Some(expected),
        "the one dropdown's entries resolve to their own commands"
    );
}
