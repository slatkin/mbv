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

/// A stub `App` whose aggregate Music destination holds both members' loaded
/// album lists, each keyed by its member library index and library id (the
/// member's implicit group id once it is album-only).
fn app_with_aggregate_albums(
    first: Vec<mbv_emby_model::EmbyItem>,
    second: Vec<mbv_emby_model::EmbyItem>,
) -> App {
    let http = MockHttp::new();
    let app = app_with_aggregate_music(&http);
    crate::gui_core::test_support::stub_gui_state(|state| {
        state
            .music_albums
            .entry(0)
            .or_default()
            .insert(LIB_ID.to_string(), GuiGroupAlbums::Loaded(first));
        state
            .music_albums
            .entry(1)
            .or_default()
            .insert("lib-music-b".to_string(), GuiGroupAlbums::Loaded(second));
    });
    app
}

/// The union's album ids, sorted so the assertion reads the set of albums
/// without depending on artist or release order.
fn union_album_ids(projection: &GuiMusicProjection) -> Vec<String> {
    let mut ids: Vec<String> = projection
        .artists
        .iter()
        .flat_map(|artist| &artist.albums)
        .map(|album| album.album_id.clone())
        .collect();
    ids.sort_unstable();
    ids
}

/// All unions both members' loaded albums into one list (change
/// `aggregate-libraries` "Member libraries are the selector").
#[test]
fn an_aggregate_all_unions_the_members_loaded_albums() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = app_with_aggregate_albums(
        vec![stored_album(
            "alb-ill",
            "Licensed to Ill",
            "Beastie Boys",
            1986,
        )],
        vec![stored_album("alb-b", "Member B Album", "Artist B", 1990)],
    );

    let projection = gui_music_projection(&mut app, 0);

    assert_eq!(
        union_album_ids(&projection),
        ["alb-b", "alb-ill"],
        "All shows the union of both members' albums"
    );
}

/// A checked set narrows the union to the checked member's albums (change
/// `aggregate-libraries` "A checked set narrows the list").
#[test]
fn a_checked_member_narrows_the_union_to_its_albums() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = app_with_aggregate_albums(
        vec![stored_album(
            "alb-ill",
            "Licensed to Ill",
            "Beastie Boys",
            1986,
        )],
        vec![stored_album("alb-b", "Member B Album", "Artist B", 1990)],
    );
    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::CollectionToggle {
            target: GuiCollectionTarget::Music(0),
            key: "lib-music-b".to_string(),
        },
    );

    let projection = gui_music_projection(&mut app, 0);

    assert_eq!(
        union_album_ids(&projection),
        ["alb-b"],
        "the checked member's albums are the whole union"
    );
}

/// Albums of one artist across both members group into one artist row, and the
/// Hero picks the union's first album, as in a single library (change
/// `aggregate-libraries` "The library replaces the group level").
#[test]
fn an_aggregate_union_groups_one_artist_across_members() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = app_with_aggregate_albums(
        vec![stored_album(
            "alb-ill",
            "Licensed to Ill",
            "Beastie Boys",
            1986,
        )],
        vec![stored_album(
            "alb-paul",
            "Paul's Boutique",
            "Beastie Boys",
            1989,
        )],
    );

    let projection = gui_music_projection(&mut app, 0);

    assert_eq!(projection.artists.len(), 1, "one artist row for the union");
    assert_eq!(
        projection.artists[0]
            .albums
            .iter()
            .map(|album| album.album_id.as_str())
            .collect::<Vec<_>>(),
        ["alb-ill", "alb-paul"],
        "the artist row holds both members' albums in release order"
    );
    assert_eq!(
        projection.hero.as_ref().map(|hero| hero.album_count),
        Some(2),
        "the Hero counts the artist's union albums"
    );
}
