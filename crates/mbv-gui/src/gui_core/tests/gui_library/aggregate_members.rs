//! Tests of an aggregate Music destination's album members (provenance: change
//! `close-music-model-seam`, tasks 6.2 and 6.3). An album a second member
//! holds shows, routes, and opens its menu as an album of the first member does
//! (spec `music-library-model`, *An aggregate destination acts on every
//! member's albums*). The Subsonic folders and the Emby libraries are the
//! in-memory fixtures of their own test files; no request leaves the process.

use super::*;
use crate::bridge::frame::list::{GuiRowActionId, GuiRowKey};
use crate::bridge::intent::GuiListAct;
use crate::gui_core::gui_library::filesystem_folders::FilesystemViewMode;
use mbv_subsonic::{MusicFolder, SubsonicAuth, SubsonicClient};

const FOLDER_A: &str = "folder-a";
const FOLDER_B: &str = "folder-b";

/// A client over `http`, as the committed Subsonic setup carries one.
fn subsonic_client(http: &MockHttp) -> SubsonicClient {
    SubsonicClient::new(
        "http://127.0.0.1:1",
        "reader",
        &SubsonicAuth::Password("secret".into()),
    )
    .expect("the client builds")
    .with_test_agent(http.agent())
}

/// A stub `App` whose Subsonic Service is Ready and lists two folders, which
/// aggregate into one Music destination under the default name.
fn app_with_two_subsonic_folders(http: &MockHttp) -> App {
    let mut app = make_app_stub();
    app.config_for_test(|config| {
        config.subsonic_music.levels = vec!["album".to_owned()];
    });
    let folders = [FOLDER_A, FOLDER_B]
        .iter()
        .map(|id| MusicFolder {
            id: (*id).to_string(),
            name: Some(format!("Music {id}")),
        })
        .collect();
    app.install_subsonic_music_for_test(folders, subsonic_client(http));
    app
}

/// One album as a folder's listing lands it.
pub(super) fn folder_album(id: &str, name: &str) -> MusicAlbum {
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

/// Seed the two folders' album stores: the first folder holds `al-a`, and the
/// second folder holds `al-b`, which the tests act on.
fn seed_two_folder_albums() {
    stub_gui_state(|gui| {
        gui.music_albums
            .entry(MusicDestination::subsonic(0))
            .or_default()
            .insert(
                FOLDER_A.to_string(),
                GuiGroupAlbums::Loaded(vec![folder_album("al-a", "First Folder Album")]),
            );
        gui.music_albums
            .entry(MusicDestination::subsonic(1))
            .or_default()
            .insert(
                FOLDER_B.to_string(),
                GuiGroupAlbums::Loaded(vec![folder_album("al-b", "Second Folder Album")]),
            );
    });
}

/// A stub `App` whose aggregate Emby Music destination holds two members, each
/// with one loaded album in its own member's store slot.
fn app_with_two_emby_members(http: &MockHttp) -> App {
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
    stub_gui_state(|gui| {
        gui.music_albums
            .entry(MusicDestination::emby(0))
            .or_default()
            .insert(
                LIB_ID.to_string(),
                GuiGroupAlbums::Loaded(vec![stored_album(
                    "alb-a",
                    "Member A Album",
                    "Artist A",
                    1980,
                )]),
            );
        gui.music_albums
            .entry(MusicDestination::emby(1))
            .or_default()
            .insert(
                "lib-music-b".to_string(),
                GuiGroupAlbums::Loaded(vec![stored_album(
                    "alb-b",
                    "Member B Album",
                    "Artist B",
                    1990,
                )]),
            );
    });
    app
}

/// A show command on an album of the second folder heroes that album in the
/// aggregate destination (spec scenario *Show an album of the second folder*).
#[test]
fn a_show_command_heroes_an_album_of_the_second_folder() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    let mut app = app_with_two_subsonic_folders(&http);
    seed_two_folder_albums();

    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::ShowAlbum {
            dest: MusicDestination::subsonic(0),
            album_id: "al-b".into(),
        },
    );

    let picked = gui_music_projection_at(&mut app, MusicDestination::subsonic(0))
        .hero
        .and_then(|hero| match hero.subject {
            GuiMusicHeroSubject::Album(album) => Some(album.album_id),
            GuiMusicHeroSubject::Artist(_) => None,
        });
    assert_eq!(picked, Some("al-b".to_string()));
}

/// A play of an album of the second folder routes to the second folder, so
/// its queue items name that folder (spec scenario *Play an album of a routed
/// second folder*).
#[test]
fn a_play_of_a_second_folder_album_routes_to_that_folder() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    let app = app_with_two_subsonic_folders(&http);
    seed_two_folder_albums();

    let routed = stub_gui_state(|gui| {
        crate::gui_core::gui_library::music_row_destination(
            &app,
            gui,
            MusicDestination::subsonic(0),
            &MusicRowTarget::Album("al-b".into()),
        )
    });

    assert_eq!(routed, MusicDestination::subsonic(1));
}

/// The row menu of an album of the second Emby member holds the entries of an
/// album of the first member (spec scenario *Open the menu of an album of the
/// second member*).
#[test]
fn the_menu_of_a_second_emby_members_album_holds_the_first_members_entries() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    let mut app = app_with_two_emby_members(&http);
    app.set_panel_focus(PanelFocus::Library);
    let dest = MusicDestination::emby(0);

    let first = with_stub_gui(&mut app, |core| {
        core.gui_library_menu(dest, &MusicRowTarget::Album("alb-a".into()))
    });
    let second = with_stub_gui(&mut app, |core| {
        core.gui_library_menu(dest, &MusicRowTarget::Album("alb-b".into()))
    });

    assert!(!first.is_empty(), "the first member's album has a menu");
    assert_eq!(second, first);
}

/// The first readable Filesystem folder, which the aggregate lists first.
pub(super) const FILESYSTEM_FOLDER_A: &str = "/library/music-a";

/// The second readable Filesystem folder, which holds the album the tests act
/// on (provenance: change `close-music-model-seam`, task 6.2).
pub(super) const FILESYSTEM_FOLDER_B: &str = "/library/music-b";

/// The second folder's album, named by its absolute folder path.
pub(super) const FILESYSTEM_ALBUM_B: &str = "/library/music-b/Second Album";

/// The track of the second folder's album that a play starts at. A play names
/// the track by its absolute row id, which the folder read's own path joined to
/// the folder root gives (the start match compares those two).
pub(super) const FILESYSTEM_TRACK_B: &str = "/library/music-b/Second Album/1-02 Two.flac";

/// The second folder's album tracks, as its folder read answers them.
fn second_folder_tracks() -> Vec<mbv_music_model::MusicTrack> {
    ["Second Album/1-01 One.flac", FILESYSTEM_TRACK_B]
        .iter()
        .enumerate()
        .map(|(index, id)| mbv_music_model::MusicTrack {
            id: (*id).to_string(),
            title: (*id).to_string(),
            album_id: FILESYSTEM_ALBUM_B.to_string(),
            disc: 1,
            number: u32::try_from(index + 1).unwrap_or_default(),
            duration_secs: 120,
            artist: String::new(),
        })
        .collect()
}

/// A stub `App` whose two readable Filesystem folders aggregate into one
/// destination.
fn app_with_two_filesystem_folders() -> App {
    let mut app = make_app_stub();
    app.seed_filesystem_folders_for_test(&[
        (FILESYSTEM_FOLDER_A, true),
        (FILESYSTEM_FOLDER_B, true),
    ]);
    app.config_for_test(|config| config.filesystem.music.aggregate_libraries = true);
    app
}

/// Seed the second folder's album store as a landed listing leaves it, so the
/// row's album resolves to that folder.
pub(super) fn seed_second_folder_album() {
    stub_gui_state(|gui| {
        gui.music_albums
            .entry(MusicDestination::filesystem(1))
            .or_default()
            .insert(
                FILESYSTEM_FOLDER_B.to_string(),
                GuiGroupAlbums::Loaded(vec![folder_album(FILESYSTEM_ALBUM_B, "Second Album")]),
            );
    });
}

/// Land the one library event the worker sent, as the Client's drain does.
pub(super) fn land_one_library_event(app: &mut App) {
    let event = app
        .recv_lib_event_within_for_test(std::time::Duration::from_secs(2))
        .expect("the worker reports its result");
    app.handle_lib_event(event, None);
}

/// The library and start slot of the last Filesystem queue replacement the
/// stub owner received: the folder each queued item names, and the start slot.
fn replaced_queue(
    command_rx: &std::sync::mpsc::Receiver<mbv_ctrl::CtrlCmd>,
) -> (Vec<String>, Option<usize>) {
    let commands: Vec<mbv_ctrl::CtrlCmd> = command_rx.try_iter().collect();
    commands
        .iter()
        .rev()
        .find_map(|command| match command {
            mbv_ctrl::CtrlCmd::UnifiedQueueReplace {
                slots, start_idx, ..
            } => Some((
                slots
                    .iter()
                    .filter_map(|slot| match &slot.item {
                        mbv_queue::QueueItem::Filesystem(item) => Some(item.library.clone()),
                        _ => None,
                    })
                    .collect(),
                *start_idx,
            )),
            _ => None,
        })
        .expect("the play replaces the queue")
}

/// Opening an album of the second Filesystem folder reads its tracks under that
/// folder's root, not the aggregate's lead (spec `music-library-model`, *An
/// aggregate destination acts on every member's albums*).
#[test]
fn opening_a_filesystem_album_of_the_second_folder_reads_under_that_folder() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = app_with_two_filesystem_folders();
    let roots = app.install_filesystem_album_tracks_for_test(second_folder_tracks());
    seed_second_folder_album();

    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::OpenAlbum {
            dest: MusicDestination::filesystem(0),
            album_id: FILESYSTEM_ALBUM_B.into(),
        },
    );
    land_one_library_event(&mut app);

    let read_roots = roots
        .lock()
        .expect("the read record is not poisoned")
        .clone();
    assert_eq!(
        read_roots,
        vec![std::path::PathBuf::from(FILESYSTEM_FOLDER_B)],
        "the album's tracks are read from the second folder"
    );
}

/// Playing a track of the second Filesystem folder queues its album under that
/// folder and starts the queue at the track (spec scenario *Play an album of a
/// routed second folder*, applied to a Filesystem track).
#[test]
fn playing_a_filesystem_track_of_the_second_folder_queues_it_there() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = app_with_two_filesystem_folders();
    let command_rx = app.set_filesystem_admission_for_test(true);
    app.install_filesystem_album_tracks_for_test(second_folder_tracks());
    seed_second_folder_album();

    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::PlayMusic {
            dest: MusicDestination::filesystem(0),
            target: MusicRowTarget::Track {
                album_id: FILESYSTEM_ALBUM_B.into(),
                track_id: FILESYSTEM_TRACK_B.into(),
            },
        },
    );
    land_one_library_event(&mut app);

    let (libraries, start) = replaced_queue(&command_rx);
    assert_eq!(
        libraries,
        vec![FILESYSTEM_FOLDER_B.to_string(); 2],
        "every queued track names the second folder"
    );
    assert_eq!(start, Some(1), "the queue starts at the played track");
}

/// The first Filesystem folder's album, which an artist page lists before the
/// second folder's album (provenance: PR #1176 review).
const FILESYSTEM_ALBUM_A: &str = "/library/music-a/First Album";

/// Seed the first folder's album store with the artist page's first album, so
/// the page's first album resolves to the first folder.
fn seed_first_folder_album() {
    stub_gui_state(|gui| {
        gui.music_albums
            .entry(MusicDestination::filesystem(0))
            .or_default()
            .insert(
                FILESYSTEM_FOLDER_A.to_string(),
                GuiGroupAlbums::Loaded(vec![folder_album(FILESYSTEM_ALBUM_A, "First Album")]),
            );
    });
}

/// Load the second folder's album tracks into the Filesystem track cache, as
/// opening the album does, so the artist page's track resolves to that album.
fn open_second_folder_album(app: &mut App) {
    apply_gui_library_command(
        app,
        GuiLibraryCommand::OpenAlbum {
            dest: MusicDestination::filesystem(0),
            album_id: FILESYSTEM_ALBUM_B.into(),
        },
    );
    land_one_library_event(app);
}

/// Playing an artist page's track of the second Filesystem folder queues it
/// under that folder, though the page's first album sits in the first folder
/// (provenance: PR #1176 review; spec scenario *Play an album of a routed
/// second folder*, applied to an artist page track).
#[test]
fn playing_an_artist_track_of_the_second_filesystem_folder_queues_it_there() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = app_with_two_filesystem_folders();
    let command_rx = app.set_filesystem_admission_for_test(true);
    app.install_filesystem_album_tracks_for_test(second_folder_tracks());
    seed_first_folder_album();
    seed_second_folder_album();
    open_second_folder_album(&mut app);

    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::PlayArtistTrack {
            dest: MusicDestination::filesystem(0),
            album_ids: vec![FILESYSTEM_ALBUM_A.into(), FILESYSTEM_ALBUM_B.into()],
            track_id: FILESYSTEM_TRACK_B.into(),
        },
    );
    land_one_library_event(&mut app);

    let (libraries, start) = replaced_queue(&command_rx);
    assert_eq!(
        libraries,
        vec![FILESYSTEM_FOLDER_B.to_string(); 2],
        "every queued track names the second folder"
    );
    assert_eq!(start, Some(1), "the queue starts at the played track");
}

/// Regression: a list act on a Filesystem album row inside a collection
/// resolves to its command. The collection key and the album id are absolute
/// paths, so the row key must read back to its collection and row — the
/// Grouped Music view resolved every such row to nothing.
#[test]
fn a_list_act_on_a_filesystem_album_row_inside_a_collection_resolves() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = app_with_two_filesystem_folders();
    seed_second_folder_album();
    app.seed_active_tab_for_test(TabSelection::library(ServiceKind::Filesystem, 0));
    stub_gui_state(|gui| {
        gui.set_filesystem_view_mode(MusicDestination::filesystem(0), FilesystemViewMode::Grouped);
    });

    let command = with_stub_gui(&mut app, |core| {
        core.resolve_library_list(&GuiListAct::RowAction(
            GuiRowKey::new(format!(
                "collection:{FILESYSTEM_FOLDER_B}/album:{FILESYSTEM_ALBUM_B}"
            )),
            GuiRowActionId::Play,
        ))
    });

    assert_eq!(
        command,
        Some(GuiLibraryCommand::PlayMusic {
            dest: MusicDestination::filesystem(0),
            target: MusicRowTarget::Album(FILESYSTEM_ALBUM_B.to_string()),
        }),
        "the album row inside its collection resolves to its play"
    );
}
