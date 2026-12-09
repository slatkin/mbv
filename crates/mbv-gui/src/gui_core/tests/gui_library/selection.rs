//! The Music destination's collection selection and its projected union
//! (add-gui-library-panel design D5, D6; gui-collection-dropdown design D1,
//! D5): one checked group is the whole list, a toggle checks two groups and the
//! projection unions their artists, a stored set the library lost falls back to
//! All, a failed group names itself in the failure line, and All fetches once
//! the client appears.

use super::*;

/// Checking one group and then pressing All fetches the group the checked
/// selection did not hold and unions every group's albums (gui-collection-
/// dropdown "The selection is All or checked collections").
#[test]
fn checking_one_group_then_pressing_all_unions_every_group() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    http.respond(200, ALBUMS);
    let mut app = app_with_music_groups(&http);
    select_group(&mut app, HIPHOP);
    land_one_group(&mut app);

    http.respond(200, SOUL_ALBUMS);
    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::CollectionAll {
            target: GuiCollectionTarget::Music(MusicDestination::emby(0)),
        },
    );
    land_one_group(&mut app);

    assert_eq!(
        app.gui_group_album_ids_for_test(0, SOUL),
        Some(vec!["alb-3ft".to_string()]),
        "All fetched the group the checked selection did not hold"
    );
    assert_eq!(
        app.gui_group_album_ids_for_test(0, HIPHOP),
        Some(vec!["alb-ill".to_string(), "alb-paul".to_string()]),
        "the checked group keeps its albums"
    );
}

/// Every collection paints its own artist list (change
/// `tree-accordion-library-roots` design D6, row 5.3): the projection reads every
/// collection's loaded albums whatever the selection, so one artist both
/// collections hold paints an artist row under each, and each row holds only its
/// own collection's album. The checked set stays the dropdown's and the Hero's
/// pick scope; it no longer narrows the list.
#[test]
fn every_collection_paints_its_own_artist_list() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = app_with_stored_groups(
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

    let rows: Vec<(&str, bool)> = checked_rows(&projection);
    assert_eq!(
        rows,
        [("Hip-Hop", true), ("Soul", false)],
        "the dropdown paints the core's selection"
    );
    let lists: Vec<(&str, Vec<&str>)> = projection
        .collection_artists
        .iter()
        .map(|collection| {
            let artists: Vec<&str> = collection
                .artists
                .iter()
                .map(|artist| artist.name.as_str())
                .collect();
            (collection.name.as_str(), artists)
        })
        .collect();
    assert_eq!(
        lists,
        [
            ("Hip-Hop", vec!["Beastie Boys"]),
            ("Soul", vec!["Beastie Boys"]),
        ],
        "the shared artist paints one row under each collection"
    );
    let albums: Vec<Vec<&str>> = projection
        .collection_artists
        .iter()
        .map(|collection| {
            collection
                .artists
                .iter()
                .flat_map(|artist| &artist.albums)
                .map(|album| album.album_id.as_str())
                .collect()
        })
        .collect();
    assert_eq!(
        albums,
        [vec!["alb-ill"], vec!["alb-paul"]],
        "each artist row holds only its own collection's album"
    );
}

/// The collection toggle checks two groups in turn (gui-collection-dropdown
/// design D5): the Music destination toggles on the effective set and installs
/// each change through its one selection entry, so two presses on two groups
/// check both and the list unions their albums.
#[test]
fn a_collection_toggle_checks_two_groups() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = app_with_stored_groups(
        vec![stored_album(
            "alb-ill",
            "Licensed to Ill",
            "Beastie Boys",
            1986,
        )],
        vec![stored_album(
            "alb-3ft",
            "3 Feet High and Rising",
            "De La Soul",
            1989,
        )],
    );
    crate::gui_core::test_support::stub_gui_state(|state| {
        state.library_groups.remove(&MusicDestination::emby(0));
    });

    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::CollectionToggle {
            target: GuiCollectionTarget::Music(MusicDestination::emby(0)),
            key: HIPHOP.to_string(),
        },
    );
    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::CollectionToggle {
            target: GuiCollectionTarget::Music(MusicDestination::emby(0)),
            key: SOUL.to_string(),
        },
    );

    assert_eq!(
        crate::gui_core::test_support::stub_gui_state(|state| {
            state
                .library_groups
                .get(&MusicDestination::emby(0))
                .map(|stored| stored.set.clone())
        }),
        Some(GuiCollectionSet::Checked(vec![
            HIPHOP.to_string(),
            SOUL.to_string(),
        ])),
        "two presses check two groups"
    );
    let projection = gui_music_projection(&mut app, 0);
    let artists: Vec<&str> = projection
        .collection_artists
        .iter()
        .flat_map(|collection| &collection.artists)
        .map(|artist| artist.name.as_str())
        .collect();
    assert_eq!(
        artists,
        ["Beastie Boys", "De La Soul"],
        "both collections' artists paint, in catalog order"
    );
}

/// A stored set the library emptied falls back to All (gui-collection-dropdown
/// design D1): no group stays checked, so the list is every group's.
#[test]
fn a_stored_group_the_library_lost_falls_back_to_all() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = app_with_stored_groups(Vec::new(), Vec::new());
    crate::gui_core::test_support::stub_gui_state(|state| {
        state.library_groups.insert(
            MusicDestination::emby(0),
            GuiCollectionSelection {
                set: GuiCollectionSet::Checked(vec!["grp-gone".to_string()]),
            },
        );
    });

    let projection = gui_music_projection(&mut app, 0);

    assert_eq!(
        checked_names(&projection),
        Vec::<&str>::new(),
        "the emptied checked set reads as All, which checks no group"
    );
    assert_eq!(
        projection.collections.selected_names(),
        ["All"],
        "All names itself in the frame's collection names"
    );
}

/// With no stored choice, the destination starts on All (gui-collection-dropdown
/// "The selection is All or checked collections"): no group is checked and the
/// union is every group's.
#[test]
fn no_stored_choice_selects_all() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = app_with_stored_groups(
        vec![stored_album(
            "alb-ill",
            "Licensed to Ill",
            "Beastie Boys",
            1986,
        )],
        Vec::new(),
    );
    crate::gui_core::test_support::stub_gui_state(|state| {
        state.library_groups.remove(&MusicDestination::emby(0));
    });

    let projection = gui_music_projection(&mut app, 0);

    assert_eq!(
        checked_names(&projection),
        Vec::<&str>::new(),
        "All is selected, which checks no group"
    );
    assert_eq!(
        projection.collections.selected_names(),
        ["All"],
        "All names itself in the frame's collection names"
    );
}

/// The Music dropdown's rows as `(name, checked)` pairs, in catalog order.
fn checked_rows(projection: &GuiMusicProjection) -> Vec<(&str, bool)> {
    let collections = &projection.collections;
    let entries = collections.entries.iter();
    entries
        .map(|entry| (entry.name.as_str(), entry.checked))
        .collect()
}

/// The names of the Music dropdown's checked groups.
fn checked_names(projection: &GuiMusicProjection) -> Vec<&str> {
    checked_rows(projection)
        .into_iter()
        .filter(|(_, checked)| *checked)
        .map(|(name, _)| name)
        .collect()
}

/// A group that failed to load keeps the other groups' albums and names itself
/// in the projection's failure line (add-gui-library-panel design D5).
#[test]
fn a_failed_selected_group_shows_a_failure_line() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    let mut app = app_with_music_groups(&http);
    crate::gui_core::test_support::stub_gui_state(|state| {
        state.library_groups.insert(
            MusicDestination::emby(0),
            GuiCollectionSelection {
                set: GuiCollectionSet::Checked(vec![SOUL.to_string()]),
            },
        );
        state
            .music_albums
            .entry(MusicDestination::emby(0))
            .or_default()
            .insert(SOUL.to_string(), GuiGroupAlbums::Failed);
    });

    let projection = gui_music_projection(&mut app, 0);

    assert_eq!(
        projection.failure.as_deref(),
        Some("Couldn't load albums: Soul"),
        "the failure line names the group whose album list failed"
    );
    let artists: Vec<&str> = projection
        .collection_artists
        .iter()
        .flat_map(|collection| &collection.artists)
        .map(|artist| artist.name.as_str())
        .collect();
    assert!(artists.is_empty(), "the failed collection holds no albums");
}

/// All with no Emby client at startup fetches once the client connects
/// (gui-collection-dropdown design D5): the no-client condition is not a fetch
/// failure, so the groups stay un-fetched, a later tick's ensure starts their
/// fetches, and the union shows every group's albums.
#[test]
fn all_fetches_once_the_client_appears() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    let mut app = app_with_music_groups(&http);
    let client = app
        .withhold_emby_client_for_test()
        .expect("the stub holds a client");
    crate::gui_core::test_support::stub_gui_state(|state| {
        install_library_collection(
            &mut app,
            state,
            MusicDestination::emby(0),
            GuiCollectionSet::All,
        );
    });

    crate::gui_core::test_support::ensure_gui_destination(
        &mut app,
        GuiDestinationKind::Music {
            dest: MusicDestination::emby(0),
        },
    );
    assert!(
        app.try_recv_lib_event().is_none(),
        "no client starts no fetch"
    );

    http.respond(200, ALBUMS);
    http.respond(200, SOUL_ALBUMS);
    app.restore_emby_client_for_test(client);
    crate::gui_core::test_support::ensure_gui_destination(
        &mut app,
        GuiDestinationKind::Music {
            dest: MusicDestination::emby(0),
        },
    );
    land_one_group(&mut app);
    crate::gui_core::test_support::ensure_gui_destination(
        &mut app,
        GuiDestinationKind::Music {
            dest: MusicDestination::emby(0),
        },
    );
    land_one_group(&mut app);

    let projection = gui_music_projection(&mut app, 0);
    assert_eq!(
        app.gui_group_album_ids_for_test(0, HIPHOP),
        Some(vec!["alb-ill".to_string(), "alb-paul".to_string()]),
        "the client's arrival fetched Hip-Hop's albums"
    );
    assert_eq!(
        app.gui_group_album_ids_for_test(0, SOUL),
        Some(vec!["alb-3ft".to_string()]),
        "the client's arrival fetched Soul's albums"
    );
    assert!(
        projection.failure.is_none(),
        "the no-client condition names no failure"
    );
}
