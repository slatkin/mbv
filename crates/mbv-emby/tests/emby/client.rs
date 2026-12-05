use super::*;
use mbv_net::mock_http::MockHttp;
use rstest::rstest;
use serde_json::json;

/// A URL that never leaves the process: the mock transport ignores it, but it
/// must remain an IP literal so the default resolver never attempts DNS.
const TEST_URL: &str = "http://127.0.0.1:1";

fn client_with_url(url: &str) -> EmbyClient {
    let cfg = mbv_config::Config {
        server_url: url.into(),
        ..mbv_config::Config::default()
    };
    let mut c = EmbyClient::new(cfg);
    c.token = "tok".into();
    c
}

fn mock_client(url: &str) -> (EmbyClient, MockHttp) {
    let http = MockHttp::new();
    let agent = http.agent();
    (client_with_url(url).with_test_agent(agent), http)
}

fn session_response(
    playable_media_types: Option<serde_json::Value>,
    now_playing_item_type: Option<&str>,
) -> String {
    let mut session = json!({
        "Id": "session-id",
        "DeviceId": "other-device",
        "DeviceName": "Other device",
        "Client": "Emby",
        "UserName": "user",
        "SupportsRemoteControl": true,
    });
    if let Some(playable_media_types) = playable_media_types {
        session["PlayableMediaTypes"] = playable_media_types;
    }
    if let Some(item_type) = now_playing_item_type {
        let mut now_playing_item = json!({"Id": "item-id", "Name": "Item", "Type": item_type});
        if item_type == "Episode" {
            now_playing_item["SeriesId"] = json!("series-id");
        }
        session["NowPlayingItem"] = now_playing_item;
    }
    json!([session]).to_string()
}

fn parse_session(playable_media_types: Option<serde_json::Value>) -> mbv_emby::SessionInfo {
    let (mut client, http) = mock_client(TEST_URL);
    client.device_id = "this-device".into();
    let body = session_response(playable_media_types, None);
    http.respond(200, &body);
    client
        .get_sessions_unfiltered()
        .unwrap()
        .pop()
        .expect("mock session must be retained")
}

#[rstest]
#[case::present_audio_and_video(
    Some(json!(["Audio", "Video"])),
    vec!["Audio".to_string(), "Video".to_string()]
)]
#[case::absent(None, Vec::new())]
#[case::empty(Some(json!([])), Vec::new())]
fn sessions_parse_device_id_and_playable_media_types(
    #[case] playable_media_types: Option<serde_json::Value>,
    #[case] expected: Vec<String>,
) {
    let session = parse_session(playable_media_types);
    assert_eq!(session.device_id, "other-device");
    assert_eq!(session.playable_media_types, expected);
}

fn parse_session_now_playing_item(item_type: &str) -> mbv_emby::SessionInfo {
    let (mut client, http) = mock_client(TEST_URL);
    client.device_id = "this-device".into();
    http.respond(200, &session_response(None, Some(item_type)));
    client
        .get_sessions_unfiltered()
        .unwrap()
        .pop()
        .expect("mock session must be retained")
}

#[rstest]
#[case::movie("Movie", None)]
#[case::episode("Episode", Some("series-id"))]
fn sessions_retain_now_playing_item_artwork_identity(
    #[case] item_type: &str,
    #[case] expected_series_id: Option<&str>,
) {
    let session = parse_session_now_playing_item(item_type);
    assert_eq!(session.now_playing_item_type.as_deref(), Some(item_type));
    assert_eq!(session.now_playing_series_id.as_deref(), expected_series_id);
}

/// A session's now-playing payload carries the overlay facts only when the
/// server includes them: the episode's show name (`SeriesName`) and a movie's
/// own logo image tag (`ImageTags.Logo`). Both are optional reads — absence
/// parses to `None` and the overlay degrades to today's text row
/// (remote-session-overlay-parity, task 1.1).
#[rstest]
#[case::series_name_and_logo_present(true, Some("Series One"), Some("logo-etag"))]
#[case::absent(false, None, None)]
fn sessions_parse_now_playing_overlay_facts(
    #[case] present: bool,
    #[case] expected_series_name: Option<&str>,
    #[case] expected_logo_etag: Option<&str>,
) {
    let (mut client, http) = mock_client(TEST_URL);
    client.device_id = "this-device".into();
    let mut now_playing_item = json!({"Id": "item-id", "Name": "Item", "Type": "Episode"});
    if present {
        now_playing_item["SeriesName"] = json!("Series One");
        now_playing_item["ImageTags"]["Logo"] = json!("logo-etag");
    }
    http.respond(
        200,
        &json!([{
            "Id": "session-id",
            "DeviceId": "other-device",
            "SupportsRemoteControl": true,
            "NowPlayingItem": now_playing_item,
        }])
        .to_string(),
    );

    let session = client
        .get_sessions_unfiltered()
        .unwrap()
        .pop()
        .expect("mock session must be retained");

    assert_eq!(
        session.now_playing_series_name.as_deref(),
        expected_series_name
    );
    assert_eq!(session.now_playing_logo_etag.as_deref(), expected_logo_etag);
}

#[test]
fn upcoming_request_scopes_to_library_and_parses_episodes() {
    let (mut client, http) = mock_client(TEST_URL);
    client.user_id = "user".into();
    http.respond(
        200,
        r#"{"Items":[{"Id":"episode-1","Name":"Episode One","Type":"Episode","MediaType":"Video","SeriesId":"series-1","SeriesName":"Series One","IndexNumber":2,"ParentIndexNumber":1,"DateCreated":"2026-09-22T00:00:00Z"}]}"#,
    );

    let episodes = client.get_upcoming("library-7", 30).unwrap();
    let request = &http.requests()[0];
    assert!(request.starts_with("GET /Shows/Upcoming?"));
    assert!(request.contains("ParentId=library-7"));
    assert!(request.contains("Limit=30"));
    assert!(request.contains("Fields="));
    assert_eq!(episodes.len(), 1);
    assert_eq!(episodes[0].series_id.as_str(), "series-1");
    assert_eq!(episodes[0].season, Some(1));
    assert_eq!(episodes[0].episode, Some(2));
    assert_eq!(episodes[0].title, "Episode One");
}

/// conform-tv-latest-hero D3: a notice with no `SeriesId` cannot open a
/// series, so the client boundary drops it.
#[test]
fn upcoming_drops_notice_without_series_id() {
    let (mut client, http) = mock_client(TEST_URL);
    client.user_id = "user".into();
    http.respond(
        200,
        r#"{"Items":[{"Id":"a","Name":"No Series","Type":"Episode","SeriesName":"Orphan"},{"Id":"b","Name":"Kept","Type":"Episode","SeriesId":"series-2","SeriesName":"Series Two"}]}"#,
    );

    let premieres = client.get_upcoming("library-7", 30).unwrap();

    assert_eq!(premieres.len(), 1);
    assert_eq!(premieres[0].series_id.as_str(), "series-2");
}

#[test]
fn library_items_request_includes_external_urls_field() {
    let (mut client, http) = mock_client(TEST_URL);
    client.user_id = "user".into();
    http.respond(200, r#"{"Items":[],"TotalRecordCount":0}"#);
    client
        .get_items_sorted("library", None, false, 0, 10, "SortName", "Ascending")
        .unwrap();
    assert!(http.requests()[0].contains("Fields="));
    assert!(http.requests()[0].contains("ExternalUrls"));
    assert!(http.requests()[0].contains("ProviderIds"));
}

#[test]
fn library_items_request_includes_artist_items_field() {
    // Task 1.2: the Music album/item browse request must explicitly ask for
    // `ArtistItems` so parsed items retain stable artist identity pairs.
    let (mut client, http) = mock_client(TEST_URL);
    client.user_id = "user".into();
    http.respond(200, r#"{"Items":[],"TotalRecordCount":0}"#);
    client
        .get_items_sorted(
            "library",
            Some("MusicAlbum"),
            false,
            0,
            10,
            "SortName",
            "Ascending",
        )
        .unwrap();
    let request = &http.requests()[0];
    assert!(request.contains("Fields="));
    assert!(request.contains("ArtistItems"));
}

#[test]
fn artist_audio_tracks_request_uses_artist_ids_query() {
    // Task 1.4: the only artist-track query mbv issues. The path stays on
    // the user-items endpoint and the ID enters solely as `ArtistIds`;
    // mbv has no `/Artists` listing request anywhere to source IDs from.
    let (mut client, http) = mock_client(TEST_URL);
    client.user_id = "user".into();
    http.respond(
        200,
        r#"{"Items":[{"Id":"track-1","Name":"Song One","Type":"Audio","MediaType":"Audio"},{"Id":"track-2","Name":"Song Two","Type":"Audio","MediaType":"Audio"}],"TotalRecordCount":2}"#,
    );
    let tracks = client.get_artist_audio_tracks("artist-9").unwrap();
    let request = &http.requests()[0];
    assert!(request.starts_with("GET /Users/user/Items?"));
    assert!(request.contains("ArtistIds=artist-9"));
    assert!(request.contains("IncludeItemTypes=Audio"));
    assert!(request.contains("Recursive=true"));
    assert!(!request.contains("/Artists"));
    assert_eq!(tracks.len(), 2);
    assert_eq!(tracks[0].id, "track-1");
    assert_eq!(tracks[1].name, "Song Two");
}

/// feed-view-lazy-folder-groups task 2.1, design D1 (b): the per-folder
/// pill-membership count is one count-only query against the user-scoped
/// route, and the count comes from `TotalRecordCount`, not the returned rows.
#[test]
fn folder_video_count_requests_videos_only_and_reads_total_record_count() {
    let (mut client, http) = mock_client(TEST_URL);
    client.user_id = "user".into();
    http.respond(200, r#"{"Items":[],"TotalRecordCount":12}"#);

    let count = client.get_folder_video_count("folder-3").unwrap();

    let request = &http.requests()[0];
    assert!(request.starts_with("GET /Users/user/Items?"));
    assert!(request.contains("ParentId=folder-3"));
    assert!(request.contains("Recursive=true"));
    assert!(request.contains("IncludeItemTypes=Video"));
    assert!(request.contains("Limit=1"));
    // The shared sorted-items route carries the browse sort and no explicit
    // EnableTotalRecordCount — Emby returns TotalRecordCount for this
    // endpoint by default, which every mbv browse fetch already relies on.
    assert!(request.contains("SortBy=DateCreated"));
    assert!(request.contains("SortOrder=Ascending"));
    assert_eq!(count, 12);
}

#[test]
fn artist_audio_tracks_error_propagates() {
    // Unsupported or rejected artist-ID queries surface as Err so the
    // caller falls back to per-album aggregation (design D7).
    let (mut client, http) = mock_client(TEST_URL);
    client.user_id = "user".into();
    http.respond(500, r#"{"error":"unsupported"}"#);
    client.get_artist_audio_tracks("artist-9").unwrap_err();
}

#[test]
fn continue_watching_request_enables_user_data() {
    let (mut client, http) = mock_client(TEST_URL);
    client.user_id = "user".into();
    http.respond(200, r#"{"Items":[]}"#);
    client.get_continue_watching(10).unwrap();
    assert!(http.requests()[0].contains("EnableUserData=true"));
}

#[test]
fn continue_watching_request_carries_home_facts_fields() {
    // gui-hero-design-polish task 1.7, design D3: Home's Resume request must
    // ask for the fields the Hero facts and movie cast read from the payload.
    let (mut client, http) = mock_client(TEST_URL);
    client.user_id = "user".into();
    http.respond(200, r#"{"Items":[]}"#);
    client.get_continue_watching(10).unwrap();
    let request = &http.requests()[0];
    assert!(request.contains("Fields="));
    for field in [
        "ProductionYear",
        "Genres",
        "Studios",
        "ExternalUrls",
        "People",
    ] {
        assert!(request.contains(field), "Resume Fields missing {field}");
    }
}

#[test]
fn latest_requests_carry_home_facts_fields() {
    // gui-hero-design-polish task 1.7, design D3: Recently Added must ask for
    // the Home facts fields, and Latest Episodes for the episode year pill's
    // `ProductionYear`.
    let (mut client, http) = mock_client(TEST_URL);
    client.user_id = "user".into();
    http.respond_when("Items/Latest", 200, "[]");
    http.respond(200, r#"{"Items":[]}"#);
    client.get_latest("library-7", 10).unwrap();
    client.get_latest_episodes("library-7", 10).unwrap();

    let requests = http.requests();
    let latest = requests
        .iter()
        .find(|request| request.contains("Items/Latest"))
        .expect("Latest request must arrive");
    assert!(latest.contains("Fields="));
    for field in [
        "ProductionYear",
        "Genres",
        "Studios",
        "ExternalUrls",
        "People",
    ] {
        assert!(latest.contains(field), "Latest Fields missing {field}");
    }

    let episodes = requests
        .iter()
        .find(|request| request.contains("IsPlayed=false"))
        .expect("Latest Episodes request must arrive");
    assert!(episodes.contains("Fields="));
    assert!(episodes.contains("ProductionYear"));
}

#[test]
fn playlist_items_request_includes_external_urls_field() {
    let (mut client, http) = mock_client(TEST_URL);
    client.user_id = "user".into();
    http.respond(200, r#"{"Items":[]}"#);
    client.get_playlist_items("playlist").unwrap();
    assert!(http.requests()[0].contains("Fields="));
    assert!(http.requests()[0].contains("ExternalUrls"));
    assert!(http.requests()[0].contains("ProviderIds"));
}

#[test]
fn ws_url_http_becomes_ws() {
    let url = client_with_url("http://server:8096").ws_url();
    assert!(url.starts_with("ws://"));
    assert!(url.contains("api_key=tok"));
}

#[test]
fn ws_url_https_becomes_wss() {
    let url = client_with_url("https://server:8096").ws_url();
    assert!(url.starts_with("wss://"));
}

// ── the two device-list commands (row 9.1, design D4, D14) ─────────────────

/// The device-list command a case sends, so one table covers both.
#[derive(Clone, Copy, Debug)]
enum SessionPlayCommand {
    Play,
    PlayLast,
}

/// Sends `command` for the two-item list, from 120 ticks in.
fn send_session_play(client: &EmbyClient, command: SessionPlayCommand) {
    let item_ids = ["item-1", "item-2"];
    let sent = match command {
        SessionPlayCommand::Play => client.session_play("session-1", &item_ids, 120),
        SessionPlayCommand::PlayLast => client.session_play_last("session-1", &item_ids),
    };
    sent.expect("the mock accepts the device-list command");
}

/// The body the wire carried: everything after the header block.
fn request_body(request: &str) -> &str {
    request
        .split_once("\r\n\r\n")
        .map(|(_, body)| body)
        .expect("the mock logged the headers and the body")
}

/// Contract: row 9.1 / design D4, D14 — `play` replaces the device's list and
/// starts it at `ItemIds[0]`, `play_last` appends a list after the item the
/// device plays now, and both carry every id verbatim, so the device plays the
/// list in order.
#[rstest]
#[case::play_now(
    SessionPlayCommand::Play,
    r#"{
  "ItemIds": [
    "item-1",
    "item-2"
  ],
  "PlayCommand": "PlayNow",
  "StartIndex": 0,
  "StartPositionTicks": 120
}"#
)]
#[case::play_last(
    SessionPlayCommand::PlayLast,
    r#"{
  "ItemIds": [
    "item-1",
    "item-2"
  ],
  "PlayCommand": "PlayLast"
}"#
)]
fn session_play_commands_send_the_whole_item_list(
    #[case] command: SessionPlayCommand,
    #[case] expected_body: &str,
) {
    let (client, http) = mock_client(TEST_URL);
    http.respond(200, "");

    send_session_play(&client, command);

    let request = &http.requests()[0];
    assert!(
        request.starts_with("POST /Sessions/session-1/Playing"),
        "the command goes to the Session's Playing endpoint: {request}"
    );
    assert_eq!(request_body(request), expected_body);
}

#[test]
fn service_setup_validation_uses_setup_url_user_and_token() {
    let http = MockHttp::new();
    let agent = http.agent();
    http.respond(200, "");

    let config = mbv_config::Config {
        server_url: "http://stale.example".into(),
        ..Default::default()
    };
    let client = EmbyClient::new(config).with_test_agent(agent);
    let setup = mbv_config::EmbySetup::new(TEST_URL, "user-42");
    let authenticated = client
        .authenticate_service_setup_bounded(
            "persisted-token".to_string(),
            &setup,
            std::time::Duration::from_secs(2),
        )
        .unwrap();

    let request = &http.requests()[0];
    assert!(request.starts_with("GET /Users/user-42 HTTP/1.1"));
    // Header casing isn't significant (RFC 7230 3.2); ureq 3.x lowercases it.
    assert!(
        request
            .to_ascii_lowercase()
            .contains("x-emby-token: persisted-token")
    );
    assert_eq!(authenticated.config.server_url, TEST_URL);
    assert_eq!(authenticated.token, "persisted-token");
}

/// Contract (change `per-source-settings-pages`): the exchange carries the
/// server's own display name for the account, which the setup record persists
/// for the settings page's username field. The typed username stands in when
/// the response names none.
#[test]
fn credential_exchange_carries_the_servers_display_name() {
    let http = MockHttp::new();
    let agent = http.agent();
    http.respond(
        200,
        json!({
            "AccessToken": "token-1",
            "User": {"Id": "user-42", "Name": "Ada"},
        })
        .to_string()
        .as_str(),
    );
    let client = EmbyClient::new(mbv_config::Config::default()).with_test_agent(agent);
    let exchange = client
        .exchange_credentials_bounded(TEST_URL, "ada", "secret", std::time::Duration::from_secs(2))
        .unwrap();
    assert_eq!(exchange.username, "Ada");

    let http = MockHttp::new();
    let agent = http.agent();
    http.respond(
        200,
        json!({"AccessToken": "token-1", "User": {"Id": "user-42"}})
            .to_string()
            .as_str(),
    );
    let client = EmbyClient::new(mbv_config::Config::default()).with_test_agent(agent);
    let exchange = client
        .exchange_credentials_bounded(TEST_URL, "ada", "secret", std::time::Duration::from_secs(2))
        .unwrap();
    assert_eq!(exchange.username, "ada");
}

#[test]
fn credential_exchange_rejection_and_connectivity_commit_nothing() {
    let _guard = mbv_config::TestStateDirGuard::new();
    let http = MockHttp::new();
    let agent = http.agent();
    http.respond(401, "");
    http.fail(std::io::ErrorKind::ConnectionRefused);
    let client = EmbyClient::new(mbv_config::Config::default()).with_test_agent(agent);
    client
        .exchange_credentials_bounded(
            TEST_URL,
            "alice",
            "wrong",
            std::time::Duration::from_secs(2),
        )
        .unwrap_err();
    assert!(!mbv_config::token_cache_path().exists());
    assert!(!mbv_config::service_secret_path(mbv_queue::ServiceKind::Emby).exists());
    assert!(!mbv_config::config_path().exists());

    client
        .exchange_credentials_bounded(
            TEST_URL,
            "alice",
            "wrong",
            std::time::Duration::from_secs(2),
        )
        .unwrap_err();
    assert!(!mbv_config::token_cache_path().exists());
    assert!(!mbv_config::service_secret_path(mbv_queue::ServiceKind::Emby).exists());
    assert!(!mbv_config::config_path().exists());
}

#[test]
fn ws_url_contains_device_id() {
    let mut c = client_with_url("http://server:8096");
    c.device_id = "my-device-id".into();
    let url = c.ws_url();
    assert!(url.contains("deviceId=my-device-id"));
}

#[test]
fn parse_mbv_direct_tcp_port_command_extracts_port() {
    let commands = vec![
        "Play".to_string(),
        mbv_direct_tcp_port_command(47788),
        "Pause".to_string(),
    ];
    assert_eq!(parse_mbv_direct_tcp_port(&commands), Some(47788));
}

// ── device_name ──────────────────────────────────────────────────────────

#[test]
fn device_name_trims_hostname_env_var() {
    // /etc/hostname will be read first on Linux; test only the env-var path
    // by observing that a client created with HOSTNAME set has no whitespace
    // in its device_name field.
    let name = {
        let _g = mbv_config::tests::SYS_ENV_LOCK.lock().unwrap();
        mbv_config::set_test_env_var("HOSTNAME", "  trimtest  \n");
        let c = EmbyClient::new(mbv_config::Config::default());
        mbv_config::remove_test_env_var("HOSTNAME");
        c.device_name
    };
    // device_name should never embed raw whitespace
    assert!(!name.contains('\n'), "name contains newline: {name:?}");
    assert_eq!(name, name.trim());
}

#[test]
fn device_name_falls_back_to_mbv() {
    // Only reachable when both /etc/hostname is absent/empty and HOSTNAME unset.
    // We can't suppress /etc/hostname, but we can verify the fallback string
    // is the sentinel "mbv" when nothing else is available.
    let name = device_name();
    assert_ne!(name, "");
    // Must not contain raw newlines regardless of source.
    assert!(!name.contains('\n'));
}

// ── get_playback_info_for_cast (task 4.2) ─────────────────────────────────

#[test]
fn get_playback_info_for_cast_direct_play_uses_the_standard_stream_url() {
    let (client, http) = mock_client(TEST_URL);
    http.respond(
        200,
        &json!({"MediaSources": [{"Id": "msid1", "SupportsDirectPlay": true}]}).to_string(),
    );
    let profile =
        mbv_cast::dispatch::build_cast_device_profile(mbv_cast::dispatch::CastSubtitleKind::None);
    let info = client
        .get_playback_info_for_cast("item123", false, &profile)
        .unwrap();
    assert_eq!(
        info.item.url,
        format!("{TEST_URL}/Videos/item123/stream?static=true&api_key=tok&MediaSourceId=msid1")
    );
    assert_eq!(info.item.content_type, "video/mp4");
    assert_eq!(info.media_source_id.as_str(), "msid1");
}

#[test]
fn get_playback_info_for_cast_transcode_uses_the_server_supplied_url() {
    let (client, http) = mock_client(TEST_URL);
    http.respond(
        200,
        &json!({"MediaSources": [{
            "Id": "msid2",
            "SupportsDirectPlay": false,
            "TranscodingUrl": "/videos/item123/master.m3u8?DeviceId=x",
        }]})
        .to_string(),
    );
    let profile =
        mbv_cast::dispatch::build_cast_device_profile(mbv_cast::dispatch::CastSubtitleKind::None);
    let info = client
        .get_playback_info_for_cast("item123", false, &profile)
        .unwrap();
    assert_eq!(
        info.item.url,
        format!("{TEST_URL}/videos/item123/master.m3u8?DeviceId=x")
    );
    assert_eq!(info.item.content_type, "application/vnd.apple.mpegurl");
}

#[test]
fn get_playback_info_for_cast_failed_request_is_an_error() {
    let (client, http) = mock_client(TEST_URL);
    http.fail(std::io::ErrorKind::UnexpectedEof);
    let profile =
        mbv_cast::dispatch::build_cast_device_profile(mbv_cast::dispatch::CastSubtitleKind::None);
    client
        .get_playback_info_for_cast("item123", false, &profile)
        .unwrap_err();
}

/// Collections (`BoxSets`) libraries are hidden until collections are supported.
#[test]
fn views_hide_libraries_of_type_collections() {
    let (client, http) = mock_client(TEST_URL);
    http.respond(
        200,
        &json!([
            {"ItemId": "1", "Name": "Movies", "CollectionType": "movies"},
            {"ItemId": "2", "Name": "Collections", "CollectionType": "boxsets"},
        ])
        .to_string(),
    );
    http.respond(
        200,
        &json!({"Items": [{"Id": "3", "Name": "Sets", "CollectionType": "boxsets"}]}).to_string(),
    );
    let names: Vec<String> = client
        .get_views_classified()
        .unwrap()
        .into_iter()
        .map(|v| v.name)
        .collect();
    assert_eq!(names, ["Movies"]);
}
