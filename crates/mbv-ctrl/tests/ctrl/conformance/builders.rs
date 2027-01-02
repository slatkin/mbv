//! Shared fixed-literal payload builders for the fixture corpora (design
//! note N2): the corpus pins wire shapes, not runtime state, so every
//! builder here uses fixed constants and never reads the environment or the
//! clock. The `events/` corpus and the later `shared/` unit both build from
//! these, so a payload literal changes in exactly one place.

use std::net::IpAddr;

use mbv_emby_model::{EmbyImageTags, EmbyItem};
use mbv_queue::{
    AudiobookshelfBookQueueItem, AudiobookshelfItem, AudiobookshelfQueueItem, FeedEntry, FeedKind,
    FilesystemQueueItem, FilesystemShare, NamedQueueId, QueueItem, QueueItemContentId,
    QueueLineage, QueueSource, SubsonicQueueItem, TwitchItem,
};

use super::*;

// ── Fixed literals ───────────────────────────────────────────────────────

pub(crate) const EMBY_ITEM_ID: &str = "emby-conformance-item";
pub(crate) const EMBY_ITEM_NAME: &str = "Conformance Episode";
pub(crate) const EMBY_SERIES_ID: &str = "emby-series-1";
pub(crate) const FEED_GUID: &str = "conformance-feed-guid";
pub(crate) const FEED_TITLE: &str = "Conformance Feed Entry";
pub(crate) const FEED_URL: &str = "https://feeds.example/conformance/episode-1.mp3";
pub(crate) const FEED_ID: &str = "https://feeds.example/conformance.xml";
pub(crate) const TWITCH_URL: &str = "https://twitch.tv/conformance";
pub(crate) const SUBSONIC_LIBRARY_ID: &str = "subsonic-library-1";
pub(crate) const SUBSONIC_ALBUM_ID: &str = "subsonic-album-1";
pub(crate) const SUBSONIC_TRACK_ID: &str = "subsonic-track-1";
pub(crate) const FILESYSTEM_ORIGIN: &str = "filesystem-machine-1";
pub(crate) const FILESYSTEM_LIBRARY: &str = "/music";
pub(crate) const FILESYSTEM_PATH: &str =
    "Conformance Artist/Conformance Album/01 - Conformance Track.flac";
/// The share URL the Filesystem fixtures carry, on the address a share
/// request names.
pub(crate) const FILESYSTEM_SHARE_URL: &str =
    "http://192.0.2.10:41234/fs/conformance-filesystem-token";
/// The address a Filesystem share request names: this machine, as the peer
/// reaches it (design D8).
pub(crate) fn filesystem_share_addr() -> IpAddr {
    IpAddr::from([192, 0, 2, 10])
}
pub(crate) const PLAYLIST_NAME: &str = "Conformance Playlist";
pub(crate) const REQUEST_ID: u64 = 7;
pub(crate) const GENERATION: u64 = 3;
pub(crate) const REVISION: u64 = 4;
pub(crate) const CAST_RECEIVER_ID: &str = "cast-receiver-1";
pub(crate) const CAST_NAME: &str = "Conformance Display";
pub(crate) const CAST_HOST: &str = "192.168.1.50";
pub(crate) const CAST_PORT: u16 = 8009;
pub(crate) const EMBY_DEVICE_ID: &str = "emby-device-1";
pub(crate) const EMBY_DEVICE_NAME: &str = "Conformance Session";
pub(crate) const ABS_LIBRARY_ITEM_ID: &str = "abs-library-item-1";
pub(crate) const ABS_EPISODE_ID: &str = "abs-episode-1";
pub(crate) const ABS_BOOK_ITEM_ID: &str = "abs-book-1";
/// Playback position the progress-shaped fixtures carry (30 s in ticks).
pub(crate) const POSITION_TICKS: i64 = 30_000_000;
/// The start position the start-position replace fixture carries (the spec
/// scenario's 95 seconds).
pub(crate) const START_POSITION_SECS: f64 = 95.5;
/// The run counter the window video route fixtures carry.
pub(crate) const WINDOW_VIDEO_RUN: u64 = 6;
/// The mpv IPC socket path the window video core request fixture carries.
pub(crate) const WINDOW_VIDEO_SOCKET_PATH: &str = "/run/user/1000/mbv/window-video-6.sock";
/// The Client-computed failure reason the window video core failed fixture
/// carries.
pub(crate) const WINDOW_VIDEO_FAILURE_REASON: &str = "the window renderer is not active";
/// The launch's XDG activation token the single-GUI-window fixtures carry.
pub(crate) const ACTIVATION_TOKEN: &str = "conformance-activation-token";
/// The queued transition's request id, distinct from `REQUEST_ID` so the
/// two `TransitionSummary` rows of the transitions fixture stay separable.
pub(crate) const QUEUED_REQUEST_ID: u64 = 8;
/// The queued transition's generation, distinct from `GENERATION` for the
/// same reason.
pub(crate) const QUEUED_GENERATION: u64 = 4;
/// The current queue's id in the Named-queue fixtures.
pub(crate) fn named_queue_id() -> NamedQueueId {
    NamedQueueId::from_raw(1)
}
/// The resting queue's id: the queue a snapshot or an edit names.
pub(crate) fn resting_queue_id() -> NamedQueueId {
    NamedQueueId::from_raw(3)
}
/// The name the rename command and the queue list carry.
pub(crate) const NAMED_QUEUE_NAME: &str = "Conformance Queue";
/// The start slot the resting-queue snapshot carries.
pub(crate) const START_SLOT_ID: u64 = 1;
/// The Bluetooth sink the output-device fixtures carry.
pub(crate) const OUTPUT_SINK_NAME: &str = "bluez_output.F4_2B_7D_11_33_6D.1";
/// The sink description the output-device fixtures carry.
pub(crate) const OUTPUT_SINK_DESCRIPTION: &str = "WH-1000XM5 Stereo";
/// The `BlueZ` address the output-device fixtures carry.
pub(crate) const BLUETOOTH_ADDRESS: &str = "F4:2B:7D:11:33:6D";
/// The `BlueZ` alias the output-device fixtures carry.
pub(crate) const BLUETOOTH_NAME: &str = "WH-1000XM5";

// ── Queue payload builders ───────────────────────────────────────────────

/// The playlist `QueueSource` the queue-state fixtures carry.
pub(crate) fn queue_source() -> QueueSource {
    QueueSource::Playlist {
        id: Some("conformance-playlist".to_owned()),
        name: PLAYLIST_NAME.to_owned(),
    }
}

/// The Emby queue item the queue fixtures carry.
pub(crate) fn emby_queue_item() -> QueueItem {
    QueueItem::Emby(Box::new(EmbyItem {
        id: EMBY_ITEM_ID.to_owned(),
        name: EMBY_ITEM_NAME.to_owned(),
        item_type: "Episode".to_owned(),
        is_folder: false,
        child_count: None,
        studios: Vec::new(),
        media_type: "Video".to_owned(),
        collection_type: String::new(),
        runtime_ticks: 1_800_000_000,
        played: false,
        is_favorite: false,
        playback_position_ticks: 0,
        series_id: EMBY_SERIES_ID.to_owned(),
        series_name: "Conformance Series".to_owned(),
        album_id: String::new(),
        album: String::new(),
        index_number: 1,
        parent_index_number: 1,
        unplayed_item_count: 0,
        parent_id: String::new(),
        path: String::new(),
        artist: String::new(),
        track_artist: String::new(),
        artist_items: Vec::new(),
        sort_name: "conformance episode".to_owned(),
        production_year: 2026,
        end_year: 0,
        overview: String::new(),
        premiere_date: String::new(),
        date_added: "2026-01-01T00:00:00Z".to_owned(),
        total_count: 0,
        container: String::new(),
        video_info: String::new(),
        audio_info: String::new(),
        genres: Vec::new(),
        people: Vec::new(),
        external_urls: Vec::new(),
        playlist_item_id: String::new(),
        image_tags: EmbyImageTags::default(),
    }))
}

/// The feed queue item the queue fixtures carry.
pub(crate) fn feed_queue_item() -> QueueItem {
    QueueItem::Feed(FeedEntry {
        guid: FEED_GUID.to_owned(),
        title: FEED_TITLE.to_owned(),
        enclosure_url: Some(FEED_URL.to_owned()),
        link: None,
        mime_type: Some("audio/mpeg".to_owned()),
        duration_ticks: Some(1_800_000_000),
        pub_date_secs: Some(1_700_000_000),
        feed_kind: Some(FeedKind::Audio),
        feed_id: Some(FEED_ID.to_owned()),
        position_ticks: 0,
        played: false,
        image_url: None,
    })
}

/// The canonical Twitch item: a fixed Twitch URL the prompt could submit.
pub(crate) fn twitch_queue_item() -> QueueItem {
    QueueItem::Twitch(TwitchItem::from_url(TWITCH_URL).expect("conformance URL is a Twitch URL"))
}

/// The canonical Subsonic track: one Music-library track with an album cover
/// and the server-reported file suffix, in the album-only shape.
pub(crate) fn subsonic_queue_item() -> QueueItem {
    QueueItem::Subsonic(Box::new(SubsonicQueueItem {
        library_id: SUBSONIC_LIBRARY_ID.to_owned(),
        group_id: String::new(),
        album_id: SUBSONIC_ALBUM_ID.to_owned(),
        track_id: SUBSONIC_TRACK_ID.to_owned(),
        title: "Conformance Track".to_owned(),
        artist: "Conformance Artist".to_owned(),
        album: "Conformance Album".to_owned(),
        duration_secs: 180,
        cover_id: Some("subsonic-cover-1".to_owned()),
        suffix: Some("flac".to_owned()),
    }))
}

/// The canonical Filesystem track: one Music-library track in its shared form,
/// as a peer receives it, with the token its share URL carries.
pub(crate) fn filesystem_queue_item() -> QueueItem {
    QueueItem::Filesystem(Box::new(FilesystemQueueItem {
        origin: FILESYSTEM_ORIGIN.to_owned(),
        library: FILESYSTEM_LIBRARY.to_owned(),
        path: FILESYSTEM_PATH.to_owned(),
        title: "Conformance Track".to_owned(),
        artist: "Conformance Artist".to_owned(),
        album: "Conformance Album".to_owned(),
        duration_secs: Some(180),
        extension: "flac".to_owned(),
        share: Some(FilesystemShare {
            url: FILESYSTEM_SHARE_URL.to_owned(),
        }),
    }))
}

/// The one share a Filesystem answer carries, on the address a share request
/// names (design D8).
pub(crate) fn filesystem_share() -> FilesystemShare {
    FilesystemShare {
        url: FILESYSTEM_SHARE_URL.to_owned(),
    }
}

/// The one Filesystem track a share request names, and the one share the
/// answer carries for it (design D8).
pub(crate) fn filesystem_track_ref() -> FilesystemTrackRef {
    FilesystemTrackRef {
        library: FILESYSTEM_LIBRARY.to_owned(),
        path: FILESYSTEM_PATH.to_owned(),
    }
}

/// The two-slot list both `UnifiedQueueReplace` fixture rows carry.
pub(crate) fn unified_queue_replace_slots() -> Vec<UnifiedQueueSlot> {
    vec![
        UnifiedQueueSlot {
            slot_id: 1,
            item: emby_queue_item(),
        },
        UnifiedQueueSlot {
            slot_id: 2,
            item: feed_queue_item(),
        },
    ]
}

// ── Queue credential literals ────────────────────────────────────────────

pub(crate) const ABS_SERVER_URL: &str = "https://audiobookshelf.example";
pub(crate) const ABS_API_KEY: &str = "conformance-abs-api-key";
pub(crate) const SUBSONIC_SERVER_URL: &str = "https://subsonic.example";
pub(crate) const SUBSONIC_USERNAME: &str = "conformance-user";
pub(crate) const SUBSONIC_TOKEN: &str = "conformance-subsonic-token";
pub(crate) const SUBSONIC_SALT: &str = "conformance-subsonic-salt";

/// The two Queue credentials, one for each Service kind (design D1 of
/// `mbvd-queue-credentials`): the credential-bearing replacement carries
/// every variant, so one fixture pins both shapes.
pub(crate) fn queue_credentials() -> Vec<QueueCredential> {
    vec![
        QueueCredential::Audiobookshelf {
            server_url: ABS_SERVER_URL.to_owned(),
            api_key: ServiceSecret::from(ABS_API_KEY),
        },
        subsonic_queue_credential(),
    ]
}

/// The Subsonic credential alone: the one kind the credential-bearing append
/// carries.
pub(crate) fn subsonic_queue_credential() -> QueueCredential {
    QueueCredential::Subsonic {
        server_url: SUBSONIC_SERVER_URL.to_owned(),
        username: SUBSONIC_USERNAME.to_owned(),
        token: ServiceSecret::from(SUBSONIC_TOKEN),
        salt: ServiceSecret::from(SUBSONIC_SALT),
    }
}

/// The provider-qualified progress update the progress-relay fixture
/// carries: an Audiobookshelf episode position, redacted of everything but
/// identity and progress.
pub(crate) fn progress_update() -> ProgressUpdate {
    ProgressUpdate {
        content_id: QueueItemContentId::Audiobookshelf {
            library_item_id: ABS_LIBRARY_ITEM_ID.to_owned(),
            episode_id: ABS_EPISODE_ID.to_owned(),
        },
        position_ticks: POSITION_TICKS,
        finished: false,
    }
}

// ── Status and queue-state builders ──────────────────────────────────────

/// The canonical `PlayerStatus` the status and queue-state fixtures carry:
/// an active Emby episode at a fixed position, English audio, one forced
/// subtitle track.
pub(crate) fn player_status() -> PlayerStatus {
    PlayerStatus {
        position_ticks: POSITION_TICKS,
        last_valid_pos: POSITION_TICKS,
        runtime_ticks: 1_800_000_000,
        paused: false,
        volume: 55,
        volume_max: 130,
        current_idx: 1,
        queue_len: 4,
        sequence_generation: GENERATION,
        active: true,
        title: EMBY_ITEM_NAME.to_owned(),
        artist: "Conformance Artist".to_owned(),
        album: "Conformance Album".to_owned(),
        art_item_id: EMBY_ITEM_ID.to_owned(),
        art_album_id: "emby-album-1".to_owned(),
        audio_tracks: vec![(1, "English".to_owned())],
        sub_tracks: vec![(2, "Forced".to_owned(), true)],
        sub_track_stream_indexes: vec![(2, 5)],
        audio_id: 1,
        audio_lang: "en".to_owned(),
        sub_id: 0,
        sub_lang: String::new(),
        muted: false,
        video_height: 1080,
        audio_codec: String::new(),
        video_is_image: false,
    }
}

/// The canonical `OutputDevicesState` the output-device fixtures carry: one
/// present Bluetooth sink that is both the system default and the chosen sink,
/// one paired device, and a reachable `PipeWire`.
pub(crate) fn output_devices_state() -> OutputDevicesState {
    OutputDevicesState {
        sinks: vec![OutputSink {
            name: OUTPUT_SINK_NAME.to_owned(),
            description: OUTPUT_SINK_DESCRIPTION.to_owned(),
            bluetooth_address: Some(BLUETOOTH_ADDRESS.to_owned()),
        }],
        default_sink: Some(OUTPUT_SINK_NAME.to_owned()),
        chosen: Some(OutputChoice {
            sink_name: OUTPUT_SINK_NAME.to_owned(),
            source: ChoiceSource::User,
        }),
        paired_bluetooth: vec![PairedAudioDevice {
            address: BLUETOOTH_ADDRESS.to_owned(),
            name: BLUETOOTH_NAME.to_owned(),
        }],
        pipewire: PipewireReach::Reachable,
    }
}

/// The canonical `UnifiedQueueStateData`: four slots, one per
/// `QueueItem` kind (Emby episode, feed entry, Audiobookshelf episode,
/// Audiobookshelf book), so the snapshot shape covers every kind inside a
/// queue slot — the first active, under a playlist source, with no
/// transition in flight or queued.
pub(crate) fn unified_queue_state() -> UnifiedQueueStateData {
    UnifiedQueueStateData {
        status: player_status(),
        slots: vec![
            UnifiedQueueSlot {
                slot_id: 1,
                item: emby_queue_item(),
            },
            UnifiedQueueSlot {
                slot_id: 2,
                item: feed_queue_item(),
            },
            UnifiedQueueSlot {
                slot_id: 3,
                item: abs_episode_queue_item(),
            },
            UnifiedQueueSlot {
                slot_id: 4,
                item: abs_book_queue_item(),
            },
        ],
        active_slot: Some(1),
        revision: 12,
        source: queue_source(),
        lineage: QueueLineage(2),
        in_flight_transition: None,
        queued_latest_transition: None,
        queue: None,
        start_slot: None,
    }
}

/// The canonical snapshot of a resting Named queue: one slot, nothing active,
/// its Named queue id, and its start slot — the populated case of both
/// defaulted fields (design D3 of `gui-named-queues`).
pub(crate) fn named_queue_state() -> UnifiedQueueStateData {
    UnifiedQueueStateData {
        status: PlayerStatus::default(),
        slots: vec![UnifiedQueueSlot {
            slot_id: START_SLOT_ID,
            item: emby_queue_item(),
        }],
        active_slot: None,
        revision: 12,
        source: queue_source(),
        lineage: QueueLineage(4),
        in_flight_transition: None,
        queued_latest_transition: None,
        queue: Some(resting_queue_id()),
        start_slot: Some(START_SLOT_ID),
    }
}

/// The Named queue list the list event carries: the current queue first, then
/// the resting queue under the carried name.
pub(crate) fn named_queue_entries() -> Vec<NamedQueueEntry> {
    vec![
        NamedQueueEntry {
            id: named_queue_id(),
            name: "Default".to_owned(),
            len: 4,
        },
        NamedQueueEntry {
            id: resting_queue_id(),
            name: NAMED_QUEUE_NAME.to_owned(),
            len: 1,
        },
    ]
}

/// The canonical `UnifiedQueueStateData` with both transition fields set: a
/// `JumpTo` dispatched to the Playback run and awaiting observation, and a
/// newer one queued behind it. Distinct request ids and generations so the
/// two summaries stay separable in the fixture.
pub(crate) fn unified_queue_state_with_transitions() -> UnifiedQueueStateData {
    let mut state = unified_queue_state();
    state.in_flight_transition = Some(TransitionSummary {
        request_id: REQUEST_ID,
        generation: GENERATION,
        target_slot: 2,
    });
    state.queued_latest_transition = Some(TransitionSummary {
        request_id: QUEUED_REQUEST_ID,
        generation: QUEUED_GENERATION,
        target_slot: 2,
    });
    state
}

/// The Audiobookshelf episode queue item the shared fixtures carry.
pub(crate) fn abs_episode_queue_item() -> QueueItem {
    QueueItem::Audiobookshelf(AudiobookshelfItem::Episode(AudiobookshelfQueueItem {
        library_item_id: ABS_LIBRARY_ITEM_ID.to_owned(),
        episode_id: ABS_EPISODE_ID.to_owned(),
        title: "Conformance Audiobookshelf Episode".to_owned(),
        show_title: Some("Conformance Show".to_owned()),
        author: Some("Conformance Author".to_owned()),
        description: Some("Conformance episode description".to_owned()),
        duration_ticks: Some(1_800_000_000),
        position_ticks: POSITION_TICKS,
        played: false,
        pub_date_secs: Some(1_700_000_000),
        is_finished: false,
        cover_path: Some("covers/conformance-episode.jpg".to_owned()),
    }))
}

/// The Audiobookshelf book queue item the shared fixtures carry.
pub(crate) fn abs_book_queue_item() -> QueueItem {
    QueueItem::Audiobookshelf(AudiobookshelfItem::Book(AudiobookshelfBookQueueItem {
        library_item_id: ABS_BOOK_ITEM_ID.to_owned(),
        title: "Conformance Audiobookshelf Book".to_owned(),
        author: Some("Conformance Author".to_owned()),
        duration_ticks: Some(3_600_000_000),
        position_ticks: POSITION_TICKS,
        played: false,
        is_finished: false,
        cover_path: None,
    }))
}
