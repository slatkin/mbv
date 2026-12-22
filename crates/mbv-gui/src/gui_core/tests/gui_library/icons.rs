//! The tab bar's icon choice (`add-miniview-navigation-rail` design D6, row
//! 5.3): a library's saved choice paints before the icon of its type, an icon
//! key this build does not know acts as automatic, and an aggregate
//! destination is one library, so its own choice paints its tab and its
//! members' type's icon stands in when it has none. The tests read the frame's
//! tabs and open no window.

use super::*;
use mbv_config::LibraryAggregation;
use rstest::rstest;

/// The stable id of the first Movies library, the library a saved choice names.
const FILMS_ID: &str = "1234";

/// A stub `App` presenting two Movies libraries that do not aggregate, each
/// with a stable id: the fixture a per-library choice is saved against.
fn app_with_two_movie_libraries() -> App {
    let mut app = app_with_movie_libraries();
    app.config_for_test(|config| {
        config.library_aggregation.insert(
            "movies".to_string(),
            LibraryAggregation {
                aggregate_libraries: false,
                aggregate_name: None,
            },
        );
    });
    app
}

/// A stub `App` whose two Movies libraries aggregate: the default setting
/// presents them as one destination at the first member's position.
fn app_with_aggregated_movie_libraries() -> App {
    app_with_movie_libraries()
}

/// A stub `App` whose catalog holds Films and Home Films as Movies libraries.
fn app_with_movie_libraries() -> App {
    let mut app = make_app_stub();
    for (name, id) in [("Films", FILMS_ID), ("Home Films", "5678")] {
        let mut library = make_item(name, "CollectionFolder");
        library.id = id.to_string();
        library.collection_type = "movies".to_string();
        library.is_folder = true;
        app.push_library_for_test(LibraryTab::new(library));
    }
    app
}

/// Save `icon` as the first Movies library's choice, or save nothing for the
/// automatic one.
fn save_films_choice(app: &mut App, icon: Option<&str>) {
    if let Some(icon) = icon {
        app.config_for_test(|config| {
            config
                .library_icons
                .insert(format!("emby:{FILMS_ID}"), icon.to_string());
        });
    }
}

/// The icon the tab labelled `label` paints, or `None` when no tab carries it.
fn tab_icon(app: &App, label: &str) -> Option<GuiLibraryIcon> {
    gui_library_tabs(app)
        .tabs
        .into_iter()
        .find(|tab| tab.label == label)
        .map(|tab| tab.icon)
}

/// Contract (design D6; spec `gui-library-icons` *The user can override a
/// library's icon*): a library's saved choice paints its tab, and an icon key
/// this build does not know paints the icon of the library's type, so a saved
/// choice the GUI does not know acts as automatic.
#[rstest]
#[case::a_known_key_wins(Some("trophy"), GuiLibraryIcon::Trophy)]
#[case::an_unknown_key_acts_as_automatic(Some("not-a-known-icon"), GuiLibraryIcon::Movies)]
#[case::no_saved_choice_paints_the_type(None, GuiLibraryIcon::Movies)]
fn a_librarys_saved_choice_paints_its_tab(
    #[case] saved: Option<&str>,
    #[case] icon: GuiLibraryIcon,
) {
    let mut app = app_with_two_movie_libraries();
    save_films_choice(&mut app, saved);

    assert_eq!(
        tab_icon(&app, "Films"),
        Some(icon),
        "the library's tab painted another icon than the one saved for it"
    );
}

/// Contract (design D1, D6; spec `gui-library-icons` *The user can override a
/// library's icon* and `gui-settings-screen` *The Library section lists each
/// library*): an aggregate destination is one library, saved under its own
/// destination identity, so a choice made on it paints the aggregate's tab and
/// no choice leaves its members' type's icon.
#[rstest]
#[case::a_saved_choice_wins(Some("trophy"), GuiLibraryIcon::Trophy)]
#[case::no_saved_choice_paints_the_members_type(None, GuiLibraryIcon::Movies)]
fn an_aggregate_paints_its_saved_choice_before_its_members_type_icon(
    #[case] saved: Option<&str>,
    #[case] icon: GuiLibraryIcon,
) {
    let mut app = app_with_aggregated_movie_libraries();
    save_films_choice(&mut app, saved);

    assert_eq!(
        tab_icon(&app, "movies"),
        Some(icon),
        "the aggregate destination painted neither its saved choice nor its members' type's icon"
    );
}
