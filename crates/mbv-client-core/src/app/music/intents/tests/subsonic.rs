//! The Subsonic arms of the Music play and enqueue intents (change
//! `add-subsonic-service`, task 9.4): the album fan-out in disc and track
//! order, its Shuffle and Enqueue sequences, the folder-name route, and the
//! asked-of-nothing Emby server.
//!
//! Every request runs over `mbv_net`'s mock transport, and the Owner is a stub
//! whose ctrl compatibility carries the `subsonic-queue` capability, so no
//! server is started and no live Owner is needed.

use super::super::MusicTarget;
use crate::app::state::link_events::LinkEvents;
use crate::app::state::service_runtime::SubsonicRuntime;
use crate::app::test_seams::{DAEMON_ROUTE_CONNECT_OVERRIDE, DAEMON_ROUTE_CONNECT_TEST_LOCK};
use crate::app::tests::install_test_emby;
use crate::app::{App, LibEvent, MusicEvent, stub_app_with_queue_and_cmd_rx};
use mbv_core::service_runtime::ServiceState;
use mbv_ctrl::CtrlCmd;
use mbv_music_model::{MusicAlbum, MusicLibraryRef, MusicService};
use mbv_net::mock_http::MockHttp;
use mbv_queue::{QueueItem, QueueSource};
use mbv_subsonic::{MusicFolder, SubsonicAuth, SubsonicClient};

/// The server URL and account the mock transport authenticates as.
const SERVER_URL: &str = "http://127.0.0.1:1";
const PASSWORD: &str = "sesame";

/// The one Music folder the runtime lists, and the name its route table is
/// read with.
const FOLDER_ID: &str = "folder-1";
const FOLDER_NAME: &str = "Music";

/// The owner slot an anchored enqueue enters ahead of, resolved by the drop
/// before the intent takes it (`gui-native-drag-and-drop` design D12).
const ANCHOR: u64 = 7;

/// The album the intents play, its disc folder, and its cover, as the album
/// listing and the album-level row name them.
const ALBUM: &str = "al-9";
const ALBUM_NAME: &str = "First Album";
const COVER: &str = "cov-1";
const DISC: &str = "disc-9";

/// A `getMusicDirectory` answer for the album folder: the first disc's track
/// and the second disc's folder.
const ALBUM_FOLDER: &str = r#"{
    "subsonic-response": {
        "status": "ok",
        "version": "1.16.1",
        "directory": {
            "id": "al-9",
            "child": [
                {"id": "tr-1", "parent": "al-9", "title": "One", "artist": "De La Soul", "track": 1, "suffix": "flac"},
                {"id": "disc-9", "parent": "al-9", "isDir": true, "title": "Disc 2"}
            ]
        }
    }
}"#;

/// The second disc's own listing: one track with no disc tag of its own.
const SECOND_DISC: &str = r#"{
    "subsonic-response": {
        "status": "ok",
        "version": "1.16.1",
        "directory": {
            "id": "disc-9",
            "child": [
                {"id": "tr-2", "parent": "disc-9", "title": "Two", "artist": "De La Soul", "track": 1, "suffix": "flac"}
            ]
        }
    }
}"#;

/// The endpoints a route test's connect seam was asked for, so the test reads
/// the chosen route without a live daemon.
static CONNECTED_ENDPOINTS: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// A route connect seam that records the endpoint and answers with a stub
/// owner.
fn record_route_connect(
    endpoint: &mbv_remote_player::DaemonEndpoint,
) -> (mbv_remote_player::RemotePlayer, LinkEvents) {
    CONNECTED_ENDPOINTS
        .lock()
        .unwrap()
        .push(endpoint.to_string());
    let (remote, rx) = mbv_remote_player::RemotePlayer::stub(Vec::new(), 0);
    (remote, LinkEvents::new(rx))
}

/// The endpoints the connect seam was asked for.
fn connected_endpoints() -> Vec<String> {
    CONNECTED_ENDPOINTS.lock().unwrap().clone()
}

/// The library ref of the one Music folder the runtime lists.
fn library() -> MusicLibraryRef {
    MusicLibraryRef {
        service: MusicService::Subsonic,
        library_id: FOLDER_ID.into(),
    }
}

/// The album target the intents address.
fn album_target() -> MusicTarget {
    MusicTarget::Albums(vec![ALBUM.into()])
}

/// An `App` whose Owner accepts Subsonic items, whose Subsonic runtime holds a
/// client over `http`, and whose Emby client is a second mock transport, so a
/// test sees every request either Service receives.
fn subsonic_app(
    http: &MockHttp,
    emby_http: &MockHttp,
) -> (App, std::sync::mpsc::Receiver<CtrlCmd>) {
    let (mut app, _construction_rx) = stub_app_with_queue_and_cmd_rx(0);
    let command_rx = app.set_subsonic_admission_for_test(true);
    let client = SubsonicClient::new(
        SERVER_URL,
        "reader",
        &SubsonicAuth::Password(PASSWORD.into()),
    )
    .expect("the client builds")
    .with_test_agent(http.agent());
    let mut runtime = SubsonicRuntime::new(true);
    runtime.gate.state = ServiceState::Ready;
    runtime.gate.committed = Some(client);
    runtime.folders = vec![MusicFolder {
        id: FOLDER_ID.into(),
        name: Some(FOLDER_NAME.into()),
    }];
    app.subsonic_runtime = runtime;
    let mut config = app.config.lock().unwrap().clone();
    config.server_url = "http://127.0.0.1:1".into();
    install_test_emby(&mut app, config);
    let emby_client = app
        .emby_runtime
        .committed
        .as_ref()
        .unwrap()
        .lock()
        .unwrap()
        .clone()
        .with_test_agent(emby_http.agent());
    app.emby_runtime = crate::app::state::service_runtime::EmbyRuntime::ready(std::sync::Arc::new(
        std::sync::Mutex::new(emby_client),
    ));
    (app, command_rx)
}

/// Land the album-level listing's row for [`ALBUM`], as the group album fetch
/// lands it in the album-only shape: the rows are keyed by the library folder,
/// and the queue items carry no group.
fn land_album_row(app: &mut App) {
    let generation = app.subsonic_runtime.generation();
    app.handle_lib_event(
        LibEvent::Music(MusicEvent::SubsonicAlbumRowsFetched {
            generation,
            listing: FOLDER_ID.into(),
            group: None,
            albums: vec![MusicAlbum {
                id: ALBUM.into(),
                name: ALBUM_NAME.into(),
                artist: String::new(),
                artist_refs: Vec::new(),
                year: 0,
                child_count: None,
                cover_id: Some(COVER.into()),
            }],
        }),
        None,
    );
}

/// A transport that answers the album folder and its disc folder, and nothing
/// else.
fn album_transport() -> MockHttp {
    let http = MockHttp::new();
    http.respond_when(&format!("id={ALBUM}"), 200, ALBUM_FOLDER);
    http.respond_when(&format!("id={DISC}"), 200, SECOND_DISC);
    http
}

/// The last `UnifiedQueueReplace` the stub Owner received: the ids its slots
/// hold, its start index, and the source it was labelled with.
fn last_replacement(
    command_rx: &std::sync::mpsc::Receiver<CtrlCmd>,
) -> Option<(Vec<String>, Option<usize>, QueueSource)> {
    command_rx
        .try_iter()
        .fold(None, |last, command| match command {
            CtrlCmd::UnifiedQueueReplace {
                slots,
                start_idx,
                source,
                ..
            } => Some((
                slots
                    .into_iter()
                    .map(|slot| slot.item.id().to_owned())
                    .collect(),
                start_idx,
                source,
            )),
            _ => last,
        })
}

/// The Subsonic queue items of the last replacement, so a test reads the facts
/// one item carries.
fn replaced_subsonic_items(
    command_rx: &std::sync::mpsc::Receiver<CtrlCmd>,
) -> Vec<mbv_queue::SubsonicQueueItem> {
    command_rx.try_iter().fold(Vec::new(), |mut held, command| {
        if let CtrlCmd::UnifiedQueueReplace { slots, .. } = command {
            held = slots
                .into_iter()
                .filter_map(|slot| match slot.item {
                    QueueItem::Subsonic(item) => Some(*item),
                    _ => None,
                })
                .collect();
        }
        held
    })
}

/// The item ids of the last `UnifiedQueueAppend` the stub Owner received, and
/// the owner slot it enters ahead of.
fn last_append(
    command_rx: &std::sync::mpsc::Receiver<CtrlCmd>,
) -> Option<(Vec<String>, Option<u64>)> {
    command_rx
        .try_iter()
        .fold(None, |last, command| match command {
            CtrlCmd::UnifiedQueueAppend { items, before, .. } => Some((
                items.iter().map(|item| item.id().to_owned()).collect(),
                before,
            )),
            _ => last,
        })
}

#[test]
fn subsonic_album_play_queues_the_tracks_in_disc_and_track_order() {
    let _guard = crate::app::config::TestStateDirGuard::new();
    let emby_http = MockHttp::new();
    let (mut app, command_rx) = subsonic_app(&album_transport(), &emby_http);
    land_album_row(&mut app);

    app.play_music(&library(), album_target(), false);

    assert_eq!(
        last_replacement(&command_rx),
        Some((
            vec!["tr-1".to_owned(), "tr-2".to_owned()],
            Some(0),
            QueueSource::Unknown
        ))
    );
    assert!(
        emby_http.requests().is_empty(),
        "a Subsonic item asks no Emby server: {:?}",
        emby_http.requests()
    );
}

#[test]
fn a_subsonic_play_carries_the_album_its_listing_named() {
    let _guard = crate::app::config::TestStateDirGuard::new();
    let (mut app, command_rx) = subsonic_app(&album_transport(), &MockHttp::new());
    land_album_row(&mut app);

    app.play_music(&library(), album_target(), false);

    let items = replaced_subsonic_items(&command_rx);
    let first = items
        .first()
        .expect("the replacement holds the album's tracks");
    assert_eq!(first.album, ALBUM_NAME);
    assert_eq!(first.cover_id.as_deref(), Some(COVER));
    assert_eq!(first.suffix.as_deref(), Some("flac"));
}

#[test]
fn a_subsonic_shuffle_queues_every_track_and_labels_the_source() {
    let _guard = crate::app::config::TestStateDirGuard::new();
    let (mut app, command_rx) = subsonic_app(&album_transport(), &MockHttp::new());

    app.play_music(&library(), album_target(), true);

    let (mut ids, start_idx, source) = last_replacement(&command_rx).expect("the shuffle replaces");
    ids.sort();
    assert_eq!(ids, vec!["tr-1".to_owned(), "tr-2".to_owned()]);
    assert_eq!(start_idx, Some(0));
    assert_eq!(source, QueueSource::Shuffle);
}

#[test]
fn a_subsonic_enqueue_appends_the_albums_tracks() {
    let _guard = crate::app::config::TestStateDirGuard::new();
    let (mut app, command_rx) = subsonic_app(&album_transport(), &MockHttp::new());

    app.enqueue_music(&library(), album_target(), false, None);

    assert_eq!(
        last_append(&command_rx),
        Some((vec!["tr-1".to_owned(), "tr-2".to_owned()], None))
    );
}

/// The Subsonic arm hands `App::enqueue_music`'s anchor to its own append.
#[test]
fn the_subsonic_music_enqueue_appends_before_the_anchor() {
    let _guard = crate::app::config::TestStateDirGuard::new();
    let (mut app, command_rx) = subsonic_app(&album_transport(), &MockHttp::new());

    app.enqueue_music(&library(), album_target(), false, Some(ANCHOR));

    assert_eq!(
        last_append(&command_rx),
        Some((vec!["tr-1".to_owned(), "tr-2".to_owned()], Some(ANCHOR)))
    );
}

#[test]
fn a_routed_subsonic_folder_plays_on_its_endpoint() {
    let _guard = crate::app::config::TestStateDirGuard::new();
    let _connect_guard = DAEMON_ROUTE_CONNECT_TEST_LOCK.lock().unwrap();
    *DAEMON_ROUTE_CONNECT_OVERRIDE.lock().unwrap() = Some(record_route_connect);

    let (mut app, _command_rx) = subsonic_app(&album_transport(), &MockHttp::new());
    app.library_routes
        .insert(FOLDER_NAME.to_lowercase(), "tcp://127.0.0.1:9200".into());
    app.play_music(&library(), album_target(), false);
    let endpoints = connected_endpoints();

    *DAEMON_ROUTE_CONNECT_OVERRIDE.lock().unwrap() = None;
    assert_eq!(endpoints, vec!["tcp://127.0.0.1:9200".to_string()]);
}

#[test]
fn an_owner_without_the_subsonic_capability_receives_no_item() {
    let _guard = crate::app::config::TestStateDirGuard::new();
    let (mut app, _admitting_rx) = subsonic_app(&album_transport(), &MockHttp::new());
    let command_rx = app.set_subsonic_admission_for_test(false);

    app.play_music(&library(), album_target(), false);

    assert_eq!(last_replacement(&command_rx), None);
    assert_eq!(
        app.newest_toast_text(),
        "This Player owner cannot play Subsonic items"
    );
}

/// One cached track row of [`ALBUM`], as the album listing holds it.
fn cached_track(id: &str, number: u32) -> mbv_subsonic::SubsonicTrack {
    mbv_subsonic::SubsonicTrack {
        track: mbv_music_model::MusicTrack {
            id: id.to_owned(),
            title: id.to_owned(),
            album_id: ALBUM.to_owned(),
            disc: 1,
            number,
            duration_secs: 120,
            artist: "De La Soul".to_owned(),
        },
        suffix: Some("flac".to_owned()),
    }
}

/// Contract (design D2, D8): a Subsonic artist-page track plays the album whose
/// cached listing holds the track, from that track, and shuffle does not
/// reorder it. An album the page names before it, with no cached listing, is
/// passed over.
#[test]
fn a_subsonic_artist_track_plays_the_album_that_holds_the_track() {
    let _guard = crate::app::config::TestStateDirGuard::new();
    let (mut app, command_rx) = subsonic_app(&MockHttp::new(), &MockHttp::new());
    land_album_row(&mut app);
    app.subsonic_music.store_album(
        ALBUM.to_owned(),
        vec![cached_track("tr-1", 1), cached_track("tr-2", 2)],
    );

    app.play_music(
        &library(),
        MusicTarget::ArtistTrack {
            album_ids: vec!["al-uncached".into(), ALBUM.into()],
            track_id: "tr-2".into(),
        },
        true,
    );

    assert_eq!(
        last_replacement(&command_rx),
        Some((
            vec!["tr-1".to_owned(), "tr-2".to_owned()],
            Some(1),
            QueueSource::Unknown
        ))
    );
}
