//! The Library section's library icons (`add-miniview-navigation-rail` design
//! D6, row 5.4): the libraries it lists once each, and the `setLibraryIcon`
//! arm that saves a choice. The tests read the core's projection and open no
//! window.

use super::*;

/// The stable id of the aggregate's lead library, which mints its icon key.
const FILMS_ID: &str = "1234";

/// A stub `App` whose two Movies libraries aggregate into one destination, and
/// whose one feed subscription presents the Feeds tab: the sections the Library
/// list names once, and never.
fn app_with_an_aggregate_and_feeds() -> App {
    let mut app = make_app_stub();
    for (name, id) in [("Films", FILMS_ID), ("Home Films", "5678")] {
        let mut library = make_item(name, "CollectionFolder");
        library.id = id.to_string();
        library.collection_type = "movies".to_string();
        library.is_folder = true;
        app.push_library_for_test(LibraryTab::new(library));
    }
    app.seed_gui_feeds_for_test(&[("Feed A", "https://example.test/a")]);
    app
}

/// Contract (spec `gui-settings-screen` *Library icons are edited in the Library
/// section*): the Library section lists each presented library once — an
/// aggregate destination is one library, saved under its own key — and names
/// neither Queue nor Playlists, which are no destinations, nor Feeds, which
/// mints no key.
#[test]
fn an_aggregate_is_one_library_and_the_sections_without_a_key_are_none() {
    let core = GuiCore::new(app_with_an_aggregate_and_feeds());

    let entries: Vec<(String, String, bool)> = core
        .gui_settings_library_icons()
        .into_iter()
        .map(|entry| (entry.library, entry.label, entry.saved))
        .collect();

    assert_eq!(
        entries,
        [("emby:1234".to_owned(), "movies".to_owned(), false)],
        "one entry: the aggregate under its lead's key, with no saved choice"
    );
}

/// Contract (design D6, the spec's *Picking a choice SHALL apply and save it*):
/// the `setLibraryIcon` command saves the icon key under the library's own key.
#[test]
fn a_library_icon_command_saves_the_choice() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut core = GuiCore::new(app_with_an_aggregate_and_feeds());
    core.open_gui_settings_at(GuiSettingsSection::Library);

    core.apply_gui_settings_command(GuiSettingsCommand::SetLibraryIcon {
        library: format!("emby:{FILMS_ID}"),
        icon: Some(GuiLibraryIcon::Trophy),
    });

    assert_eq!(
        core.app().with_config(|config| config
            .library_icons
            .get(&format!("emby:{FILMS_ID}"))
            .cloned()),
        Some(GuiLibraryIcon::Trophy.key().to_owned()),
        "the choice reached the App's config under the library's key"
    );
}
