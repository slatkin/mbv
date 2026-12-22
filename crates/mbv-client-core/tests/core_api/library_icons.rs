//! The library icon choice's Settings save path (`add-miniview-navigation-rail`
//! design D6, row 5.2): the one `[library_icons]` entry `App` writes and the
//! automatic choice removes. The config directory is the test seam's, so no
//! test here reads or writes a real configuration.

use mbv_client_core::config::TestStateDirGuard;
use mbv_client_core::make_app_stub;
use std::collections::BTreeMap;

/// The `[library_icons]` table the config file holds after a save.
fn saved_icons() -> BTreeMap<String, String> {
    let text = std::fs::read_to_string(mbv_config::config_path()).unwrap();
    mbv_config::parse_config(&text).unwrap().library_icons
}

/// Contract (design D6; spec `gui-library-icons` *The user can override a
/// library's icon*): a chosen icon is one saved entry under the library's
/// stable key, and Automatic removes that entry, so the next launch loads the
/// automatic icon.
#[test]
fn a_choice_is_saved_under_the_library_key_and_automatic_removes_it() {
    let _state_dir = TestStateDirGuard::new();
    let mut app = make_app_stub();

    assert!(app.set_library_icon("emby:1234", Some("trophy")));
    assert_eq!(
        saved_icons(),
        BTreeMap::from([("emby:1234".to_string(), "trophy".to_string())]),
        "the chosen icon is saved under the library key"
    );

    assert!(app.set_library_icon("emby:1234", None));
    assert_eq!(
        saved_icons(),
        BTreeMap::new(),
        "the automatic choice removes the library's entry"
    );
}
