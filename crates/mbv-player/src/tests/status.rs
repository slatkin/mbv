use super::*;
use rstest::rstest;

fn make_status(current_idx: usize, queue_len: usize, active: bool, paused: bool) -> PlayerStatus {
    PlayerStatus {
        paused,
        current_idx,
        queue_len,
        active,
        ..Default::default()
    }
}

#[rstest]
#[case::next_idx_advances_when_room(1, 3, true, Some(2))]
#[case::next_idx_none_at_end_of_queue(2, 3, true, None)]
#[case::next_idx_none_when_inactive(0, 3, false, None)]
fn next_idx_cases(
    #[case] current_idx: usize,
    #[case] queue_len: usize,
    #[case] active: bool,
    #[case] expected: Option<usize>,
) {
    let status = make_status(current_idx, queue_len, active, false);
    assert_eq!(status.next_idx(), expected);
}

#[test]
fn current_item_metadata_stores_art_item_id_never_a_token_url() {
    // Regression coverage for #158: `set_current_item_metadata` no longer
    // takes a server URL or token at all (it can't reconstruct an Emby
    // image URL that would embed `token` as a query-string api_key and
    // leak it onto the session D-Bus via mpris:artUrl). mbv-core has no
    // access to the on-disk image cache, so it only records the raw item
    // id. The MPRIS art answer does not read it: the publisher's `art`
    // closure resolves the active `QueueItem` through the owner's art
    // resolver (`mbv_owner::art_resolver`).
    let mut item = make_media_item("track-1");
    item.artist = "Artist".to_string();
    item.album = "Album".to_string();

    let mut status = PlayerStatus::default();
    status.set_current_item_metadata(&item);

    assert_eq!(status.title, item.display_name());
    assert_eq!(status.artist, "Artist");
    assert_eq!(status.album, "Album");
    assert_eq!(status.art_item_id, "track-1");
    // Episode (the default make_media_item item_type) isn't grouped by
    // album, so no album-cache key is recorded.
    assert_eq!(status.art_album_id, "");
}

#[test]
fn current_item_metadata_uses_album_id_for_grouped_audio_tracks() {
    let mut item = make_media_item("track-1");
    item.item_type = "Audio".to_string();
    item.album_id = "album-9".to_string();

    let mut status = PlayerStatus::default();
    status.set_current_item_metadata(&item);

    assert_eq!(status.art_item_id, "track-1");
    assert_eq!(status.art_album_id, "album-9");
}

#[test]
fn clear_current_item_metadata_clears_art_fields() {
    let mut item = make_media_item("track-1");
    item.item_type = "Audio".to_string();
    item.album_id = "album-9".to_string();

    let mut status = PlayerStatus::default();
    status.set_current_item_metadata(&item);
    status.clear_current_item_metadata();

    assert_eq!(status.art_item_id, "");
    assert_eq!(status.art_album_id, "");
}

#[rstest]
#[case::previous_idx_none_at_start(0, 3, true, None)]
#[case::previous_idx_steps_back(2, 3, true, Some(1))]
#[case::previous_idx_none_when_inactive(2, 3, false, None)]
fn previous_idx_cases(
    #[case] current_idx: usize,
    #[case] queue_len: usize,
    #[case] active: bool,
    #[case] expected: Option<usize>,
) {
    let status = make_status(current_idx, queue_len, active, false);
    assert_eq!(status.previous_idx(), expected);
}

#[test]
fn toggle_to_reach_noop_when_already_in_state() {
    let status = make_status(0, 1, true, true);
    assert!(status.toggle_to_reach(true).is_none());
}

#[test]
fn toggle_to_reach_emits_toggle_when_state_differs() {
    let status = make_status(0, 1, true, false);
    assert!(matches!(
        status.toggle_to_reach(true),
        Some(PlayerCommand::TogglePause)
    ));
}

#[test]
fn set_initial_queue_seeds_status_without_starting_playback() {
    let (tx, _rx) = mpsc::channel();
    let player = Player::new(
        String::new(),
        String::new(),
        false,
        false,
        false,
        false,
        SubtitlePrefs::default(),
        tx,
        None,
    );
    let mut emby_items = [make_media_item("ep1"), make_media_item("ep2")];
    emby_items[1].playback_position_ticks = 123;
    emby_items[1].runtime_ticks = 456;
    let items: Vec<QueueItem> = emby_items
        .iter()
        .map(|i| QueueItem::Emby(Box::new(i.clone())))
        .collect();

    player.set_initial_queue(&items, 1);

    let status = player.status.lock().unwrap().clone();
    assert_eq!(status.current_idx, 1);
    assert_eq!(status.queue_len, 2);
    assert_eq!(status.position_ticks, 123);
    assert_eq!(status.runtime_ticks, 456);
    assert!(!status.active);
    assert_eq!(status.title, emby_items[1].display_name());
}

// ── lang_code_to_name (sync with parse_audio_info in api.rs) ─────────────
// Mirror of parse_audio_info_lang_table_matches_player_lang_code_to_name in
// api.rs::tests. Both tables must be updated together when adding a language.
#[test]
fn lang_code_to_name_matches_api_table() {
    let cases: &[(&str, &str)] = &[
        ("en", "English"),
        ("eng", "English"),
        ("fr", "French"),
        ("fre", "French"),
        ("fra", "French"),
        ("de", "German"),
        ("ger", "German"),
        ("deu", "German"),
        ("es", "Spanish"),
        ("spa", "Spanish"),
        ("it", "Italian"),
        ("ita", "Italian"),
        ("pt", "Portuguese"),
        ("por", "Portuguese"),
        ("ja", "Japanese"),
        ("jpn", "Japanese"),
        ("ko", "Korean"),
        ("kor", "Korean"),
        ("zh", "Chinese"),
        ("chi", "Chinese"),
        ("zho", "Chinese"),
        ("ru", "Russian"),
        ("rus", "Russian"),
        ("ar", "Arabic"),
        ("ara", "Arabic"),
        ("nl", "Dutch"),
        ("nld", "Dutch"),
        ("dut", "Dutch"),
        ("sv", "Swedish"),
        ("swe", "Swedish"),
        ("no", "Norwegian"),
        ("nor", "Norwegian"),
        ("da", "Danish"),
        ("dan", "Danish"),
        ("fi", "Finnish"),
        ("fin", "Finnish"),
        ("pl", "Polish"),
        ("pol", "Polish"),
        ("cs", "Czech"),
        ("cze", "Czech"),
        ("ces", "Czech"),
        ("tr", "Turkish"),
        ("tur", "Turkish"),
    ];
    for (code, expected) in cases {
        assert_eq!(
            lang_code_to_name(code),
            *expected,
            "lang_code_to_name({code:?})"
        );
    }
}

/// The audio pill's code: a table language gives its two-letter code from
/// either spelling, an unknown code its first two letters, and nothing gives
/// nothing.
#[rstest]
#[case::two_letter("en", "EN")]
#[case::three_letter("eng", "EN")]
#[case::bibliographic("ger", "DE")]
#[case::unknown("heb", "HE")]
#[case::empty("", "")]
fn lang_short_code_gives_the_pill_text(#[case] code: &str, #[case] expected: &str) {
    assert_eq!(lang_short_code(code), expected);
}

#[test]
fn disconnect_remote_disconnects_a_remote_player() {
    let (remote, _event_rx) = mbv_remote_player::RemotePlayer::stub(Vec::new(), 0);
    let proxy = PlayerProxy::from_remote(remote, false);
    proxy.disconnect_remote(); // must not panic; a stub has no real
    // socket, so this only exercises the
    // dispatch, not the shutdown itself
    // (that's covered by Task 2's tests).
}
