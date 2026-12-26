//! Tests of the Subsonic Music destination (change `add-subsonic-service`,
//! design D13, row 9.6): one folder presents one Music destination after the
//! Audiobookshelf libraries and before Feeds, two folders aggregate into one
//! destination that never mixes Services, aggregation off keeps one
//! destination per folder, a membership change clears only its own Service's
//! destination, and a refresh keeps the albums the destination holds until the
//! reloaded list lands. The Service boundary is the in-memory mock transport,
//! so no request leaves the process.

use super::*;
use crate::gui_core::gui_library::store::refetch_group_albums;
use crate::gui_core::gui_library::{
    music_destination_of, music_members, presented_destinations, subsonic_destinations,
    sync_destination_members,
};
use mbv_config::TabIdentity;
use mbv_subsonic::{MusicFolder, SubsonicAuth, SubsonicClient};

const FOLDER_A: &str = "folder-a";
const FOLDER_B: &str = "folder-b";

/// A `getIndexes` answer with two album folders and a folder of loose tracks,
/// which the album-only shape lists as an album folder all the same.
const INDEXES: &str = r#"{
    "subsonic-response": {
        "status": "ok",
        "version": "1.16.1",
        "indexes": {
            "index": [
                {
                    "name": "A",
                    "artist": [
                        {"id": "al-1", "name": "First Album", "coverArt": "cov-1", "albumCount": 2},
                        {"id": "al-2", "name": "Second Album"}
                    ]
                }
            ]
        }
    }
}"#;

/// A client over `http`, as the committed setup carries one.
fn subsonic_client(http: &MockHttp) -> SubsonicClient {
    SubsonicClient::new(
        "http://127.0.0.1:1",
        "reader",
        &SubsonicAuth::Password("secret".into()),
    )
    .expect("the client builds")
    .with_test_agent(http.agent())
}

/// A stub `App` whose Subsonic Service is Ready, lists `folders`, and has the
/// album-only layout.
fn app_with_subsonic_folders(http: &MockHttp, folders: &[&str]) -> App {
    let mut app = make_app_stub();
    app.config_for_test(|config| {
        config.subsonic_music.levels = vec!["album".to_owned()];
    });
    let folders = folders
        .iter()
        .map(|id| MusicFolder {
            id: (*id).to_string(),
            name: Some(format!("Music {id}")),
        })
        .collect();
    app.install_subsonic_music_for_test(folders, subsonic_client(http));
    app
}

/// One album as a member's listing lands it.
fn album(id: &str, name: &str) -> MusicAlbum {
    MusicAlbum {
        id: id.to_string(),
        name: name.to_string(),
        artist: String::new(),
        artist_refs: Vec::new(),
        year: 0,
        child_count: None,
        cover_id: None,
    }
}

/// Seed `dest`'s `group_id` list as a landed fetch leaves it.
fn seed_group_albums(
    gui: &mut GuiClientState,
    dest: MusicDestination,
    group_id: &str,
    albums: Vec<MusicAlbum>,
) {
    gui.music_albums
        .entry(dest)
        .or_default()
        .insert(group_id.to_string(), GuiGroupAlbums::Loaded(albums));
}

/// The album ids of the projection's artists, in tree order: the albums the
/// destination paints, whatever Service's lists they came from.
fn projected_album_ids(projection: &crate::gui_core::GuiMusicProjection) -> Vec<String> {
    projection
        .collection_artists
        .iter()
        .flat_map(|collection| collection.artists.iter())
        .flat_map(|artist| artist.albums.iter())
        .map(|album| album.album_id.clone())
        .collect()
}

/// Contract (spec `subsonic-music-library`, *Each Subsonic music folder is a
/// Music destination*): one listed folder is one Music destination, after
/// every Service library the strip paints and before Feeds, labelled with the
/// folder's name.
#[test]
fn one_subsonic_folder_presents_one_music_destination() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    let app = app_with_subsonic_folders(&http, &[FOLDER_A]);

    assert_eq!(
        presented_destinations(&app),
        vec![GuiDestinationKind::Music {
            dest: MusicDestination::subsonic(0),
        }],
        "one listed folder is one Music destination"
    );
    assert_eq!(
        gui_library_tabs(&app),
        GuiLibraryTabs {
            tabs: vec![GuiLibraryTab {
                position: 1,
                label: format!("Music {FOLDER_A}"),
                service: "Subsonic".to_string(),
                icon: GuiLibraryIcon::Music,
                identity: TabIdentity::ServiceLibrary {
                    kind: ServiceKind::Subsonic,
                    library_id: FOLDER_A.to_string(),
                },
            }],
            current: None,
        },
        "the tab sits at the first position after Home and carries the folder's name"
    );
}

/// Contract (spec `subsonic-music-library`, *Subsonic music folders aggregate
/// on their own*, scenario *Two Subsonic folders aggregate*): two listed
/// folders with aggregation on form one destination whose members are the
/// folders, and each member's album list lands in the destination's own store.
#[test]
fn two_subsonic_folders_aggregate_into_one_destination() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    let mut app = app_with_subsonic_folders(&http, &[FOLDER_A, FOLDER_B]);

    assert_eq!(
        subsonic_destinations(&app)
            .into_iter()
            .map(|destination| (destination.lead, destination.label, destination.members))
            .collect::<Vec<_>>(),
        vec![(0, "Subsonic".to_string(), vec![0, 1])],
        "the two folders form one destination under the configured name"
    );
    let dest = MusicDestination::subsonic(0);
    crate::gui_core::test_support::stub_gui_state(|gui| {
        seed_group_albums(gui, dest, FOLDER_A, vec![album("al-a", "A")]);
        seed_group_albums(
            gui,
            dest.with_library_index(1),
            FOLDER_B,
            vec![album("al-b", "B")],
        );
    });

    let projection = gui_music_projection_at(&mut app, dest);

    assert_eq!(
        projected_album_ids(&projection),
        vec!["al-a".to_string(), "al-b".to_string()],
        "both members' albums paint in the one destination"
    );
}

/// Contract (spec `subsonic-music-library`, *Subsonic music folders aggregate
/// on their own*, scenario *Aggregation is off*): with `aggregate_libraries`
/// off every folder keeps its own destination under its own name.
#[test]
fn aggregation_off_keeps_one_destination_per_folder() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    let mut app = app_with_subsonic_folders(&http, &[FOLDER_A, FOLDER_B]);
    app.config_for_test(|config| config.subsonic_music.aggregate_libraries = false);

    assert_eq!(
        subsonic_destinations(&app)
            .into_iter()
            .map(|destination| (destination.lead, destination.label))
            .collect::<Vec<_>>(),
        vec![
            (0, format!("Music {FOLDER_A}")),
            (1, format!("Music {FOLDER_B}")),
        ],
        "each folder keeps its own destination under its own name"
    );
    assert_eq!(
        presented_destinations(&app),
        vec![
            GuiDestinationKind::Music {
                dest: MusicDestination::subsonic(0),
            },
            GuiDestinationKind::Music {
                dest: MusicDestination::subsonic(1),
            },
        ],
        "both folders present a tab"
    );
}

/// Contract (spec `subsonic-music-library`, *Subsonic music folders aggregate
/// on their own*, scenario *An Emby and a Subsonic Music library*): a Service's
/// mapping never holds the other Service's library, so one Emby Music library
/// and one Subsonic folder stay two destinations.
#[test]
fn an_emby_and_a_subsonic_library_stay_separate() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    let mut app = app_with_music_groups(&http);
    app.install_subsonic_music_for_test(
        vec![MusicFolder {
            id: FOLDER_A.to_string(),
            name: Some("Subsonic".to_string()),
        }],
        subsonic_client(&http),
    );

    let music: Vec<MusicDestination> = presented_destinations(&app)
        .into_iter()
        .filter_map(|kind| match kind {
            GuiDestinationKind::Music { dest } => Some(dest),
            _ => None,
        })
        .collect();

    assert_eq!(
        music,
        vec![MusicDestination::emby(0), MusicDestination::subsonic(0)],
        "the Emby library and the Subsonic folder are two destinations"
    );
    assert_eq!(
        music_members(&app, MusicDestination::subsonic(0)),
        vec![MusicDestination::subsonic(0)],
        "the Subsonic destination holds no Emby library"
    );
    assert_eq!(
        music_members(&app, MusicDestination::emby(0)),
        vec![MusicDestination::emby(0)],
        "the Emby destination holds no Subsonic folder"
    );
    assert_eq!(
        music_destination_of(&app, MusicDestination::subsonic(0)),
        MusicDestination::subsonic(0)
    );
}

/// Contract (spec `subsonic-music-library`, *Albums, groups, and tracks come
/// from folders*): a folder's album list loads through the Service's own
/// listing and lands in the destination's store under the folder's own key, so
/// the projection paints the albums the server listed.
#[test]
fn a_folder_album_load_lands_in_the_subsonic_store() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    http.respond(200, INDEXES);
    let mut app = app_with_subsonic_folders(&http, &[FOLDER_A]);
    let dest = MusicDestination::subsonic(0);

    crate::gui_core::test_support::stub_gui_state(|gui| {
        crate::gui_core::gui_library::store::fetch_group_albums(&mut app, gui, dest, FOLDER_A);
    });
    crate::gui_core::test_support::wait_for_client_event(&mut app);

    assert_eq!(
        crate::gui_core::test_support::stub_gui_state(|gui| gui
            .music_albums
            .get(&dest)
            .and_then(|groups| groups.get(FOLDER_A).cloned())),
        Some(GuiGroupAlbums::Loaded(vec![
            mbv_music_model::MusicAlbum {
                id: "al-1".into(),
                name: "First Album".into(),
                artist: String::new(),
                artist_refs: Vec::new(),
                year: 0,
                child_count: None,
                cover_id: Some("cov-1".into()),
            },
            album("al-2", "Second Album"),
        ])),
        "the folder's albums land under the Subsonic destination's own key"
    );
}

/// Contract (spec `subsonic-music-library`, *Refresh reloads the shown
/// content*): a refresh keeps the albums the destination holds until the
/// reloaded list lands, and a failed reload keeps them with the failure
/// reported.
#[test]
fn a_failed_reload_keeps_the_held_albums() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    // The refresh's worker reads the folder's listing and the mock answers
    // `500`, so the reload fails.
    http.respond(500, "{\"subsonic-response\":{\"status\":\"failed\"}}");
    let mut app = app_with_subsonic_folders(&http, &[FOLDER_A]);
    let dest = MusicDestination::subsonic(0);
    crate::gui_core::test_support::stub_gui_state(|gui| {
        seed_group_albums(
            gui,
            dest,
            FOLDER_A,
            vec![album("al-a", "A"), album("al-b", "B")],
        );
    });

    crate::gui_core::test_support::stub_gui_state(|gui| {
        refetch_group_albums(&mut app, gui, dest, FOLDER_A);
    });
    assert!(
        crate::gui_core::test_support::stub_gui_state(|gui| gui
            .music_albums_refreshing
            .contains(&(dest, FOLDER_A.to_string()))),
        "the reload of a held list is in flight"
    );

    let landing = crate::gui_core::test_support::stub_gui_state(|gui| {
        install_client_event(
            gui,
            mbv_client_core::state::library_fetch_events::LibraryFetchEvent::GroupAlbums {
                lib_idx: 0,
                library: mbv_music_model::MusicLibraryRef {
                    service: mbv_queue::ServiceKind::Subsonic,
                    library_id: FOLDER_A.to_string(),
                },
                group_id: FOLDER_A.to_string(),
                result: Err(mbv_client_core::MusicFetchError::Subsonic(
                    mbv_subsonic::SubsonicError::Unreachable,
                )),
            },
        )
    });

    assert_eq!(
        landing,
        ClientEventLanding::RefreshFailed,
        "a failed reload reports the failure"
    );
    assert_eq!(
        crate::gui_core::test_support::stub_gui_state(|gui| gui
            .music_albums
            .get(&dest)
            .and_then(|groups| groups.get(FOLDER_A).cloned())),
        Some(GuiGroupAlbums::Loaded(vec![
            album("al-a", "A"),
            album("al-b", "B"),
        ])),
        "the held albums stay painted"
    );
}

/// Contract (spec `subsonic-music-library`, *Albums, groups, and tracks come
/// from folders*; regression 2026-12-07): pressing a Subsonic album row ends
/// the artist page and shows that album in the Hero. `ShowDetail` named no
/// destination and searched only the Emby libraries, so the Hero stayed on the
/// artist page for every Subsonic album.
#[test]
fn a_subsonic_album_pick_replaces_the_artist_page() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    let mut app = app_with_subsonic_folders(&http, &[FOLDER_A]);
    let dest = MusicDestination::subsonic(0);
    crate::gui_core::test_support::stub_gui_state(|gui| {
        seed_group_albums(
            gui,
            dest,
            FOLDER_A,
            vec![album("al-a", "A"), album("al-b", "B")],
        );
    });
    let pick = first_artist_pick(&gui_music_projection_at(&mut app, dest));
    apply_gui_library_command(&mut app, GuiLibraryCommand::ShowArtist { dest, pick });

    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::ShowAlbum {
            dest,
            album_id: "al-b".to_string(),
        },
    );

    let hero = gui_music_projection_at(&mut app, dest)
        .hero
        .expect("the destination has a Hero");
    assert!(
        matches!(&hero.subject, GuiMusicHeroSubject::Album(album) if album.album_id == "al-b"),
        "the Hero shows the picked album and not the artist page: {:?}",
        hero.subject
    );
}

/// Contract (change `tree-accordion-library-roots` design D5): the album-only
/// shape's one group is the folder itself, so the folder's destination names no
/// collection — its artist tree paints at the list's top level, with no
/// collection row and no key prefix.
#[test]
fn an_album_only_folder_names_no_collection() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    let mut app = app_with_subsonic_folders(&http, &[FOLDER_A]);
    let dest = MusicDestination::subsonic(0);
    crate::gui_core::test_support::stub_gui_state(|gui| {
        seed_group_albums(gui, dest, FOLDER_A, vec![album("al-a", "A")]);
    });

    let projection = gui_music_projection_at(&mut app, dest);

    let collections: Vec<(&str, &str)> = projection
        .collection_artists
        .iter()
        .map(|collection| (collection.key.as_str(), collection.name.as_str()))
        .collect();
    assert_eq!(
        collections,
        [("", "")],
        "the album-only shape carries one unnamed artist list"
    );
}

/// The group ids a folder's own destination resolves its shape to: the folder
/// itself in the album-only shape, its `getIndexes` groups in the group shape.
fn shape_group_ids(app: &App, folder_id: &str) -> Vec<String> {
    app.music_groups(&mbv_music_model::MusicLibraryRef {
        service: mbv_queue::ServiceKind::Subsonic,
        library_id: folder_id.to_string(),
    })
    .into_iter()
    .map(|group| group.id)
    .collect()
}

/// Contract (spec `subsonic-music-library`, *Subsonic music folders aggregate
/// on their own*, scenario *Aggregation is off*: a folder that is not an
/// aggregate's member keeps its configured shape).
///
/// Regression guard for the PR 1100 review finding of 2026-12-07: the
/// album-only shape an aggregate puts on its member folders is a Service-blind
/// set of library ids, and only the Emby half was ever cleared. A folder the
/// server stopped aggregating went on painting the album-only shape until mbv
/// restarted, so its destination showed no group selector.
#[test]
fn a_folder_that_leaves_an_aggregate_keeps_the_configured_shape() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    http.respond(200, INDEXES);
    let mut app = app_with_subsonic_folders(&http, &[FOLDER_A, FOLDER_B]);
    app.config_for_test(|config| {
        config.subsonic_music.levels = vec!["group".to_string(), "album".to_string()];
    });
    // Both members' album lists rest landed, so the aggregate's open fans no
    // fetch out and the folder list is the only thing this test changes.
    crate::gui_core::test_support::stub_gui_state(|gui| {
        seed_group_albums(
            gui,
            MusicDestination::subsonic(0),
            FOLDER_A,
            vec![album("al-a", "A")],
        );
        seed_group_albums(
            gui,
            MusicDestination::subsonic(1),
            FOLDER_B,
            vec![album("al-b", "B")],
        );
    });
    let position = gui_library_tabs(&app).tabs[0].position;

    apply_gui_library_command(&mut app, GuiLibraryCommand::OpenDestination { position });

    assert_eq!(
        shape_group_ids(&app, FOLDER_A),
        vec![FOLDER_A.to_string()],
        "the aggregate's member folder takes the album-only shape"
    );

    // The server lists one folder now, as removing a folder in gonic and
    // re-enabling Subsonic leaves it: the survivor is no aggregate's member.
    app.install_subsonic_music_for_test(
        vec![MusicFolder {
            id: FOLDER_A.to_string(),
            name: Some(format!("Music {FOLDER_A}")),
        }],
        subsonic_client(&http),
    );

    apply_gui_library_command(&mut app, GuiLibraryCommand::OpenDestination { position });

    assert_ne!(
        shape_group_ids(&app, FOLDER_A),
        vec![FOLDER_A.to_string()],
        "the surviving folder's own destination left the album-only shape"
    );
    let landing = app
        .take_lib_event_for_test(std::time::Duration::from_secs(2))
        .expect("the surviving folder's own group listing started");
    app.apply_lib_event_for_test(landing);

    assert_eq!(
        shape_group_ids(&app, FOLDER_A),
        vec!["al-1".to_string(), "al-2".to_string()],
        "the surviving folder resolves its configured group shape again"
    );
}

/// Run the frame path's one destination reconcile over the stub `App` and the
/// state a test seeded beside it.
fn reconcile_destinations(app: &mut App) {
    crate::gui_core::test_support::stub_gui_state(|gui| {
        sync_destination_members(app, gui);
    });
}

/// Contract (spec `subsonic-music-library`, *Subsonic music folders aggregate
/// on their own*; change `add-subsonic-service` design D13): the reconcile
/// clears only the Service whose mapping changed, so an Emby Music destination
/// and a Subsonic folder at equal indexes keep their own kept album.
///
/// Regression guard for the PR 1100 review finding of 2026-12-07: the clear
/// took a bare library index across both Services, so a Subsonic membership
/// change reset the Emby destination at the same index — index 0 in nearly
/// every install.
#[test]
fn a_subsonic_membership_change_keeps_an_emby_kept_album() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    let mut app = app_with_music_groups(&http);
    app.install_subsonic_music_for_test(
        vec![
            MusicFolder {
                id: FOLDER_A.to_string(),
                name: Some(format!("Music {FOLDER_A}")),
            },
            MusicFolder {
                id: FOLDER_B.to_string(),
                name: Some(format!("Music {FOLDER_B}")),
            },
        ],
        subsonic_client(&http),
    );
    let emby = MusicDestination::emby(0);
    let subsonic = MusicDestination::subsonic(0);
    crate::gui_core::test_support::stub_gui_state(|gui| {
        gui.music_kept_albums
            .entry(emby)
            .or_default()
            .set("alb-ill".to_string());
        gui.music_kept_albums
            .entry(subsonic)
            .or_default()
            .set("alb-folder-a".to_string());
    });
    // The first pass takes the two-folder aggregate as its observation.
    reconcile_destinations(&mut app);

    app.config_for_test(|config| config.subsonic_music.aggregate_libraries = false);
    reconcile_destinations(&mut app);

    assert_eq!(
        crate::gui_core::test_support::stub_gui_state(|gui| gui
            .music_kept_albums
            .get(&emby)
            .and_then(|pick| pick.saved())
            .cloned()),
        Some("alb-ill".to_string()),
        "the Emby destination at the same index keeps its kept album"
    );
    assert_eq!(
        crate::gui_core::test_support::stub_gui_state(|gui| gui
            .music_kept_albums
            .get(&subsonic)
            .and_then(|pick| pick.saved())
            .cloned()),
        None,
        "the Subsonic destination whose membership changed is cleared"
    );
}

/// Contract (change `unify-service-setup-lifecycle` design D9; spec
/// `subsonic-music-library`): the commit cleared the listings the loaded album
/// rows described, so the reconcile drops the Subsonic destinations' rows when
/// the Library layout in force changed, and leaves an Emby destination's rows
/// alone.
#[test]
fn a_layout_change_drops_the_subsonic_destinations_rows() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    let mut app = app_with_music_groups(&http);
    app.install_subsonic_music_for_test(
        vec![MusicFolder {
            id: FOLDER_A.to_string(),
            name: Some(format!("Music {FOLDER_A}")),
        }],
        subsonic_client(&http),
    );
    let emby = MusicDestination::emby(0);
    let subsonic = MusicDestination::subsonic(0);
    crate::gui_core::test_support::stub_gui_state(|gui| {
        seed_group_albums(gui, emby, "group-1", vec![album("alb-ill", "Illmatic")]);
        seed_group_albums(gui, subsonic, FOLDER_A, vec![album("alb-a", "First Album")]);
    });
    // The first pass takes the layout in force as its observation.
    reconcile_destinations(&mut app);

    app.config_for_test(|config| {
        config.subsonic_music.levels = vec!["album".to_owned()];
    });
    reconcile_destinations(&mut app);

    let holds_rows = |dest: MusicDestination| {
        crate::gui_core::test_support::stub_gui_state(|gui| gui.music_albums.contains_key(&dest))
    };
    assert!(
        !holds_rows(subsonic),
        "the Subsonic destination drops the rows of the shape the commit cleared"
    );
    assert!(
        holds_rows(emby),
        "the Emby destination at the same index keeps its rows"
    );
}

/// Contract (change `unify-service-setup-lifecycle` design D9; spec
/// `subsonic-music-library`, *The library shows the new layout with no
/// restart*): a group's album fetch that was in flight when the layout change
/// dropped the destination's rows lands into nothing, so the store never paints
/// a row the commit cleared.
///
/// Regression guard for the unit review P2 of 2026-12-08: the drop cleared the
/// rows and the in-flight marks, but the landing path was unconditional, so the
/// old shape's group list came back and stayed painted until the destination
/// was re-navigated.
#[test]
fn a_layout_change_drops_an_in_flight_group_albums_landing() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    let mut app = app_with_music_groups(&http);
    app.install_subsonic_music_for_test(
        vec![MusicFolder {
            id: FOLDER_A.to_string(),
            name: Some(format!("Music {FOLDER_A}")),
        }],
        subsonic_client(&http),
    );
    let subsonic = MusicDestination::subsonic(0);
    // The first pass takes the layout in force as its observation.
    reconcile_destinations(&mut app);
    // The folder's first album load is in flight when the layout is saved.
    crate::gui_core::test_support::stub_gui_state(|gui| {
        gui.music_albums
            .entry(subsonic)
            .or_default()
            .insert(FOLDER_A.to_string(), GuiGroupAlbums::Loading);
    });

    app.config_for_test(|config| {
        config.subsonic_music.levels = vec!["album".to_owned()];
    });
    reconcile_destinations(&mut app);

    let landing = crate::gui_core::test_support::stub_gui_state(|gui| {
        install_client_event(
            gui,
            mbv_client_core::state::library_fetch_events::LibraryFetchEvent::GroupAlbums {
                lib_idx: 0,
                library: mbv_music_model::MusicLibraryRef {
                    service: mbv_queue::ServiceKind::Subsonic,
                    library_id: FOLDER_A.to_string(),
                },
                group_id: FOLDER_A.to_string(),
                result: Ok(vec![album("al-a", "A")]),
            },
        )
    });

    assert_eq!(
        landing,
        ClientEventLanding::Stale,
        "the layout change made the in-flight fetch's rows stale"
    );
    assert_eq!(
        crate::gui_core::test_support::stub_gui_state(|gui| gui
            .music_albums
            .get(&subsonic)
            .and_then(|groups| groups.get(FOLDER_A).cloned())),
        None,
        "the cleared group's rows do not come back"
    );
}
