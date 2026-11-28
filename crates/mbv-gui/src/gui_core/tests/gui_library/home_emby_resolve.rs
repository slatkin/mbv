//! Tests of the Home and plain Emby destinations' neutral list acts
//! (gui-component-architecture design D7, task 13.13): the core resolves an
//! Activate keyed by a row's stable identity to the play command the
//! destination's own double-click runs, and the Favourites view resolves the
//! same item id through the shared play command. The projections read the
//! seeded `App` and GUI state alone, so no Service, worker, or mock transport
//! runs.

use super::*;
use crate::bridge::frame::list::GuiRowKey;
use crate::bridge::intent::GuiListAct;
use crate::gui_core::GuiHomeRowId;
use crate::gui_core::gui_library::GuiSectionRequest;
use rstest::rstest;

/// The stub's plain Emby library id.
const MOVIES: &str = "lib-movies";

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
    app.seed_active_tab_for_test(TabSelection::EmbyLibrary(0));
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

/// Contract (design D7): a double-click on a Home row plays that row; a
/// double-click on a plain Emby library row plays that item; and a double-click
/// on a Favourites row plays the same item through the shared play command.
#[rstest]
#[case::home_continue(
    Site::Home,
    GuiRowKey::new("home-continue:cw-1"),
    GuiLibraryCommand::HomePlay {
        row: GuiHomeRowId::Continue("cw-1".to_string()),
    },
)]
#[case::emby_row(
    Site::Emby,
    GuiRowKey::new(MOVIE),
    GuiLibraryCommand::EmbyPlay {
        lib_idx: 0,
        item_id: MOVIE.to_string(),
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
