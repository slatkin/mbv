use super::*;

/// One queued Subsonic track with every fact design D10 lists: the library,
/// group, album, and track ids, the display fields, the album's cover, and the
/// file suffix the Cast output maps to a receiver content type.
pub(super) fn subsonic_item() -> QueueItem {
    QueueItem::Subsonic(Box::new(SubsonicQueueItem {
        library_id: "music-1".into(),
        group_id: "group-1".into(),
        album_id: "album-1".into(),
        track_id: "track-1".into(),
        title: "Track One".into(),
        artist: "ABBA".into(),
        album: "Arrival".into(),
        duration_secs: 200,
        cover_id: Some("cover-1".into()),
        suffix: Some("flac".into()),
    }))
}

/// Contract: spec *A Subsonic track is a queue item of its own kind* — the item
/// is audio and music, requires the Subsonic Service, and reports the ticks of
/// its whole-second duration.
#[test]
fn a_subsonic_item_is_audio_music_of_its_own_service() {
    let item = subsonic_item();
    assert!(item.is_audio());
    assert!(item.is_music());
    assert!(!item.is_video());
    assert_eq!(item.media_kind(), "Audio");
    assert_eq!(item.required_service(), Some(ServiceKind::Subsonic));
    assert_eq!(item.kind(), QueueItemKind::Subsonic);
    assert_eq!(item.runtime_ticks(), 200 * TICKS_PER_SECOND);
    assert_eq!(item.duration(), Some(2_000_000_000));
}

/// Contract: design D10 — a Subsonic track keeps no resume position, so no
/// progress is recorded for it and no mpv URL is resolved from the item.
#[test]
fn a_subsonic_track_keeps_no_resume_position() {
    let item = subsonic_item();
    assert_eq!(item.playback_position_ticks(), 0);
    assert!(!item.played());
    assert!(item.mpv_url_source().is_none());
}

/// Contract: spec *A Subsonic track is a queue item of its own kind* — the
/// tagged `Subsonic` kind survives serialize and restore beside Emby and Feed
/// slots, keeping its content identity.
#[test]
fn a_mixed_queue_round_trips_with_its_subsonic_track() {
    let items = vec![
        QueueItem::Emby(Box::new(item("emby-1"))),
        QueueItem::Feed(feed("feed-1")),
        subsonic_item(),
    ];
    let json = serde_json::to_string(&items).unwrap();
    let restored: Vec<QueueItem> = serde_json::from_str(&json).unwrap();

    assert!(json.contains(r#""kind":"Subsonic""#));
    assert!(matches!(restored[0], QueueItem::Emby(_)));
    assert!(matches!(restored[1], QueueItem::Feed(_)));
    assert_eq!(
        restored[2].content_id(),
        QueueItemContentId::Subsonic {
            library_id: "music-1".into(),
            track_id: "track-1".into(),
        }
    );
    assert!(
        matches!(&restored[2], QueueItem::Subsonic(track) if track.suffix.as_deref() == Some("flac"))
    );
}

/// Contract: spec *The item carries no credential, no token, and no stream URL*
/// — the form that is persisted and sent over ctrl names no URL and no secret.
#[test]
fn a_subsonic_item_serializes_with_no_token_or_url() {
    let json = serde_json::to_string(&subsonic_item()).unwrap();
    let forbidden = ["token", "url", "http", "salt", "password", "credential"];
    assert!(
        forbidden.iter().all(|needle| !json.contains(needle)),
        "the wire form names no URL or secret: {json}"
    );
}
