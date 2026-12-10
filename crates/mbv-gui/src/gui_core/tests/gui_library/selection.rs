//! The Music destination's per-collection artist lists and its failure and load
//! lines (add-gui-library-panel design D5, D6; change
//! `tree-accordion-library-roots` design D6, D8): every collection paints its own
//! list, a failed collection names itself in the failure line, and a destination
//! with no client at startup fetches once the client appears. Music carries no
//! collection dropdown, so no test presses one.

use super::*;

/// Every collection paints its own artist list (change
/// `tree-accordion-library-roots` design D6, row 5.3): the projection reads every
/// collection's loaded albums whatever the selection, so one artist both
/// collections hold paints an artist row under each, and each row holds only its
/// own collection's album. Music paints no collection dropdown (change
/// `tree-accordion-library-roots` design D8), so the lists are all the frame
/// carries.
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

/// A collection that failed to load keeps the others' albums and names itself
/// in the projection's failure line (add-gui-library-panel design D5).
#[test]
fn a_failed_collection_shows_a_failure_line() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    let mut app = app_with_music_groups(&http);
    crate::gui_core::test_support::stub_gui_state(|state| {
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

/// A destination with no Emby client at startup fetches once the client
/// connects (gui-collection-dropdown design D5): the no-client condition is not a
/// fetch failure, so the collections stay un-fetched, a later tick's ensure
/// starts their fetches, and the list paints every collection's albums.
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
