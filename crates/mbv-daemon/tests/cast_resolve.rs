//! cast-owner-output task 4.1: the Owner's Cast source resolver classifies an
//! uncastable item with the item's name and the reason (design D6, scenario
//! "Item is uncastable"). Both classifications happen before any client or
//! session is touched, so the resolve context stays empty and the test is
//! hermetic. The Subsonic arm (change `add-subsonic-service` task 7.4) is
//! local too: it builds the track's stream URL and its receiver content type
//! from the context's own setup.

use mbv_daemon::{
    CastProgressTarget, CastResolveContext, FilesystemCastShare, SubsonicCastContext,
    prepare_cast_source,
};
use mbv_queue::{
    AudiobookshelfBookQueueItem, AudiobookshelfItem, FeedEntry, FilesystemQueueItem,
    FilesystemShare, QueueItem, SubsonicQueueItem, TwitchItem,
};
use rstest::rstest;

fn book_item() -> QueueItem {
    QueueItem::Audiobookshelf(AudiobookshelfItem::Book(AudiobookshelfBookQueueItem {
        library_item_id: "book-1".into(),
        title: "A Long Book".into(),
        author: None,
        duration_ticks: Some(1000),
        position_ticks: 0,
        played: false,
        is_finished: false,
        cover_path: None,
    }))
}

fn feed_item_without_url() -> QueueItem {
    QueueItem::Feed(FeedEntry {
        guid: "ep-1".into(),
        title: "An Episode".into(),
        enclosure_url: None,
        link: None,
        mime_type: Some("audio/mpeg".into()),
        duration_ticks: None,
        pub_date_secs: None,
        feed_kind: None,
        feed_id: Some("feed".into()),
        position_ticks: 0,
        played: false,
        image_url: None,
    })
}

fn twitch_item() -> QueueItem {
    QueueItem::Twitch(TwitchItem {
        url: "https://www.twitch.tv/somechannel".into(),
        title: "somechannel".into(),
    })
}

/// One Subsonic track whose stored file the server reports as `suffix`.
fn subsonic_track(suffix: Option<&str>) -> QueueItem {
    QueueItem::Subsonic(Box::new(SubsonicQueueItem {
        library_id: "library-1".into(),
        group_id: String::new(),
        album_id: "album-1".into(),
        track_id: "track-1".into(),
        title: "A Track".into(),
        artist: "An Artist".into(),
        album: "An Album".into(),
        duration_secs: 200,
        cover_id: None,
        suffix: suffix.map(str::to_owned),
    }))
}

/// A resolve context that holds the owner's Subsonic setup and auth.
fn subsonic_context() -> CastResolveContext {
    CastResolveContext {
        subsonic: Some(SubsonicCastContext {
            server_url: "https://music.example.test".into(),
            username: "listener".into(),
            auth: mbv_subsonic::SubsonicAuth::Password("sesame".into()),
        }),
        ..CastResolveContext::default()
    }
}

/// One Filesystem track with no share of its own: what the event loop resolves
/// for a file this machine holds is what makes it castable (design D10).
fn filesystem_item(extension: &str) -> QueueItem {
    QueueItem::Filesystem(Box::new(FilesystemQueueItem {
        origin: "machine-1".into(),
        library: "/music".into(),
        path: "Album/track-1.flac".into(),
        title: "A Track".into(),
        artist: "An Artist".into(),
        album: "An Album".into(),
        duration_secs: Some(200),
        extension: extension.into(),
        share: None,
    }))
}

#[rstest]
#[case::abs_book(book_item(), "A Long Book", "multi-file audiobook")]
#[case::feed_without_media_url(feed_item_without_url(), "An Episode", "no media URL to cast")]
#[case::twitch_page_url(twitch_item(), "somechannel", "is a Twitch URL and can't be cast")]
#[case::filesystem_without_share(
    filesystem_item("flac"),
    "A Track",
    "has no share a receiver can fetch"
)]
fn an_uncastable_item_is_classified_with_its_name_and_reason(
    #[case] item: QueueItem,
    #[case] name: &str,
    #[case] reason_fragment: &str,
) {
    let uncastable = prepare_cast_source(&item, &CastResolveContext::default()).unwrap_err();

    assert_eq!(uncastable.item, name, "the classification names the item");
    assert!(
        uncastable.reason.contains(reason_fragment),
        "reason: {}",
        uncastable.reason
    );
}

/// Contract: change `add-subsonic-service` task 7.4 and design D11 (spec
/// `subsonic-playback` "A track's stream is built just in time" and "Outputs
/// admit Subsonic items by what they can fetch") — the resolve returns the
/// track's stream URL, carrying no password, labelled with the receiver
/// content type of the file's suffix; an unknown suffix falls back to
/// `audio/mpeg`, the same fallback the Feed Cast arm uses.
#[rstest]
#[case::flac_suffix(Some("flac"), "audio/flac")]
#[case::unknown_suffix(Some("ape"), "audio/mpeg")]
fn a_subsonic_track_resolves_to_its_stream_url_and_receiver_content_type(
    #[case] suffix: Option<&str>,
    #[case] content_type: &str,
) {
    let source = prepare_cast_source(&subsonic_track(suffix), &subsonic_context())
        .expect("the owner's setup resolves the track");

    assert_eq!(source.media.content_type, content_type);
    assert!(
        source
            .media
            .url
            .starts_with("https://music.example.test/rest/stream.view?")
    );
    assert!(
        source.media.url.contains("&id=track-1"),
        "url: {}",
        source.media.url
    );
    assert!(source.media.url.contains("&format=raw"));
    assert!(
        !source.media.url.contains("sesame"),
        "the URL holds no password"
    );
    assert!(
        matches!(source.progress, CastProgressTarget::Subsonic),
        "the track's progress is the Subsonic scrobble target"
    );
}

/// Contract: change `add-filesystem-service` task 9.3 and design D10 (spec
/// `cast-media-dispatch` *Filesystem tracks use their share URL*) — the resolve
/// hands the receiver the share the event loop resolved for the track, labelled
/// with the receiver content type of the file's extension, and reports no
/// progress to a provider.
#[test]
fn a_filesystem_track_resolves_to_its_share_url_and_content_type() {
    let share = FilesystemShare {
        url: "http://192.168.1.9:41234/fs/9f8e7d6c5b4a3928".into(),
    };
    let ctx = CastResolveContext {
        filesystem: Some(FilesystemCastShare::Shared(share.clone())),
        ..CastResolveContext::default()
    };

    let source = prepare_cast_source(&filesystem_item("flac"), &ctx)
        .expect("the share the loop resolved serves the track");

    assert_eq!(source.media.url, share.url);
    assert_eq!(source.media.content_type, "audio/flac");
    assert!(
        matches!(source.progress, CastProgressTarget::Filesystem),
        "a Filesystem track reports to no provider"
    );
}
