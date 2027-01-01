//! The Music intents' own tests (add-subsonic-service row 3.5): the Emby arm
//! queues the items and takes the route the GUI's old entry points take, and a
//! stale library ref plays nothing.

use crate::app::state::link_events::LinkEvents;
mod filesystem;
mod subsonic;

use super::MusicTarget;
use crate::app::test_seams::{DAEMON_ROUTE_CONNECT_OVERRIDE, DAEMON_ROUTE_CONNECT_TEST_LOCK};
use crate::app::tests::install_test_emby;
use crate::app::{App, LibraryTab, stub_app_with_queue_and_cmd_rx};
use mbv_ctrl::CtrlCmd;
use mbv_emby_model::EmbyItem;
use mbv_emby_model::test_support::make_item;
use mbv_music_model::{MusicLibraryRef, MusicService};
use mbv_net::mock_http::MockHttp;
use mbv_queue::ServiceKind;
use mbv_ui_model::tab_selection::TabSelection;

/// The library ids the two Music tabs hold: index 0 is the destination's lead,
/// index 1 the member every intent here addresses.
const MUSIC_A: &str = "lib-a";
const MUSIC_B: &str = "lib-b";

/// The album the intents play, and its two tracks in reverse name order, so
/// the fan-out's own natural ordering is visible in the result.
const ALBUM_B: &str = "alb-b";
const ALBUM_TRACKS: &str = r#"{"Items":[
    {"Id":"trk-2","Name":"Track 2","Type":"Audio","MediaType":"Audio"},
    {"Id":"trk-1","Name":"Track 1","Type":"Audio","MediaType":"Audio"}
]}"#;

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

/// A stub App whose Owner records the queue ops it receives, over two Music
/// libraries on the mock Emby transport.
fn music_app(http: &MockHttp) -> (App, std::sync::mpsc::Receiver<CtrlCmd>) {
    let (mut app, command_rx) = stub_app_with_queue_and_cmd_rx(0);
    for (name, id) in [("Music A", MUSIC_A), ("Music B", MUSIC_B)] {
        let mut library = make_item(name, "CollectionFolder");
        library.id = id.into();
        library.collection_type = "music".into();
        app.libs.push(LibraryTab::new(library));
    }
    app.tab = TabSelection::library(ServiceKind::Emby, 0);
    let mut config = app.config.lock().unwrap().clone();
    config.server_url = "http://127.0.0.1:1".into();
    install_test_emby(&mut app, config);
    let client = app
        .emby_runtime
        .committed
        .as_ref()
        .unwrap()
        .lock()
        .unwrap()
        .clone()
        .with_test_agent(http.agent());
    app.emby_runtime = crate::app::state::service_runtime::EmbyRuntime::ready(std::sync::Arc::new(
        std::sync::Mutex::new(client),
    ));
    (app, command_rx)
}

/// The library ref of one of the two Music tabs.
fn music_ref(library_id: &str) -> MusicLibraryRef {
    MusicLibraryRef {
        service: MusicService::Emby,
        library_id: library_id.into(),
    }
}

/// The album row a Client resolves for `ALBUM_B`, as the GUI's store hands it
/// to the old entry points.
fn album_row() -> EmbyItem {
    let mut album = make_item("Album B", "MusicAlbum");
    album.id = ALBUM_B.into();
    album.is_folder = true;
    album
}

/// The item ids and start index of the last `UnifiedQueueReplace` the owner
/// received.
fn last_replacement(
    command_rx: &std::sync::mpsc::Receiver<CtrlCmd>,
) -> Option<(Vec<String>, Option<usize>)> {
    command_rx
        .try_iter()
        .fold(None, |last, command| match command {
            CtrlCmd::UnifiedQueueReplace {
                slots, start_idx, ..
            } => Some((
                slots
                    .into_iter()
                    .map(|slot| slot.item.id().to_string())
                    .collect(),
                start_idx,
            )),
            _ => last,
        })
}

/// The item ids of the last `UnifiedQueueAppend` the owner received, and the
/// owner slot it enters ahead of.
fn last_append(
    command_rx: &std::sync::mpsc::Receiver<CtrlCmd>,
) -> Option<(Vec<String>, Option<u64>)> {
    command_rx
        .try_iter()
        .fold(None, |last, command| match command {
            CtrlCmd::UnifiedQueueAppend { items, before, .. } => Some((
                items.iter().map(|item| item.id().to_string()).collect(),
                before,
            )),
            _ => last,
        })
}

/// The album target the intents address.
fn album_target() -> MusicTarget {
    MusicTarget::Albums(vec![ALBUM_B.into()])
}

/// The owner slot an anchored enqueue enters ahead of, resolved by the drop
/// before the intent takes it (`gui-native-drag-and-drop` design D12).
const ANCHOR: u64 = 7;

#[test]
fn music_album_play_queues_the_items_the_old_entry_point_queues() {
    let _guard = crate::app::config::TestStateDirGuard::new();
    let old_http = MockHttp::new();
    old_http.respond(200, ALBUM_TRACKS);
    let (mut old, old_rx) = music_app(&old_http);
    old.play_music_albums_in_library(1, vec![album_row()], false);
    let old_queued = last_replacement(&old_rx);

    let new_http = MockHttp::new();
    new_http.respond(200, ALBUM_TRACKS);
    let (mut new, new_rx) = music_app(&new_http);
    new.play_music(&music_ref(MUSIC_B), album_target(), false);
    let new_queued = last_replacement(&new_rx);

    assert_eq!(
        old_queued,
        Some((vec!["trk-1".into(), "trk-2".into()], Some(0)))
    );
    assert_eq!(new_queued, old_queued);
}

#[test]
fn music_album_play_takes_the_route_the_old_entry_point_takes() {
    let _guard = crate::app::config::TestStateDirGuard::new();
    let _connect_guard = DAEMON_ROUTE_CONNECT_TEST_LOCK.lock().unwrap();
    *DAEMON_ROUTE_CONNECT_OVERRIDE.lock().unwrap() = Some(record_route_connect);

    let old_http = MockHttp::new();
    old_http.respond(200, ALBUM_TRACKS);
    let (mut old, _old_rx) = music_app(&old_http);
    old.library_routes
        .insert("music b".into(), "tcp://127.0.0.1:9200".into());
    old.play_music_albums_in_library(1, vec![album_row()], false);
    let old_route = connected_endpoints();

    CONNECTED_ENDPOINTS.lock().unwrap().clear();
    let new_http = MockHttp::new();
    new_http.respond(200, ALBUM_TRACKS);
    let (mut new, _new_rx) = music_app(&new_http);
    new.library_routes
        .insert("music b".into(), "tcp://127.0.0.1:9200".into());
    new.play_music(&music_ref(MUSIC_B), album_target(), false);
    let new_route = connected_endpoints();

    *DAEMON_ROUTE_CONNECT_OVERRIDE.lock().unwrap() = None;
    assert_eq!(old_route, vec!["tcp://127.0.0.1:9200".to_string()]);
    assert_eq!(new_route, old_route);
}

/// The endpoints the connect seam was asked for.
fn connected_endpoints() -> Vec<String> {
    CONNECTED_ENDPOINTS.lock().unwrap().clone()
}

/// Contract (design D2, D4): an artist-track play starts at the named track's
/// slot in the page's album sequence.
#[test]
fn music_artist_track_play_starts_at_the_targets_slot() {
    let _guard = crate::app::config::TestStateDirGuard::new();
    let (mut app, command_rx) = music_app(&MockHttp::new());
    app.seed_album_track_items_for_test(ALBUM_B, album_b_tracks());

    app.play_music(
        &music_ref(MUSIC_B),
        MusicTarget::ArtistTrack {
            album_ids: vec![ALBUM_B.into()],
            track_id: "trk-2".into(),
        },
        false,
    );

    assert_eq!(
        last_replacement(&command_rx),
        Some((vec!["trk-1".into(), "trk-2".into()], Some(1)))
    );
}

/// Contract (design D2, D4): an artist-track play skips an album the cache does
/// not hold and still plays; the uncached album adds nothing to the sequence.
#[test]
fn an_artist_track_play_skips_an_uncached_album_and_still_plays() {
    let _guard = crate::app::config::TestStateDirGuard::new();
    let (mut app, command_rx) = music_app(&MockHttp::new());
    app.seed_album_track_items_for_test("alb-ill", vec![audio_track("trk-1")]);
    app.seed_album_track_items_for_test("alb-check", vec![audio_track("trk-4")]);

    app.play_music(
        &music_ref(MUSIC_B),
        MusicTarget::ArtistTrack {
            album_ids: vec!["alb-ill".into(), "alb-paul".into(), "alb-check".into()],
            track_id: "trk-4".into(),
        },
        false,
    );

    assert_eq!(
        last_replacement(&command_rx),
        Some((vec!["trk-1".into(), "trk-4".into()], Some(1)))
    );
}

/// A playable Emby audio track with the given id.
fn audio_track(id: &str) -> EmbyItem {
    let mut track = make_item(id, "Audio");
    track.id = id.into();
    track.media_type = "Audio".into();
    track
}

#[test]
fn music_album_enqueue_appends_the_items_the_album_row_appends() {
    let _guard = crate::app::config::TestStateDirGuard::new();
    let old_http = MockHttp::new();
    old_http.respond(200, ALBUM_TRACKS);
    let (mut old, old_rx) = music_app(&old_http);
    old.enqueue_lib_item(1, album_row(), None);
    let old_appended = last_append(&old_rx);

    let new_http = MockHttp::new();
    new_http.respond(200, ALBUM_TRACKS);
    let (mut new, new_rx) = music_app(&new_http);
    new.enqueue_music(&music_ref(MUSIC_B), album_target(), false, None);
    let new_appended = last_append(&new_rx);

    assert_eq!(
        old_appended,
        Some((vec!["trk-1".into(), "trk-2".into()], None))
    );
    assert_eq!(new_appended, old_appended);
}

/// The Emby arm hands `App::enqueue_music`'s anchor to its append.
#[test]
fn the_emby_music_enqueue_appends_before_the_anchor() {
    let _guard = crate::app::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    http.respond(200, ALBUM_TRACKS);
    let (mut app, command_rx) = music_app(&http);

    app.enqueue_music(&music_ref(MUSIC_B), album_target(), false, Some(ANCHOR));

    assert_eq!(
        last_append(&command_rx),
        Some((vec!["trk-1".into(), "trk-2".into()], Some(ANCHOR)))
    );
}

#[test]
fn a_stale_music_library_ref_plays_nothing() {
    let _guard = crate::app::config::TestStateDirGuard::new();
    let http = MockHttp::new();
    http.respond(200, ALBUM_TRACKS);
    let (mut app, command_rx) = music_app(&http);

    app.play_music(&music_ref("lib-gone"), album_target(), false);

    assert_eq!(last_replacement(&command_rx), None);
    assert!(
        http.requests().is_empty(),
        "a stale ref fetches nothing: {:?}",
        http.requests()
    );
}

/// The album target the track-row intents address: the named track of `ALBUM_B`.
fn album_track_target(track_id: &str) -> MusicTarget {
    MusicTarget::AlbumTrack {
        album_id: ALBUM_B.into(),
        track_id: track_id.into(),
    }
}

/// The two playable cached tracks of `ALBUM_B`, in album order.
fn album_b_tracks() -> Vec<EmbyItem> {
    ["trk-1", "trk-2"].into_iter().map(audio_track).collect()
}

/// Contract (design D2, D8): an Emby album-track play follows the autoload
/// setting. With autoload on it plays the album from the named track; with it
/// off it plays the named track alone.
#[rstest::rstest]
#[case::autoload_on(true, vec!["trk-1".into(), "trk-2".into()], Some(1))]
#[case::autoload_off(false, vec!["trk-2".into()], Some(0))]
fn an_emby_album_track_play_follows_autoload(
    #[case] autoload: bool,
    #[case] expected_ids: Vec<String>,
    #[case] expected_start: Option<usize>,
) {
    let _guard = crate::app::config::TestStateDirGuard::new();
    let (mut app, command_rx) = music_app(&MockHttp::new());
    app.config.lock().unwrap().autoload = autoload;
    app.seed_album_track_items_for_test(ALBUM_B, album_b_tracks());

    app.play_music(&music_ref(MUSIC_B), album_track_target("trk-2"), false);

    assert_eq!(
        last_replacement(&command_rx),
        Some((expected_ids, expected_start))
    );
}

/// Contract (design D2, D8): an Emby album-track enqueue appends the album from
/// the named track on, so the tracks before it are not appended.
#[test]
fn an_emby_album_track_enqueue_appends_from_the_track() {
    let _guard = crate::app::config::TestStateDirGuard::new();
    let (mut app, command_rx) = music_app(&MockHttp::new());
    app.config.lock().unwrap().autoload = true;
    app.seed_album_track_items_for_test(ALBUM_B, album_b_tracks());

    app.enqueue_music(
        &music_ref(MUSIC_B),
        album_track_target("trk-2"),
        false,
        None,
    );

    assert_eq!(last_append(&command_rx), Some((vec!["trk-2".into()], None)));
}
