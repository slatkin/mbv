use super::*;
use mbv_emby_model::EmbyImageTags;
use mbv_player::PlayerOwnerState;

pub fn item(name: &str, media_type: &str, item_type: &str) -> EmbyItem {
    EmbyItem {
        id: name.into(),
        name: name.into(),
        item_type: item_type.into(),
        is_folder: false,
        child_count: None,
        media_type: media_type.into(),
        collection_type: String::new(),
        runtime_ticks: 0,
        played: false,
        is_favorite: false,
        playback_position_ticks: 0,
        series_id: String::new(),
        series_name: String::new(),
        album_id: String::new(),
        album: String::new(),
        index_number: 0,
        parent_index_number: 0,
        unplayed_item_count: 0,
        parent_id: String::new(),
        path: String::new(),
        artist: String::new(),
        track_artist: String::new(),
        artist_items: Vec::new(),
        sort_name: String::new(),
        production_year: 0,
        end_year: 0,
        studios: Vec::new(),
        overview: String::new(),
        premiere_date: String::new(),
        date_added: String::new(),
        total_count: 0,
        container: String::new(),
        video_info: String::new(),
        audio_info: String::new(),
        genres: Vec::new(),
        people: Vec::new(),
        external_urls: Vec::new(),
        playlist_item_id: String::new(),
        image_tags: EmbyImageTags::default(),
    }
}

pub fn emby_qi(name: &str, media_type: &str, item_type: &str) -> QueueItem {
    QueueItem::Emby(Box::new(item(name, media_type, item_type)))
}

pub fn video_feed_qi(guid: &str) -> QueueItem {
    QueueItem::Feed(FeedEntry {
        guid: guid.into(),
        title: guid.into(),
        enclosure_url: None,
        link: None,
        mime_type: Some("video/mp4".into()),
        duration_ticks: None,
        pub_date_secs: None,
        feed_kind: Some(mbv_queue::FeedKind::Video),
        feed_id: None,
        position_ticks: 0,
        played: false,
        image_url: None,
    })
}

pub fn twitch_qi(title: &str) -> QueueItem {
    QueueItem::Twitch(mbv_queue::TwitchItem {
        url: format!("https://www.twitch.tv/{title}"),
        title: title.into(),
    })
}

pub fn subsonic_qi(track_id: &str) -> QueueItem {
    QueueItem::Subsonic(Box::new(mbv_queue::SubsonicQueueItem {
        library_id: "library-1".into(),
        group_id: String::new(),
        album_id: "album-1".into(),
        track_id: track_id.into(),
        title: track_id.into(),
        artist: "Artist".into(),
        album: "Album".into(),
        duration_secs: 200,
        cover_id: None,
        suffix: Some("flac".into()),
    }))
}

pub fn filesystem_qi(path: &str) -> QueueItem {
    QueueItem::Filesystem(Box::new(mbv_queue::FilesystemQueueItem {
        origin: "machine-1".into(),
        library: "/music".into(),
        path: path.into(),
        title: path.into(),
        artist: "Artist".into(),
        album: "Album".into(),
        duration_secs: Some(200),
        extension: "flac".into(),
        share: None,
    }))
}

/// A track another machine holds and shares.
pub fn shared_filesystem_qi(path: &str) -> QueueItem {
    let QueueItem::Filesystem(mut track) = filesystem_qi(path) else {
        panic!("a Filesystem item");
    };
    track.share = Some(mbv_queue::FilesystemShare {
        url: "http://192.168.1.5:41234/fs/0a1b2c3d4e5f6071".into(),
    });
    QueueItem::Filesystem(track)
}

/// This Owner's own machine label: the hostname fallback at a machine-id path
/// that does not exist, so no test writes a file and no item fixture's origin
/// ("machine-1") can equal it.
pub fn this_machine() -> mbv_filesystem::MachineId {
    mbv_filesystem::machine_id_from(std::path::Path::new("/nonexistent/machine-id"))
}

/// Every input admission reads for an Owner holding no Service runtime and no
/// Queue credential.
pub fn admission() -> DaemonAdmission {
    DaemonAdmission {
        audio_only: false,
        services: OwnerServices::default(),
        this_machine: this_machine(),
        local_folders: Vec::new(),
    }
}

/// An Audiobookshelf Queue credential (design D1 of `mbvd-queue-credentials`).
pub fn abs_credential(server_url: &str, api_key: &str) -> mbv_ctrl::QueueCredential {
    mbv_ctrl::QueueCredential::Audiobookshelf {
        server_url: server_url.into(),
        api_key: mbv_ctrl::ServiceSecret::from(api_key),
    }
}

/// A Subsonic Queue credential, holding one fixed token and salt pair.
pub fn subsonic_credential(
    server_url: &str,
    username: &str,
    token: &str,
) -> mbv_ctrl::QueueCredential {
    mbv_ctrl::QueueCredential::Subsonic {
        server_url: server_url.into(),
        username: username.into(),
        token: mbv_ctrl::ServiceSecret::from(token),
        salt: mbv_ctrl::ServiceSecret::from("fixture-salt"),
    }
}

/// Connects a client the same way the accept thread does.
pub fn connect_client(clients: &mut CtrlClients) -> (u64, mpsc::Receiver<CtrlOutbound>) {
    let (tx, rx) = mpsc::channel();
    let id = clients.connect_with_role(
        tx,
        CtrlTransport::Local,
        true,
        true,
        crate::ctrl::PeerHelloCapabilities {
            owner_queue_source_update: true,
            queue_transport: crate::ctrl::QueueTransport {
                abs_episode: true,
                abs_book: true,
                twitch: true,
                subsonic: SubsonicQueueTransport::Supported,
                filesystem: FilesystemQueueTransport::Supported,
            },
            ..Default::default()
        },
        crate::ctrl::CtrlConnectionRole::Client,
    );
    (id, rx)
}

/// A registry with its own shared "pinned Client attached" flag, for tests
/// that do not go through `run_with_options`.
pub fn test_clients(merged_tx: mpsc::Sender<crate::DaemonEvent>) -> CtrlClients {
    CtrlClients::new(
        merged_tx,
        Arc::new(mbv_ctrl::AttachedClientsCell::default()),
        Arc::new(crate::PendingOpenToken::default()),
    )
}

pub fn revision_mint() -> Arc<mbv_queue::QueueRevisionMint> {
    Arc::new(mbv_queue::QueueRevisionMint::default())
}

pub fn empty_queue() -> PlaybackQueue {
    PlaybackQueue::from_queue_items(Vec::new(), None, revision_mint())
}

pub fn shared_queue_state() -> SharedQueueState {
    SharedQueueState {
        queue: Arc::new(Mutex::new(empty_queue())),
        source: Arc::new(Mutex::new(QueueSource::Unknown)),
        lineage: Arc::new(Mutex::new(mbv_queue::QueueLineage::default())),
        observed_active_slot: Arc::new(Mutex::new(None)),
        playback_output: Arc::new(Mutex::new(mbv_ctrl::OutputState::Local)),
        start_slot: Arc::new(Mutex::new(None)),
        named_queue_list: Arc::new(Mutex::new(None)),
    }
}

pub fn cold_player() -> Player {
    let (event_tx, _event_rx) = mpsc::channel::<PlayerEvent>();
    // Never construct the real external from the cold-test player: an
    // inhibited player keeps the queue/status seeding a cold-start submit
    // performs but skips the player thread whose first act is a live
    // `init_mpv` handle (it raced process teardown at test exit; issue #757).
    Player::new(
        String::new(),
        String::new(),
        false,
        false,
        true,
        false,
        SubtitlePrefs::default(),
        event_tx,
        None,
    )
    .with_mpv_inhibited()
}

pub fn recv_event(rx: &mpsc::Receiver<CtrlOutbound>) -> CtrlEvent {
    match rx.recv().unwrap() {
        CtrlOutbound::Event(json) => serde_json::from_str(&json).unwrap(),
        CtrlOutbound::Flush(_) => panic!("expected a control event"),
    }
}

/// Whether the Owner's connection to one client is still open. A run start that
/// holds the window video route holds that connection's sender too, so a closed
/// channel is how a test sees that the Player let the route go. Drains the events
/// the Owner already queued, so the answer reads the channel's state, not the
/// backlog.
pub fn holder_connected(rx: &mpsc::Receiver<CtrlOutbound>) -> bool {
    while rx.try_recv().is_ok() {}
    !matches!(rx.try_recv(), Err(mpsc::TryRecvError::Disconnected))
}

/// Helper: builds a `PlaybackQueue` from a list of `EmbyItem`s with an active index.
pub fn queue_from_items(items: &[EmbyItem], active: usize) -> PlaybackQueue {
    let qi: Vec<QueueItem> = items
        .iter()
        .cloned()
        .map(|i| QueueItem::Emby(Box::new(i)))
        .collect();
    PlaybackQueue::from_queue_items(qi, Some(active), revision_mint())
}

// Control-client authority and lifetime behavior.
mod clients;

// Queue adoption and asynchronous enrichment behavior.
mod adoption;

// Stale identity and observation rejection behavior.
mod stale_identity;

// Relative playback intents and active-file jump confirmation behavior.
mod playback_intents;
