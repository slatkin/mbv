use super::*;

/// One queued Filesystem track in its shared form: every fact design D5 lists,
/// with the share URL the Owner that holds the file mints for a peer.
pub(super) fn shared_filesystem_item() -> QueueItem {
    QueueItem::Filesystem(Box::new(FilesystemQueueItem {
        origin: "machine-a".into(),
        library: "/music".into(),
        path: "ABBA/Arrival/01 - When I Kissed the Teacher.flac".into(),
        title: "When I Kissed the Teacher".into(),
        artist: "ABBA".into(),
        album: "Arrival".into(),
        duration_secs: Some(180),
        extension: "flac".into(),
        share: Some(FilesystemShare {
            url: "http://192.168.1.5:41234/fs/0a1b2c3d-token".into(),
        }),
    }))
}

/// Contract: spec *A Filesystem track is its own queue item kind* — the tagged
/// `Filesystem` kind survives serialize and restore with its content identity,
/// its display facts, and its share intact (design D5).
#[test]
fn a_filesystem_item_round_trips_with_its_content_identity() {
    let items = vec![shared_filesystem_item()];
    let json = serde_json::to_string(&items).unwrap();
    let restored: Vec<QueueItem> = serde_json::from_str(&json).unwrap();

    assert!(json.contains(r#""kind":"Filesystem""#));
    assert_eq!(serde_json::to_string(&restored).unwrap(), json);
    assert_eq!(
        restored[0].content_id(),
        QueueItemContentId::Filesystem {
            origin: "machine-a".into(),
            library: "/music".into(),
            path: "ABBA/Arrival/01 - When I Kissed the Teacher.flac".into(),
        }
    );
    assert_eq!(restored[0].kind(), QueueItemKind::Filesystem);
    assert_eq!(restored[0].runtime_ticks(), 180 * TICKS_PER_SECOND);
    assert_eq!(
        restored[0].title(),
        "When I Kissed the Teacher",
        "the display facts survive the round trip"
    );
}

/// Contract: design D5 — a logged queue item shows where a shared track is
/// served and never the token that serves it.
#[test]
fn a_shared_filesystem_item_debug_shows_no_token() {
    let rendered = format!("{:?}", shared_filesystem_item());

    assert!(rendered.contains("http://192.168.1.5:41234/fs/<redacted>"));
    assert!(!rendered.contains("0a1b2c3d-token"), "{rendered}");
}
