//! Tests of an aggregate Music destination's collection selector (change
//! `aggregate-libraries` design D3): the member libraries replace the single
//! library's groups, and a checked member narrows the effective set.

use super::*;

/// A stub `App` whose two Grouped Music libraries aggregate at index 0, with
/// distinct library ids so the member catalog is readable.
fn app_with_aggregate_music(http: &MockHttp) -> App {
    let mut app = app_with_music_groups(http);
    let mut library = make_item("Music B", "CollectionFolder");
    library.id = "lib-music-b".into();
    library.collection_type = "music".into();
    let mut tab = LibraryTab::new(library);
    tab.nav_stack.push(level(
        "lib-music-b",
        "Music B",
        vec![group_item("grp-b", "Group B")],
    ));
    app.push_library_for_test(tab);
    app
}

/// An aggregate Music destination's dropdown lists its member libraries where
/// a single library lists groups, and starts on All (change
/// `aggregate-libraries` "Member libraries are the selector").
#[test]
fn an_aggregate_music_dropdown_lists_its_member_libraries() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    let mut app = app_with_aggregate_music(&http);

    let projection = gui_music_projection(&mut app, 0);

    let entries: Vec<(&str, &str)> = projection
        .collections
        .entries
        .iter()
        .map(|entry| (entry.key.as_str(), entry.name.as_str()))
        .collect();
    assert_eq!(
        entries,
        [(LIB_ID, "Music"), ("lib-music-b", "Music B")],
        "the members replace the groups as the dropdown's entries"
    );
    assert!(projection.collections.all, "the aggregate starts on All");
}

/// Checking one aggregate member stores that library and narrows the effective
/// checked set to it (change `aggregate-libraries` "A checked set narrows the
/// list").
#[test]
fn checking_an_aggregate_member_stores_the_member_library() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    let mut app = app_with_aggregate_music(&http);

    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::CollectionToggle {
            target: GuiCollectionTarget::Music(0),
            key: "lib-music-b".to_string(),
        },
    );

    assert_eq!(
        crate::gui_core::test_support::stub_gui_state(|state| {
            state
                .library_groups
                .get(&0)
                .map(|stored| stored.set.clone())
        }),
        Some(GuiCollectionSet::Checked(vec!["lib-music-b".to_string()])),
        "the checked member library is the stored selection"
    );
    let projection = gui_music_projection(&mut app, 0);
    let checked: Vec<&str> = projection
        .collections
        .entries
        .iter()
        .filter(|entry| entry.checked)
        .map(|entry| entry.key.as_str())
        .collect();
    assert_eq!(
        checked,
        ["lib-music-b"],
        "the effective set checks only the member the user chose"
    );
}

/// A single Music library keeps its group catalog (change
/// `aggregate-libraries` "Group level kept when aggregation is off").
#[test]
fn a_single_music_library_still_lists_its_groups() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    let mut app = app_with_music_groups(&http);

    let projection = gui_music_projection(&mut app, 0);

    let keys: Vec<&str> = projection
        .collections
        .entries
        .iter()
        .map(|entry| entry.key.as_str())
        .collect();
    assert_eq!(
        keys,
        [HIPHOP, SOUL],
        "a single library still lists its groups"
    );
}
