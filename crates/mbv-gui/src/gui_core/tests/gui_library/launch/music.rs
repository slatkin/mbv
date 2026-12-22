//! The Music launch entry's tests (change `tree-accordion-library-roots` design
//! D9, D10): the entry's one key is the open collection and its one pick is the
//! album the Hero keeps, an older entry's several keys open nothing, a key the
//! destination dropped opens nothing, and the Hero takes the first saved album a
//! collection still lists. The entry's shape does not change, so the tests read
//! it as an older file would.

use super::*;

/// The Hip-Hop and Soul album lists the tests land in the store, so the Hero
/// resolves the entry's picks against its collections.
fn seed_music_albums() {
    crate::gui_core::test_support::stub_gui_state(|state| {
        let groups = state
            .music_albums
            .entry(MusicDestination::emby(0))
            .or_default();
        groups.insert(
            HIPHOP.to_string(),
            GuiGroupAlbums::Loaded(vec![
                stored_album("alb-ill", "Licensed to Ill", "Beastie Boys", 1986),
                stored_album("alb-paul", "Paul's Boutique", "Beastie Boys", 1989),
            ]),
        );
        groups.insert(
            SOUL.to_string(),
            GuiGroupAlbums::Loaded(vec![stored_album(
                "alb-3ft",
                "3 Feet High and Rising",
                "De La Soul",
                1989,
            )]),
        );
    });
}

/// A saved location naming the Music destination, with one entry holding `keys`
/// and `picks` — the shape every version of the file writes.
fn music_location(keys: &[&str], picks: &[(&str, &str)]) -> mbv_config::GuiLaunchState {
    mbv_config::GuiLaunchState {
        version: mbv_config::GUI_LAUNCH_STATE_VERSION,
        destination: saved_music_identity(),
        collections: vec![mbv_config::GuiDestinationCollections {
            destination: saved_music_identity(),
            target: mbv_config::GuiLaunchCollectionTarget::Music,
            group_ids: keys.iter().map(ToString::to_string).collect(),
            order: None,
            picks: picks
                .iter()
                .map(|(group_id, album_id)| mbv_config::GuiGroupPick {
                    group_id: (*group_id).to_string(),
                    album_id: (*album_id).to_string(),
                })
                .collect(),
        }],
        sorts: Vec::new(),
        layouts: Vec::new(),
        pinned: false,
        picks: Vec::new(),
        playlists_pick: None,
        incoming_windows: Vec::new(),
        summary_prefs: Vec::new(),
        view_modes: Vec::new(),
        rail_pins: Vec::new(),
    }
}

/// A stub `App` a restore runs over: the grouped Music library active with its
/// group level landed and every collection's albums stored.
fn restore_app(http: &MockHttp) -> App {
    let mut app = app_with_music_groups(http);
    app.disconnect_emby_client_for_test();
    seed_music_albums();
    app
}

/// The album the destination's Hero shows.
fn hero_album(app: &mut App) -> Option<String> {
    let projection = gui_music_projection(app, 0);
    match &projection.hero?.subject {
        GuiMusicHeroSubject::Album(album) => Some(album.album_id.clone()),
        GuiMusicHeroSubject::Artist(_) => None,
    }
}

/// The collection the core keeps open for the destination.
fn open_collection() -> Option<String> {
    crate::gui_core::test_support::stub_gui_state(|state| {
        state
            .music_open_collections
            .get(&MusicDestination::emby(0))
            .cloned()
    })
}

/// Contract (change `tree-accordion-library-roots` design D9, spec "The GUI
/// Client SHALL save the open collection of each Music destination at orderly
/// exit and restore it at start"): the entry's one key is the collection the
/// tree left open and its one pick is the album the Hero keeps, and a restart
/// opens that collection with that album.
#[test]
fn a_music_entry_round_trips_the_open_collection_and_the_kept_album() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    let mut source = app_with_music_groups(&http);
    source.disconnect_emby_client_for_test();
    seed_music_albums();
    crate::gui_core::test_support::stub_gui_state(|state| {
        state
            .music_kept_albums
            .entry(MusicDestination::emby(0))
            .or_default()
            .set("alb-paul".to_string());
        state
            .music_open_collections
            .insert(MusicDestination::emby(0), HIPHOP.to_string());
    });
    let saved =
        crate::gui_core::test_support::core_holding_stub_gui(&mut source).gui_launch_state();
    let entry = saved.collections.first().expect("the Music entry saves");
    assert_eq!(entry.target, mbv_config::GuiLaunchCollectionTarget::Music);
    assert_eq!(
        entry.group_ids,
        [HIPHOP.to_string()],
        "the open collection saves as the entry's one key"
    );
    assert_eq!(
        entry.picks,
        [mbv_config::GuiGroupPick {
            group_id: HIPHOP.to_string(),
            album_id: "alb-paul".to_string(),
        }],
        "the entry saves one pick, under the collection that holds the album"
    );

    let mut restored = restore_app(&http);
    assert!(crate::gui_core::test_support::restore_launch_collections(
        &mut restored,
        &saved,
        &saved.destination
    ));
    assert_eq!(
        open_collection(),
        Some(HIPHOP.to_string()),
        "the saved key is the destination's open collection"
    );
    assert_eq!(
        hero_album(&mut restored),
        Some("alb-paul".to_string()),
        "the saved pick is the Hero's album"
    );
    assert_eq!(
        gui_music_projection(&mut restored, 0).open_collection,
        Some(HIPHOP.to_string()),
        "the projection carries the open collection as the frame's seed"
    );
}

/// Contract (change `tree-accordion-library-roots` design D9, spec "A Music
/// destination with no saved open collection SHALL open with every collection
/// row closed"): an older entry's checked set holds several ids, so it opens no
/// collection — and the pick it carries is still the Hero's album, because the
/// entry names the album and not its collection.
#[test]
fn an_old_two_key_entry_opens_no_collection() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    let state = music_location(&[HIPHOP, SOUL], &[(SOUL, "alb-3ft")]);
    let mut app = restore_app(&http);

    assert!(crate::gui_core::test_support::restore_launch_collections(
        &mut app,
        &state,
        &state.destination
    ));

    assert_eq!(open_collection(), None, "several saved keys open nothing");
    assert_eq!(
        hero_album(&mut app),
        Some("alb-3ft".to_string()),
        "the entry's pick is the Hero's album whatever its keys say"
    );
}

/// Contract (change `tree-accordion-library-roots` design D9, spec "A saved
/// collection that the destination no longer holds SHALL restore none"): a key
/// no collection of the destination names opens nothing, so no album holds the
/// Hero and none paints.
#[test]
fn a_saved_collection_the_destination_dropped_opens_nothing() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    let state = music_location(&["grp-gone"], &[("grp-gone", "alb-gone")]);
    let mut app = restore_app(&http);

    assert!(crate::gui_core::test_support::restore_launch_collections(
        &mut app,
        &state,
        &state.destination
    ));

    assert_eq!(
        open_collection(),
        None,
        "a dropped collection opens nothing"
    );
    assert_eq!(
        gui_music_projection(&mut app, 0).open_collection,
        None,
        "no collection opens when the saved one is gone"
    );
    assert_eq!(
        hero_album(&mut app),
        None,
        "a saved album no collection holds shows no Hero"
    );
}

/// Contract (change `tree-accordion-library-roots` design D9): the Hero's album
/// is the first saved pick whose album the destination holds, so an older entry
/// whose first album is gone shows the album it named next — the entry's
/// collections gate nothing, because no album list has landed at restore time.
#[test]
fn a_saved_second_pick_holds_the_hero_when_the_first_album_is_gone() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    let state = music_location(&[HIPHOP], &[(HIPHOP, "alb-gone"), (SOUL, "alb-3ft")]);
    let mut app = restore_app(&http);

    assert!(crate::gui_core::test_support::restore_launch_collections(
        &mut app,
        &state,
        &state.destination
    ));

    assert_eq!(
        hero_album(&mut app),
        Some("alb-3ft".to_string()),
        "the first saved album a collection holds is the Hero's"
    );
}

/// Contract (change `tree-accordion-library-roots` design D9): a session that
/// never opens Music erases neither the entry's open collection nor its album,
/// because the restore's own values are what the exit save writes back.
#[test]
fn a_session_that_never_opens_music_saves_its_entry_back() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    let state = music_location(&[SOUL], &[(SOUL, "alb-3ft")]);
    let mut app = restore_app(&http);
    assert!(crate::gui_core::test_support::restore_launch_collections(
        &mut app,
        &state,
        &state.destination
    ));

    let saved = crate::gui_core::test_support::core_holding_stub_gui(&mut app).gui_launch_state();
    let entry = saved.collections.first().expect("the Music entry saves");

    assert_eq!(
        entry.group_ids,
        [SOUL.to_string()],
        "the restored open collection saves back"
    );
    assert_eq!(
        entry.picks,
        [mbv_config::GuiGroupPick {
            group_id: SOUL.to_string(),
            album_id: "alb-3ft".to_string(),
        }],
        "the restored album saves back"
    );
}
