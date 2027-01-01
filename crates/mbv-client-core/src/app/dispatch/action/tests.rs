use super::*;
use crate::app::PlayOrigin;
use crate::app::inbox::LinkId;
use crate::app::tests::{make_app_stub, make_remote_app_stub};
use crate::app::{LibEvent, PlaylistEvent};
use mbv_ui_msg::{Key, KeyModifiers};

fn key(code: Key) -> KeyChord {
    KeyChord::from_key(mbv_ui_msg::KeyEvent::new(code, KeyModifiers::NONE))
}

fn key_ctrl(code: Key) -> KeyChord {
    KeyChord::from_key(mbv_ui_msg::KeyEvent::new(code, KeyModifiers::CONTROL))
}
/// Focus switches keep the queue card checkpoint: the checkpoint is the
/// measured image geometry and focus does not change the artwork, so a
/// switch must not re-reserve the fallback rectangle for a frame (that
/// made the now-playing panel visibly grow then shrink between image and
/// seekbar).
#[test]
fn focus_panel_keeps_the_card_checkpoint() {
    let mut app = make_app_stub();
    app.images.record_card_size(17, 34);
    app.dispatch(&AppCommand::Panel(PanelIntent::FocusPanel(
        mbv_ui_model::settings::PanelFocus::Library,
    )));
    assert_eq!(app.images.last_card_size(), (17, 34));
    app.dispatch(&AppCommand::Panel(PanelIntent::FocusPanel(
        mbv_ui_model::settings::PanelFocus::Queue,
    )));
    assert_eq!(app.images.last_card_size(), (17, 34));
}

#[test]
fn o_opens_an_idle_feed_link_only_when_available() {
    let o = key(Key::Char('o'));
    let context =
        |player_active, playback_panel_present_idle, link_available| IdleFeedLinkContext {
            player_active,
            playback_panel_present_idle,
            link_available,
        };
    assert_eq!(
        idle_feed_command_for_key(o, &context(false, false, true)),
        Some(VisualIntent::OpenIdleFeedLink.into())
    );
    assert_eq!(
        idle_feed_command_for_key(o, &context(true, false, true)),
        None
    );
    assert_eq!(
        idle_feed_command_for_key(o, &context(false, false, false)),
        None
    );
    assert_eq!(
        idle_feed_command_for_key(o, &context(false, true, true)),
        None
    );
    assert_eq!(
        idle_feed_command_for_key(key_ctrl(Key::Char('o')), &context(false, false, true)),
        None
    );
}

// ── dispatch: state-mutating variants ────────────────────────────────────

// `MBV_SYSTEM` is a process-global env var, so tests that touch it must
// not run concurrently with other env-mutating tests. Reuse config.rs's
// `SYS_ENV_LOCK` rather than defining a second, independent mutex here.
use crate::app::config::tests::SYS_ENV_LOCK as ENV_LOCK;

/// RAII guard that points state-dir lookups at a fresh tempdir and
/// cleans up on drop -- including on panic.
struct XdgStateHomeGuard {
    dir: std::path::PathBuf,
    _state_dir: crate::app::config::TestStateDirGuard,
}

impl XdgStateHomeGuard {
    fn new() -> Self {
        let dir = tempfile_dir();
        mbv_config::remove_test_env_var("MBV_SYSTEM");
        let state_dir = crate::app::config::TestStateDirGuard::new_at(dir.join("mbv"));
        Self {
            dir,
            _state_dir: state_dir,
        }
    }
}

impl Drop for XdgStateHomeGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn dispatch_toggle_mute_flips_state_and_persists() {
    let _g = ENV_LOCK.lock().unwrap();
    let _xdg = XdgStateHomeGuard::new();

    let mut app = make_app_stub();
    assert!(!app.mute_on);
    app.dispatch(&AppCommand::Playback(PlaybackIntent::ToggleMute));
    assert!(app.mute_on);

    let prefs_path = crate::app::config::prefs_path();
    let saved = std::fs::read_to_string(&prefs_path).expect("prefs written");
    let v: serde_json::Value = serde_json::from_str(&saved).unwrap();
    assert_eq!(v["mute_on"], serde_json::json!(true));

    app.dispatch(&AppCommand::Playback(PlaybackIntent::ToggleMute));
    assert!(!app.mute_on);
}

// ── dispatch: QueuePlayCursor (issue #134) ───────────────────────────────
// Shared by the queue tab's `Enter` key and a double-click on a queue row
// (`handle_mouse`); see the `Command::QueuePlayCursor` doc comment.

use crate::app::tests::make_items;
use mbv_emby_model::test_support::make_item;

#[test]
fn play_item_on_disconnected_remote_shows_connection_lost_not_requesting() {
    let mut app = make_remote_app_stub(make_items(1), make_items(1));
    app.player.remote().set_disconnected_for_test(true);

    app.play_item(make_item("Track", "Audio"), PlayOrigin::NavContext);

    assert_eq!(
        app.newest_toast_text(),
        crate::app::dispatch::actions::CONNECTION_LOST_MESSAGE
    );
    assert!(!app.newest_toast_text().contains("Requesting playback"));
    assert_eq!(app.newest_toast_severity(), ToastSeverity::Warning);
}

#[test]
fn remote_app_without_service_setup_opens_services_settings() {
    let _guard = crate::app::config::TestStateDirGuard::new();
    let (remote, _) = mbv_remote_player::RemotePlayer::stub(Vec::new(), 0);
    let app = crate::app::App::new_remote_optional_with_config(
        None,
        remote,
        LinkId::fresh(),
        crate::app::inbox::AppInbox::new(),
        &mbv_remote_player::DaemonEndpoint::Tcp("127.0.0.1:0".parse().unwrap()),
        crate::app::config::Config::default(),
        mbv_images::ImageDecode::Pixels,
        crate::app::state::client_capabilities::ClientCapabilities::empty(),
    );

    assert_eq!(
        app.settings_destination,
        mbv_ui_model::settings::SettingsDestination::Services
    );
}

// Same unique-tempdir convention as `crates/mbv-emby/src/types_parsing.rs`'s test-only `make_temp_data_dir`
// (uuid-suffixed, under the OS tempdir).
fn tempfile_dir() -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("mbv-test-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn playlists_load_error_preserves_existing_list_and_flashes() {
    // Regression: a failed playlist-list fetch used to replace the
    // existing list with an empty vec via `unwrap_or_default()`, making
    // the UI show "No playlists found". Now the error event clears
    // loading without touching the list.
    let mut app = make_app_stub();
    app.playlists = vec![make_item("Existing", "Playlist")];
    app.playlists_loading = true;

    app.handle_lib_event(
        LibEvent::Playlist(PlaylistEvent::ListLoadError(
            "connection refused".to_string(),
        )),
        None,
    );

    assert!(!app.playlists_loading);
    assert_eq!(app.playlists.len(), 1);
    assert_eq!(app.playlists[0].name, "Existing");
    assert!(
        app.newest_toast_text().contains("connection refused"),
        "status was: {:?}",
        app.newest_toast_text()
    );
}

#[test]
fn playlist_items_load_error_preserves_existing_items_and_flashes() {
    // Regression: a failed playlist-items fetch used to replace the
    // open playlist's items with an empty vec, rendering "Playlist is
    // empty". Now the error event clears loading without touching items.
    let mut app = make_app_stub();
    app.playlists_open = Some(make_item("My Playlist", "Playlist"));
    app.playlists_open_items = vec![make_item("Track 1", "Audio")];
    app.playlists_open_loading = true;

    app.handle_lib_event(
        LibEvent::Playlist(PlaylistEvent::ItemsLoadError {
            playlist_id: "id".to_string(),
            error: "timeout".to_string(),
        }),
        None,
    );

    assert!(!app.playlists_open_loading);
    assert_eq!(app.playlists_open_items.len(), 1);
    assert_eq!(app.playlists_open_items[0].name, "Track 1");
    assert!(app.newest_toast_text().contains("timeout"));
}
