//! The Filesystem arms of the Music play and enqueue intents (change
//! `add-filesystem-service`, task 8.6, design D11): the album folders' reads run
//! off the core thread, the block they build lands on the shared library
//! channel, and the queue edit it was read for runs on the core thread.
//!
//! Every read runs through the App's `FilesystemMusicReads` seam and the one
//! readable folder is the core's own seeded runtime, so no test reads a path.
//! The Owner is a stub whose ctrl compatibility carries `filesystem-queue`.

use super::*;
use crate::app::state::app_struct::FilesystemMusic;
use crate::app::state::events::FilesystemBlockEdit;
use crate::app::state::service_setup::FilesystemMusicReads;
use crate::app::{LibEvent, MusicEvent};
use mbv_filesystem::FilesystemError;
use mbv_music_model::MusicTrack;
use mbv_queue::QueueItem;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

/// The one readable folder these tests play from.
const ROOT: &str = "/library/music";

/// The folder's own name, which its library route is read with.
const FOLDER_NAME: &str = "music";

/// Two album folders of [`ROOT`].
const ALBUM_A: &str = "/library/music/First Album";
const ALBUM_B: &str = "/library/music/Second Album";

/// The tracks of one album folder in the order the folder mapping answers them:
/// the first disc's two, then the second disc's.
const TRACKS: [&str; 3] = ["1-01 One.flac", "1-02 Two.flac", "2-01 Three.flac"];

/// How long a landing waits for the read's own worker, which answers at once:
/// the bound only fails a read that never lands.
const LANDING_BOUND: Duration = Duration::from_secs(5);

/// The endpoints a route test's connect seam was asked for, so the test reads
/// the chosen route without a live daemon.
static CONNECTED_ENDPOINTS: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// A route connect seam that records the endpoint and answers with a stub
/// owner.
fn record_route_connect(
    endpoint: &mbv_remote_player::DaemonEndpoint,
) -> (
    mbv_remote_player::RemotePlayer,
    std::sync::mpsc::Receiver<mbv_ctrl::player::PlayerEvent>,
) {
    CONNECTED_ENDPOINTS
        .lock()
        .unwrap()
        .push(endpoint.to_string());
    mbv_remote_player::RemotePlayer::stub(Vec::new(), 0)
}

/// The endpoints the connect seam was asked for.
fn connected_endpoints() -> Vec<String> {
    CONNECTED_ENDPOINTS.lock().unwrap().clone()
}

/// The library identity of the one readable folder.
fn library() -> MusicLibraryRef {
    MusicLibraryRef {
        service: MusicService::Filesystem,
        library_id: ROOT.to_owned(),
    }
}

/// The album target one album row names.
fn album_target(album: &str) -> MusicTarget {
    MusicTarget::Albums(vec![album.to_owned()])
}

/// The library-relative id of each of `TRACKS` in `album`.
fn track_paths(album: &str) -> Vec<String> {
    let folder = album.rsplit('/').next().unwrap_or_default();
    TRACKS
        .iter()
        .map(|file| format!("{folder}/{file}"))
        .collect()
}

/// The rows of the album folder `album`, in [`TRACKS`] order.
fn tracks_of(album: &str) -> Vec<MusicTrack> {
    TRACKS
        .iter()
        .enumerate()
        .map(|(index, file)| MusicTrack {
            id: format!("{}/{file}", album.rsplit('/').next().unwrap_or_default()),
            title: (*file).to_owned(),
            album_id: String::new(),
            disc: 1,
            number: u32::try_from(index).unwrap_or_default(),
            duration_secs: 120,
            artist: "De La Soul".to_owned(),
        })
        .collect()
}

/// A stub `App` whose Filesystem Service lists one readable folder and whose
/// folder reads answer whatever `tracks` returns for the folder they list.
fn app_with_reads(
    tracks: impl Fn(&Path) -> Result<Vec<MusicTrack>, FilesystemError> + Send + Sync + 'static,
) -> (App, std::sync::mpsc::Receiver<mbv_ctrl::CtrlCmd>) {
    let (mut app, _construction_rx) = stub_app_with_queue_and_cmd_rx(0);
    let command_rx = app.set_filesystem_admission_for_test(true);
    app.seed_filesystem_folders_for_test(&[(ROOT, true)]);
    let answer = Arc::new(tracks);
    app.filesystem_music = FilesystemMusic::new(FilesystemMusicReads {
        groups: Arc::new(|_root: &Path, _levels: &[String]| Ok(Vec::new())),
        albums: Arc::new(|_root: &Path, _dir: &Path| Ok(Vec::new())),
        tracks: Arc::new(move |_root: &Path, album: &Path| answer(album)),
        covers: Arc::new(|_album: &Path, _first_track: Option<&Path>| None),
        ..FilesystemMusicReads::nothing()
    });
    (app, command_rx)
}

/// A stub `App` whose album folders answer the three rows of the album they
/// list, and a failed one when the folder reads answer nothing.
fn app_with_three_tracks() -> (App, std::sync::mpsc::Receiver<mbv_ctrl::CtrlCmd>) {
    app_with_reads(|album| {
        let name = album
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default();
        let album = if name == "First Album" {
            ALBUM_A
        } else {
            ALBUM_B
        };
        Ok(tracks_of(album))
    })
}

/// Land the one block the read worker sent.
fn land_block(app: &mut App) {
    let event = app
        .channels
        .lib_rx
        .recv_timeout(LANDING_BOUND)
        .expect("the built block lands on the shared library channel");
    app.handle_lib_event(event, None);
}

/// Every command the stub owner received, drained once so a test reads each
/// view of them.
fn received(command_rx: &std::sync::mpsc::Receiver<mbv_ctrl::CtrlCmd>) -> Vec<mbv_ctrl::CtrlCmd> {
    command_rx.try_iter().collect()
}

/// The Filesystem items of the last `UnifiedQueueReplace` among `commands`, and
/// the start slot it named.
fn last_filesystem_replacement(
    commands: &[mbv_ctrl::CtrlCmd],
) -> Option<(Vec<mbv_queue::FilesystemQueueItem>, Option<usize>)> {
    commands.iter().rev().find_map(|command| match command {
        mbv_ctrl::CtrlCmd::UnifiedQueueReplace {
            slots, start_idx, ..
        } => Some((
            slots
                .iter()
                .filter_map(|slot| match &slot.item {
                    QueueItem::Filesystem(item) => Some((**item).clone()),
                    _ => None,
                })
                .collect(),
            *start_idx,
        )),
        _ => None,
    })
}

/// The item ids and the anchor of the last `UnifiedQueueAppend` among
/// `commands`.
fn last_append(commands: &[mbv_ctrl::CtrlCmd]) -> Option<(Vec<String>, Option<u64>)> {
    commands.iter().rev().find_map(|command| match command {
        mbv_ctrl::CtrlCmd::UnifiedQueueAppend { items, before, .. } => Some((
            items.iter().map(|item| item.id().to_owned()).collect(),
            *before,
        )),
        _ => None,
    })
}

/// Contract (spec `filesystem-playback`, *A Filesystem track is its own queue
/// item kind*; design D11): an album play replaces the queue with the album
/// folder's tracks in disc and track order, from the first slot, each an item
/// of this machine with no share.
#[test]
fn a_filesystem_album_play_queues_its_tracks_in_folder_order() {
    let (mut app, command_rx) = app_with_three_tracks();

    app.play_music(&library(), album_target(ALBUM_A), false);
    land_block(&mut app);

    let commands = received(&command_rx);
    let (items, start_idx) =
        last_filesystem_replacement(&commands).expect("the play replaces the queue");
    let paths: Vec<String> = items.iter().map(|item| item.path.clone()).collect();
    assert_eq!(
        paths,
        track_paths(ALBUM_A),
        "the queue takes the folder read's disc and track order"
    );
    assert_eq!(start_idx, Some(0), "an album play starts at its first slot");
    let first = items.first().expect("the replacement holds the tracks");
    assert_eq!(
        first.origin,
        crate::app::music::filesystem::this_machine(),
        "the item is this machine's own"
    );
    assert_eq!(first.library, ROOT, "the item names the folder it sits in");
    assert_eq!(first.album, "First Album");
    assert_eq!(first.extension, "flac");
    assert_eq!(first.duration_secs, Some(120));
    assert!(first.share.is_none(), "a play from disk needs no share");
}

/// Contract (design D11): a folder with a configured route plays on that
/// route's endpoint, as every other Music play does.
#[test]
fn a_routed_filesystem_folder_plays_on_its_endpoint() {
    let _connect_guard = DAEMON_ROUTE_CONNECT_TEST_LOCK.lock().unwrap();
    *DAEMON_ROUTE_CONNECT_OVERRIDE.lock().unwrap() = Some(record_route_connect);
    let (mut app, _command_rx) = app_with_three_tracks();
    app.library_routes
        .insert(FOLDER_NAME.into(), "tcp://127.0.0.1:9200".into());

    app.play_music(&library(), album_target(ALBUM_A), false);
    land_block(&mut app);
    let endpoints = connected_endpoints();

    *DAEMON_ROUTE_CONNECT_OVERRIDE.lock().unwrap() = None;
    assert_eq!(endpoints, vec!["tcp://127.0.0.1:9200".to_string()]);
}

/// Contract (design D11): an enqueue appends the album folder's tracks ahead of
/// the `before` anchor, and replaces nothing.
#[test]
fn a_filesystem_album_enqueue_appends_the_tracks() {
    let (mut app, command_rx) = app_with_three_tracks();

    app.enqueue_music(&library(), album_target(ALBUM_A), false, Some(ANCHOR));
    land_block(&mut app);

    let commands = received(&command_rx);
    assert_eq!(
        last_append(&commands),
        Some((track_paths(ALBUM_A), Some(ANCHOR)))
    );
    assert_eq!(
        last_filesystem_replacement(&commands),
        None,
        "an append replaces nothing"
    );
}

/// Contract (spec `ctrl-protocol`, scenario *Client sends to an owner without
/// the capability*): an Owner that did not negotiate the Filesystem transport
/// receives no item, and the Client says why.
#[test]
fn an_owner_without_the_filesystem_capability_receives_no_item() {
    let (mut app, _admitting_rx) = app_with_three_tracks();
    let command_rx = app.set_filesystem_admission_for_test(false);

    app.play_music(&library(), album_target(ALBUM_A), false);

    assert_eq!(last_filesystem_replacement(&received(&command_rx)), None);
    assert_eq!(
        app.newest_toast_text(),
        "This Player owner cannot play Filesystem tracks"
    );
}

/// Contract (change `add-filesystem-service`, task 8.6): a play whose folder
/// reads finish after a later play's lands nothing, so a slower first play
/// never replaces the queue the newer play placed.
#[test]
fn a_superseded_play_leaves_the_newer_plays_queue() {
    let (mut app, command_rx) = app_with_three_tracks();
    app.play_music(&library(), album_target(ALBUM_A), false);
    let superseded = app
        .channels
        .lib_rx
        .recv_timeout(LANDING_BOUND)
        .expect("the first play's block lands on the shared library channel");

    app.play_music(&library(), album_target(ALBUM_B), false);
    land_block(&mut app);
    app.handle_lib_event(superseded, None);

    let commands = received(&command_rx);
    let (items, _) =
        last_filesystem_replacement(&commands).expect("the newer play replaces the queue");
    let paths: Vec<String> = items.into_iter().map(|item| item.path).collect();
    assert_eq!(
        paths,
        track_paths(ALBUM_B),
        "the queue holds the album the user asked for last"
    );
}

/// Design D11: a folder that cannot be read reports the failure and submits no
/// queue edit, so a gone mount never empties the queue the user holds.
#[test]
fn a_failed_folder_read_changes_no_queue() {
    let (mut app, command_rx) = app_with_reads(|_album| Err(FilesystemError::NotFound));

    app.play_music(&library(), album_target(ALBUM_A), false);
    land_block(&mut app);

    assert_eq!(last_filesystem_replacement(&received(&command_rx)), None);
    assert!(
        app.newest_toast_text()
            .starts_with("Couldn't read the album folder"),
        "the read failure is reported, got {:?}",
        app.newest_toast_text()
    );
}

/// The serial of a Filesystem play's built block, which orders two plays by
/// request.
fn play_serial(event: &LibEvent) -> u64 {
    let LibEvent::Music(MusicEvent::FilesystemBlockBuilt {
        edit: FilesystemBlockEdit::Play { serial, .. },
        ..
    }) = event
    else {
        panic!("the read lands a Filesystem play block");
    };
    *serial
}

/// Contract (PR 1174 review; change `add-filesystem-service`, task 8.6): a play
/// whose folder read finishes after a user play from another Service was
/// requested lands nothing. The other Service's play tail moves the user-play
/// epoch the same way a synchronous play does.
#[test]
fn a_slow_filesystem_play_is_dropped_after_another_services_play() {
    let (mut app, command_rx) = app_with_three_tracks();
    app.play_music(&library(), album_target(ALBUM_A), false);
    app.advance_user_play_epoch_for_test();

    land_block(&mut app);

    assert_eq!(
        last_filesystem_replacement(&received(&command_rx)),
        None,
        "a play from another Service came after this one, so its queue is dropped"
    );
}

/// Contract (PR 1174 review): two Filesystem plays requested together both
/// carry the same user-play epoch, so the earlier play landing first must not
/// drop the later play. The later play still replaces the queue.
#[test]
fn a_later_filesystem_play_lands_when_the_earlier_one_lands_first() {
    let (mut app, command_rx) = app_with_three_tracks();
    app.play_music(&library(), album_target(ALBUM_A), false);
    app.play_music(&library(), album_target(ALBUM_B), false);
    let mut landings = vec![
        app.channels
            .lib_rx
            .recv_timeout(LANDING_BOUND)
            .expect("the first play's block lands on the shared library channel"),
        app.channels
            .lib_rx
            .recv_timeout(LANDING_BOUND)
            .expect("the second play's block lands on the shared library channel"),
    ];
    landings.sort_by_key(play_serial);
    for event in landings {
        app.handle_lib_event(event, None);
    }

    let commands = received(&command_rx);
    let (items, _) =
        last_filesystem_replacement(&commands).expect("the later play replaces the queue");
    let paths: Vec<String> = items.into_iter().map(|item| item.path).collect();
    assert_eq!(
        paths,
        track_paths(ALBUM_B),
        "the earlier play landed first, and the later play's queue still lands"
    );
}

/// Contract (spec `filesystem-music-library`, *Play, enqueue, and shuffle act
/// on tracks in album order*, scenario *Play a folder branch in plain folder
/// view*): playing a folder branch in plain folder view queues its recursive
/// tracks in tree order.
#[test]
fn playing_a_folder_branch_queues_recursive_tracks_in_tree_order() {
    let (mut app, _construction_rx) = stub_app_with_queue_and_cmd_rx(0);
    let command_rx = app.set_filesystem_admission_for_test(true);
    app.seed_filesystem_folders_for_test(&[(ROOT, true)]);
    app.filesystem_music = FilesystemMusic::new(FilesystemMusicReads {
        folder_tracks: Arc::new(|_root: &Path, _dir: &Path| {
            Ok(vec![
                MusicTrack {
                    id: "Branch/01 Top.flac".to_owned(),
                    title: "Top".to_owned(),
                    album_id: "Branch".to_owned(),
                    disc: 0,
                    number: 1,
                    duration_secs: 60,
                    artist: String::new(),
                },
                MusicTrack {
                    id: "Branch/Sub/02 Nested.flac".to_owned(),
                    title: "Nested".to_owned(),
                    album_id: "Branch/Sub".to_owned(),
                    disc: 0,
                    number: 2,
                    duration_secs: 90,
                    artist: String::new(),
                },
            ])
        }),
        ..FilesystemMusicReads::nothing()
    });

    app.play_filesystem_folder(&library(), &format!("{ROOT}/Branch"), None, false);
    land_block(&mut app);

    let commands = received(&command_rx);
    let (items, start_idx) =
        last_filesystem_replacement(&commands).expect("playing a folder replaces the queue");
    assert_eq!(start_idx, Some(0));
    let paths: Vec<String> = items.into_iter().map(|item| item.path).collect();
    assert_eq!(paths, ["Branch/01 Top.flac", "Branch/Sub/02 Nested.flac"]);
}

/// Contract (design D2, D8): a Filesystem artist-page track plays the album whose
/// cached listing holds the track, from that track, and shuffle does not reorder
/// it. The album named before it has no cached listing, so it is passed over.
#[test]
fn a_filesystem_artist_track_plays_the_album_that_holds_the_track() {
    let (mut app, command_rx) = app_with_three_tracks();
    // The cached rows hold absolute track ids, as the album listing stores them.
    let rows: Vec<MusicTrack> = tracks_of(ALBUM_B)
        .into_iter()
        .map(|row| MusicTrack {
            id: format!("{ROOT}/{}", row.id),
            ..row
        })
        .collect();
    let track_id = rows[1].id.clone();
    app.filesystem_music.store_album(ALBUM_B.to_owned(), rows);

    app.play_music(
        &library(),
        MusicTarget::ArtistTrack {
            album_ids: vec![ALBUM_A.into(), ALBUM_B.into()],
            track_id,
        },
        true,
    );
    land_block(&mut app);

    let (items, start_idx) = last_filesystem_replacement(&received(&command_rx))
        .expect("the play replaces the queue with the album that holds the track");
    let paths: Vec<String> = items.into_iter().map(|item| item.path).collect();
    assert_eq!(start_idx, Some(1));
    assert_eq!(paths, track_paths(ALBUM_B));
}
