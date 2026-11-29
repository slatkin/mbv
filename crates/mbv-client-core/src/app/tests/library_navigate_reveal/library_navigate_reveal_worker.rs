use super::*;
use crate::app::state::events::NavigateLanding;

#[test]
fn episode_navigation_emits_the_series_landing_with_one_ancestor_round_trip() {
    // Task 2.2 + D6: the one ancestors fetch resolves the item's own library
    // and is reused by the reveal resolution; an Episode still resolves its
    // owning Series via `series_id`, and the landing carries the full Series
    // reveal item, fetched and type-verified. No chain build, no level fetch.
    let _guard = crate::app::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    let app = app_with_mock_emby(&http);
    // get_ancestors(ep1): nearest→root series, library folder, AggregateFolder.
    http.respond(
        200,
        r#"[{"Id":"ser1","Name":"The Show","Type":"Series"},{"Id":"lib-tv","Name":"TV","Type":"CollectionFolder"},{"Id":"root","Name":"root","Type":"AggregateFolder"}]"#,
    );
    http.respond(
        200,
        r#"{"Items":[{"Id":"ep1","Name":"Pilot","Type":"Episode","SeriesId":"ser1"}]}"#,
    );
    http.respond(
        200,
        r#"{"Items":[{"Id":"ser1","Name":"The Show","Type":"Series"}]}"#,
    );

    app.spawn_navigate_to_item(
        "ep1".into(),
        "Episode".into(),
        vec![(0, "lib-tv".into(), "tvshows".into())],
    );

    let ev = app
        .channels
        .lib_rx
        .recv_timeout(Duration::from_secs(2))
        .expect("navigate event");
    match ev {
        LibEvent::Browse(BrowseEvent::NavigateTo {
            lib_idx,
            landing,
            switch_tab,
        }) => {
            assert_eq!(lib_idx, 0);
            assert!(switch_tab);
            let NavigateLanding::Series { reveal, episode_id } = landing else {
                panic!("expected a Series landing");
            };
            assert_eq!(reveal.id, "ser1");
            assert_eq!(reveal.item_type, "Series");
            // Deep selection (task 6.1, design D6): the Episode reveal rides
            // its own id on the Series landing.
            assert_eq!(episode_id.as_deref(), Some("ep1"));
        }
        _ => panic!("expected NavigateTo"),
    }
    assert_eq!(
        http.request_count(),
        3,
        "ancestors (library resolution) + item fetch + reveal fetch: no level fetch"
    );
}

#[test]
fn track_navigation_emits_the_album_landing_with_its_folder_chain() {
    // Task 2.3: an Audio track resolves its album via `album_id`; the
    // landing carries the full album reveal item plus the root→album folder
    // chain the recursive activation walks (nearest→root ancestors, minus
    // the library folder + AggregateFolder, reversed).
    let _guard = crate::app::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    let app = app_with_mock_emby(&http);
    // get_ancestors(trk1): nearest→root album, library folder, AggregateFolder.
    http.respond(
        200,
        r#"[{"Id":"alb1","Name":"The Album","Type":"MusicAlbum"},{"Id":"lib-music","Name":"Music","Type":"CollectionFolder"},{"Id":"root","Name":"root","Type":"AggregateFolder"}]"#,
    );
    http.respond(
        200,
        r#"{"Items":[{"Id":"trk1","Name":"Song","Type":"Audio","AlbumId":"alb1"}]}"#,
    );
    http.respond(
        200,
        r#"{"Items":[{"Id":"alb1","Name":"The Album","Type":"MusicAlbum"}]}"#,
    );
    // get_ancestors(alb1): nearest→root artist, library folder, AggregateFolder.
    http.respond(
        200,
        r#"[{"Id":"art1","Name":"The Artist","Type":"MusicArtist"},{"Id":"lib-music","Name":"Music","Type":"CollectionFolder"},{"Id":"root","Name":"root","Type":"AggregateFolder"}]"#,
    );

    app.spawn_navigate_to_item(
        "trk1".into(),
        "Audio".into(),
        vec![(0, "lib-music".into(), "music".into())],
    );

    let ev = app
        .channels
        .lib_rx
        .recv_timeout(Duration::from_secs(2))
        .expect("navigate event");
    match ev {
        LibEvent::Browse(BrowseEvent::NavigateTo { landing, .. }) => {
            let NavigateLanding::Album {
                reveal,
                ancestors,
                track_id,
            } = landing
            else {
                panic!("expected an Album landing");
            };
            assert_eq!(reveal.id, "alb1");
            assert_eq!(reveal.item_type, "MusicAlbum");
            // Deep selection (task 6.2, design D6): the Audio-track reveal
            // rides its own id on the Album landing.
            assert_eq!(track_id.as_deref(), Some("trk1"));
            assert_eq!(
                ancestors,
                vec![AlbumPathPart {
                    id: "art1".into(),
                    name: "The Artist".into()
                }],
                "root→album folder chain, library folder stripped"
            );
        }
        _ => panic!("expected NavigateTo"),
    }
}

#[test]
fn resolve_failure_drains_the_error_event_and_flashes_without_a_tab_change() {
    // Task 4.2: a resolve failure (here: the item fetch fails server-side)
    // drains as `LibEvent::Error`, which flashes and leaves the active tab
    // unchanged.
    let _guard = crate::app::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    let mut app = app_with_mock_emby(&http);
    app.tab = TabSelection::Home;
    // The library-resolution ancestors fetch and the item fetch both miss.
    http.respond_repeated(404, "", 2);

    app.spawn_navigate_to_item(
        "gone1".into(),
        "Episode".into(),
        vec![(0, "lib-tv".into(), "tvshows".into())],
    );

    let ev = app
        .channels
        .lib_rx
        .recv_timeout(Duration::from_secs(2))
        .expect("error event");
    assert!(matches!(ev, LibEvent::Error(_)), "expected LibEvent::Error");
    // The drain feeds every lib event through `handle_lib_event`; the error
    // arm flashes without touching the tab.
    app.handle_lib_event(ev, None);
    assert_eq!(app.tab, TabSelection::Home, "active tab unchanged");
    assert!(
        app.newest_toast_text().contains("Library error"),
        "flash: {}",
        app.newest_toast_text()
    );
    assert_eq!(app.newest_toast_severity(), ToastSeverity::Error);
}

#[test]
fn track_from_the_second_music_library_navigates_to_that_library() {
    // Issue #1076 / task 4.1: the target tab is the item's own library, not
    // the first library of its collection type.
    let _guard = crate::app::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    let app = app_with_mock_emby(&http);
    // get_ancestors(trk1): nearest→root album, the SECOND music library, root.
    http.respond(
        200,
        r#"[{"Id":"alb1","Name":"The Album","Type":"MusicAlbum"},{"Id":"lib-b","Name":"Music B","Type":"CollectionFolder"},{"Id":"root","Name":"root","Type":"AggregateFolder"}]"#,
    );
    http.respond(
        200,
        r#"{"Items":[{"Id":"trk1","Name":"Song","Type":"Audio","AlbumId":"alb1"}]}"#,
    );
    http.respond(
        200,
        r#"{"Items":[{"Id":"alb1","Name":"The Album","Type":"MusicAlbum"}]}"#,
    );
    http.respond(
        200,
        r#"[{"Id":"art1","Name":"The Artist","Type":"MusicArtist"},{"Id":"lib-b","Name":"Music B","Type":"CollectionFolder"},{"Id":"root","Name":"root","Type":"AggregateFolder"}]"#,
    );

    app.spawn_navigate_to_item(
        "trk1".into(),
        "Audio".into(),
        vec![
            (0, "lib-a".into(), "music".into()),
            (1, "lib-b".into(), "music".into()),
        ],
    );

    let ev = app
        .channels
        .lib_rx
        .recv_timeout(Duration::from_secs(2))
        .expect("navigate event");
    match ev {
        LibEvent::Browse(BrowseEvent::NavigateTo {
            lib_idx,
            landing,
            switch_tab,
        }) => {
            assert_eq!(
                lib_idx, 1,
                "the item's own library, not the first music library"
            );
            assert!(switch_tab);
            assert!(matches!(landing, NavigateLanding::Album { .. }));
        }
        _ => panic!("expected NavigateTo"),
    }
}

#[test]
fn unmatched_ancestor_folder_falls_back_to_the_first_library_of_the_type() {
    // D6 fallback: when no CollectionFolder ancestor ID names a tab, the
    // collection-type lookup still resolves the target.
    let _guard = crate::app::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    let app = app_with_mock_emby(&http);
    http.respond(
        200,
        r#"[{"Id":"alb1","Name":"The Album","Type":"MusicAlbum"},{"Id":"lib-elsewhere","Name":"Elsewhere","Type":"CollectionFolder"},{"Id":"root","Name":"root","Type":"AggregateFolder"}]"#,
    );
    http.respond(
        200,
        r#"{"Items":[{"Id":"trk1","Name":"Song","Type":"Audio","AlbumId":"alb1"}]}"#,
    );
    http.respond(
        200,
        r#"{"Items":[{"Id":"alb1","Name":"The Album","Type":"MusicAlbum"}]}"#,
    );
    http.respond(
        200,
        r#"[{"Id":"art1","Name":"The Artist","Type":"MusicArtist"},{"Id":"lib-a","Name":"Music A","Type":"CollectionFolder"},{"Id":"root","Name":"root","Type":"AggregateFolder"}]"#,
    );

    app.spawn_navigate_to_item(
        "trk1".into(),
        "Audio".into(),
        vec![
            (0, "lib-a".into(), "music".into()),
            (1, "lib-b".into(), "music".into()),
        ],
    );

    let ev = app
        .channels
        .lib_rx
        .recv_timeout(Duration::from_secs(2))
        .expect("navigate event");
    match ev {
        LibEvent::Browse(BrowseEvent::NavigateTo { lib_idx, .. }) => {
            assert_eq!(lib_idx, 0, "collection-type fallback");
        }
        _ => panic!("expected NavigateTo"),
    }
}
