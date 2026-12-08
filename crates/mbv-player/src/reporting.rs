use super::{
    AudiobookshelfBookProgressUpdate, AudiobookshelfProgressUpdate, QueueItem,
    SubsonicPlayerContext,
};
use mbv_queue::AudiobookshelfItem;
use std::sync::Arc;

mod subsonic;
pub use subsonic::{
    PlaybackEnd, ScrobbleRejectionHook, ScrobbleReporter, subsonic_occurrence_completed,
};

const AUDIOBOOKSHELF_REPORT_INTERVAL: std::time::Duration = std::time::Duration::from_secs(10);

fn seconds_from_ticks(ticks: i64) -> f64 {
    let seconds = mbv_emby_model::ticks_to_seconds(ticks.max(0));
    (seconds * 1_000_000.0).round() / 1_000_000.0
}

#[derive(Debug, Default)]
struct ListeningTime {
    accumulated: f64,
    last_observed: Option<std::time::Instant>,
    playing: bool,
}

impl ListeningTime {
    fn observe(&mut self, now: std::time::Instant, playing: bool) {
        if let Some(previous) = self.last_observed
            && self.playing
        {
            self.accumulated += now.saturating_duration_since(previous).as_secs_f64();
        }
        self.last_observed = Some(now);
        self.playing = playing;
    }

    fn take(&mut self) -> f64 {
        std::mem::take(&mut self.accumulated)
    }
}

/// Payload a session emits on a successful sync: `AudiobookshelfProgressUpdate`
/// (episode) or `AudiobookshelfBookProgressUpdate` (book). Both carry the same
/// fields except `episode_id`, so one lifecycle struct serves the two shapes —
/// the identity boundary stays at `QueueItem`/ctrl types, not this internal
/// struct. Public because the Cast output's reporting (`mbv-daemon`) drives
/// the same lifecycle the local run does (cast-owner-output design D9).
pub trait SessionProgressUpdate: Send {
    fn from_session(
        generation: mbv_core::service_runtime::SetupGeneration,
        library_item_id: String,
        episode_id: Option<String>,
        current_time_seconds: f64,
        duration_seconds: f64,
        is_finished: bool,
    ) -> Self;
}

impl SessionProgressUpdate for AudiobookshelfProgressUpdate {
    fn from_session(
        generation: mbv_core::service_runtime::SetupGeneration,
        library_item_id: String,
        episode_id: Option<String>,
        current_time_seconds: f64,
        duration_seconds: f64,
        is_finished: bool,
    ) -> Self {
        Self {
            generation,
            library_item_id,
            episode_id: episode_id.unwrap_or_default(),
            current_time_seconds,
            duration_seconds,
            is_finished,
        }
    }
}

impl SessionProgressUpdate for AudiobookshelfBookProgressUpdate {
    fn from_session(
        generation: mbv_core::service_runtime::SetupGeneration,
        library_item_id: String,
        _episode_id: Option<String>,
        current_time_seconds: f64,
        duration_seconds: f64,
        is_finished: bool,
    ) -> Self {
        Self {
            generation,
            library_item_id,
            current_time_seconds,
            duration_seconds,
            is_finished,
        }
    }
}

/// One bounded ABS session owned by a prepared source, shared by the
/// episode-shaped `AudiobookshelfPlaybackLifecycle` and book-shaped
/// `AudiobookshelfBookPlaybackLifecycle` aliases. The two instantiations keep
/// `PreparedLifecycle`/`ActiveItemLifecycle` distinct, so a book session can
/// never be matched against (or emit progress for) an episode. Public so the
/// Cast output's reporting drives the episode instantiation with the
/// presented receiver status (cast-owner-output design D9); the book
/// instantiation stays crate-local.
pub struct AudiobookshelfLifecycle<U: SessionProgressUpdate> {
    pub(crate) generation: mbv_core::service_runtime::SetupGeneration,
    client: mbv_audiobookshelf::AudiobookshelfClient,
    credential: String,
    pub(crate) session_id: String,
    library_item_id: String,
    episode_id: Option<String>,
    progress_sender: Option<std::sync::mpsc::Sender<U>>,
    pub(crate) current_position: f64,
    pub(crate) duration: f64,
    pub(crate) last_acknowledgement: Option<mbv_audiobookshelf::AudiobookshelfPlaybackProgress>,
    listening_time: ListeningTime,
    in_flight: bool,
    last_sync: std::time::Instant,
    closed: bool,
}

impl<U: SessionProgressUpdate> std::fmt::Debug for AudiobookshelfLifecycle<U> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AudiobookshelfLifecycle")
            .field("generation", &self.generation)
            .field("session_id", &self.session_id)
            .field("library_item_id", &self.library_item_id)
            .field("episode_id", &self.episode_id)
            .field("current_position", &self.current_position)
            .field("duration", &self.duration)
            .field("closed", &self.closed)
            .finish_non_exhaustive()
    }
}

impl<U: SessionProgressUpdate> AudiobookshelfLifecycle<U> {
    pub fn new(
        generation: mbv_core::service_runtime::SetupGeneration,
        client: mbv_audiobookshelf::AudiobookshelfClient,
        credential: String,
        session_id: String,
        library_item_id: String,
        episode_id: Option<String>,
        current_position: f64,
        duration: f64,
        progress_sender: Option<std::sync::mpsc::Sender<U>>,
    ) -> Self {
        Self {
            generation,
            client,
            credential,
            session_id,
            library_item_id,
            episode_id,
            progress_sender,
            current_position,
            duration,
            last_acknowledgement: None,
            listening_time: ListeningTime::default(),
            in_flight: false,
            last_sync: std::time::Instant::now(),
            closed: false,
        }
    }

    pub fn observe(&mut self, now: std::time::Instant, playing: bool) {
        self.listening_time.observe(now, playing);
    }

    fn should_sync(&self, now: std::time::Instant, force: bool) -> bool {
        force || now.saturating_duration_since(self.last_sync) >= AUDIOBOOKSHELF_REPORT_INTERVAL
    }

    pub fn sync(&mut self, position_ticks: i64, now: std::time::Instant, force: bool) {
        if self.closed || self.in_flight || !self.should_sync(now, force) {
            return;
        }
        self.sync_final(position_ticks, now);
    }

    fn sync_final(&mut self, position_ticks: i64, now: std::time::Instant) {
        if self.in_flight {
            return;
        }
        self.current_position = seconds_from_ticks(position_ticks);
        let progress = mbv_audiobookshelf::AudiobookshelfPlaybackProgress {
            current_time: self.current_position,
            time_listened: self.listening_time.take(),
            duration: self.duration,
        };
        // Clear the interval before dispatch. A timeout or lost response is
        // deliberately not replayed, because the server may have accepted it.
        self.in_flight = true;
        let result = self.client.sync_playback_session_bounded(
            &self.credential,
            &self.session_id,
            progress,
            mbv_audiobookshelf::AudiobookshelfClient::REQUEST_HARD_BOUND,
        );
        self.in_flight = false;
        self.last_sync = now;
        if result.is_ok() {
            self.last_acknowledgement = Some(progress);
            if let Some(sender) = &self.progress_sender {
                let _ = sender.send(U::from_session(
                    self.generation,
                    self.library_item_id.clone(),
                    self.episode_id.clone(),
                    self.current_position,
                    self.duration,
                    self.duration > 0.0 && self.current_position >= self.duration,
                ));
            }
        } else {
            tracing::warn!(name: "player.audiobookshelf_progress.sync_failed", target: "player", "Audiobookshelf progress synchronization failed");
        }
    }

    /// Ends the session: one final sync at `position_ticks`, then the close
    /// request. Idempotent; the `Drop` impl calls it with the lifecycle's
    /// last known position, so an owner that forgets to close still closes.
    pub fn close(&mut self, position_ticks: i64) {
        if self.closed {
            return;
        }
        self.closed = true;
        tracing::debug!(name: "player.audiobookshelf_lifecycle.closing", target: "player", generation = self.generation.value(), "closing Audiobookshelf playback lifecycle");
        let now = std::time::Instant::now();
        self.observe(now, false);
        self.sync_final(position_ticks, now);
        let progress = mbv_audiobookshelf::AudiobookshelfPlaybackProgress {
            current_time: seconds_from_ticks(position_ticks),
            time_listened: 0.0,
            duration: self.duration,
        };
        let _ = self.client.close_playback_session_bounded(
            &self.credential,
            &self.session_id,
            progress,
            mbv_audiobookshelf::AudiobookshelfClient::REQUEST_HARD_BOUND,
        );
    }
}

impl<U: SessionProgressUpdate> Drop for AudiobookshelfLifecycle<U> {
    fn drop(&mut self) {
        self.close(mbv_emby_model::saturating_i64_from_f64(
            (self.current_position * mbv_emby_model::TICKS_PER_SECOND_F64).round(),
        ));
    }
}

/// The episode-shaped lifecycle a playback output drives (design D9): the
/// local run promotes it from its prepared source, and the Cast output builds
/// it around the session the resolve opened.
pub type AudiobookshelfPlaybackLifecycle = AudiobookshelfLifecycle<AudiobookshelfProgressUpdate>;
pub(crate) type AudiobookshelfBookPlaybackLifecycle =
    AudiobookshelfLifecycle<AudiobookshelfBookProgressUpdate>;

pub(crate) enum ActiveItemLifecycle {
    Emby,
    Audiobookshelf(Box<AudiobookshelfPlaybackLifecycle>),
    AudiobookshelfBook(Box<AudiobookshelfBookPlaybackLifecycle>),
    Subsonic(Box<ScrobbleReporter>),
    None,
}

/// Bounded ABS session owned by a prepared source, before it is promoted to
/// the active slot. Kept separate from `ActiveItemLifecycle` because a
/// prepared source can be discarded before its projection is installed.
pub(crate) enum PreparedLifecycle {
    Episode(AudiobookshelfPlaybackLifecycle),
    Book(AudiobookshelfBookPlaybackLifecycle),
}

impl PreparedLifecycle {
    pub(super) fn close(&mut self, position_ticks: i64) {
        match self {
            PreparedLifecycle::Episode(lifecycle) => lifecycle.close(position_ticks),
            PreparedLifecycle::Book(lifecycle) => lifecycle.close(position_ticks),
        }
    }
}

impl ActiveItemLifecycle {
    pub(super) fn for_item(
        item: &QueueItem,
        lifecycle: Option<PreparedLifecycle>,
        subsonic_context: Option<&SubsonicPlayerContext>,
    ) -> Self {
        match item {
            QueueItem::Emby(_) => Self::Emby,
            QueueItem::Audiobookshelf(AudiobookshelfItem::Episode(_)) => match lifecycle {
                Some(PreparedLifecycle::Episode(lifecycle)) => {
                    Self::Audiobookshelf(Box::new(lifecycle))
                }
                _ => Self::None,
            },
            QueueItem::Audiobookshelf(AudiobookshelfItem::Book(_)) => match lifecycle {
                Some(PreparedLifecycle::Book(lifecycle)) => {
                    Self::AudiobookshelfBook(Box::new(lifecycle))
                }
                _ => Self::None,
            },
            // A track reports its start here and its completion at close
            // (design D11); with no owner context it plays unreported. A
            // rejection reaches the owner's hook when the context carries one
            // (design D5a of `mbvd-queue-credentials`), so a packaged owner
            // hears the local route as it hears the Cast one.
            QueueItem::Subsonic(track) => {
                let Some(context) = subsonic_context else {
                    return Self::None;
                };
                let Some(client) = context.client() else {
                    return Self::None;
                };
                let reporter = match context.rejection_hook() {
                    Some(hook) => {
                        ScrobbleReporter::with_rejection_hook(client, track, Arc::clone(hook))
                    }
                    None => ScrobbleReporter::new(client, track),
                };
                let Some(mut reporter) = reporter else {
                    return Self::None;
                };
                reporter.start();
                Self::Subsonic(Box::new(reporter))
            }
            // Neither a Feed entry nor a Twitch item owns a playback
            // lifecycle: a Twitch item keeps no playback state.
            QueueItem::Feed(_) | QueueItem::Twitch(_) => Self::None,
        }
    }

    pub(crate) fn observe(&mut self, now: std::time::Instant, playing: bool) {
        match self {
            Self::Audiobookshelf(lifecycle) => lifecycle.observe(now, playing),
            Self::AudiobookshelfBook(lifecycle) => lifecycle.observe(now, playing),
            // A track reports nothing while it plays: its one verdict is taken
            // at close, from the end reason and the last valid position.
            Self::Emby | Self::Subsonic(_) | Self::None => {}
        }
    }

    pub(crate) fn sync(&mut self, position_ticks: i64, now: std::time::Instant, force: bool) {
        match self {
            Self::Audiobookshelf(lifecycle) => lifecycle.sync(position_ticks, now, force),
            Self::AudiobookshelfBook(lifecycle) => lifecycle.sync(position_ticks, now, force),
            // A track keeps no server progress position (design D11).
            Self::Emby | Self::Subsonic(_) | Self::None => {}
        }
    }

    /// Close the item's provider lifecycle at `position_ticks`. `end` is why
    /// playback ended, and only a Subsonic track judges it: an Audiobookshelf
    /// lifecycle always closes at its full length instead.
    pub(super) fn close(&mut self, position_ticks: i64, end: PlaybackEnd) {
        let lifecycle = std::mem::replace(self, Self::None);
        match lifecycle {
            Self::Audiobookshelf(mut lifecycle) => lifecycle.close(position_ticks),
            Self::AudiobookshelfBook(mut lifecycle) => lifecycle.close(position_ticks),
            Self::Subsonic(mut reporter) => reporter.close(position_ticks, end),
            Self::Emby | Self::None => {}
        }
    }
}

#[cfg(test)]
mod reporting_tests {
    use super::{ActiveItemLifecycle, ListeningTime, PlaybackEnd};
    use mbv_emby_model::EmbyItem;
    use mbv_queue::{AudiobookshelfItem, AudiobookshelfQueueItem, FeedEntry, QueueItem};
    use std::time::{Duration, Instant};

    fn emby() -> QueueItem {
        QueueItem::Emby(Box::new(EmbyItem {
            id: "emby".into(),
            name: "Emby".into(),
            item_type: "Movie".into(),
            is_folder: false,
            child_count: None,
            media_type: "Video".into(),
            collection_type: String::new(),
            runtime_ticks: 1,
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
            image_tags: mbv_emby_model::EmbyImageTags::default(),
        }))
    }

    fn feed() -> QueueItem {
        QueueItem::Feed(FeedEntry {
            guid: "feed".into(),
            title: "Feed".into(),
            enclosure_url: None,
            link: None,
            mime_type: None,
            duration_ticks: None,
            pub_date_secs: None,
            feed_kind: None,
            feed_id: None,
            position_ticks: 0,
            played: false,
        })
    }

    fn audiobook() -> QueueItem {
        QueueItem::Audiobookshelf(AudiobookshelfItem::Episode(AudiobookshelfQueueItem {
            library_item_id: "library".into(),
            episode_id: "episode".into(),
            title: "ABS".into(),
            show_title: None,
            author: None,
            description: None,
            duration_ticks: None,
            position_ticks: 0,
            played: false,
            pub_date_secs: None,
            is_finished: false,
            cover_path: None,
        }))
    }

    fn episode_lifecycle(position: f64, duration: f64) -> super::AudiobookshelfPlaybackLifecycle {
        super::AudiobookshelfPlaybackLifecycle::new(
            mbv_core::service_runtime::SetupGeneration::new(4),
            mbv_audiobookshelf::AudiobookshelfClient::new("http://127.0.0.1:1").unwrap(),
            "secret".into(),
            "session".into(),
            "library".into(),
            Some("episode".into()),
            position,
            duration,
            None,
        )
    }

    #[test]
    fn listening_time_counts_playing_wall_clock_only() {
        let start = Instant::now();
        let mut time = ListeningTime::default();
        time.observe(start, true);
        time.observe(start + Duration::from_secs(4), false);
        time.observe(start + Duration::from_secs(9), true);
        time.observe(start + Duration::from_secs(12), true);
        assert!((time.take() - 7.0).abs() < 0.001);
    }

    #[test]
    fn active_item_lifecycle_is_closed_over_item_kinds() {
        assert!(matches!(
            ActiveItemLifecycle::for_item(&emby(), None, None),
            ActiveItemLifecycle::Emby
        ));
        assert!(matches!(
            ActiveItemLifecycle::for_item(&feed(), None, None),
            ActiveItemLifecycle::None
        ));
        assert!(matches!(
            ActiveItemLifecycle::for_item(&audiobook(), None, None),
            ActiveItemLifecycle::None
        ));
        let lifecycle = episode_lifecycle(0.0, 10.0);
        let mut lifecycle = lifecycle;
        lifecycle.closed = true;
        assert!(matches!(
            ActiveItemLifecycle::for_item(
                &audiobook(),
                Some(super::PreparedLifecycle::Episode(lifecycle)),
                None
            ),
            ActiveItemLifecycle::Audiobookshelf(_)
        ));
    }

    #[test]
    fn dispatched_time_is_consumed_once_and_is_not_position_scaled() {
        let start = Instant::now();
        let mut time = ListeningTime::default();
        time.observe(start, true);
        time.observe(start + Duration::from_secs(2), true);
        assert!((time.take() - 2.0).abs() < 0.001);
        assert!(time.take().abs() < f64::EPSILON);
        time.observe(start + Duration::from_secs(7), true);
        assert!((time.take() - 5.0).abs() < 0.001);
    }

    #[test]
    fn close_is_idempotent_and_clears_state_when_reporting_fails() {
        let lifecycle = episode_lifecycle(0.0, 10.0);
        let mut active = ActiveItemLifecycle::Audiobookshelf(Box::new(lifecycle));
        active.close(42, PlaybackEnd::Interrupted);
        assert!(matches!(active, ActiveItemLifecycle::None));
        active.close(84, PlaybackEnd::Interrupted);
        assert!(matches!(active, ActiveItemLifecycle::None));
    }

    #[test]
    fn failed_sync_consumes_interval_without_retry_or_acknowledgement() {
        let start = Instant::now();
        let mut lifecycle = episode_lifecycle(0.0, 10.0);
        // Bump the generation so the lifecycle is not stuck closed.
        lifecycle.generation = mbv_core::service_runtime::SetupGeneration::new(10);
        lifecycle.observe(start, true);
        let failed_at = start + Duration::from_secs(11);
        lifecycle.sync(2 * mbv_emby_model::TICKS_PER_SECOND, failed_at, true);
        lifecycle.sync(
            3 * mbv_emby_model::TICKS_PER_SECOND,
            failed_at + Duration::from_secs(1),
            false,
        );

        assert_eq!(lifecycle.last_sync, failed_at);
        assert!(lifecycle.last_acknowledgement.is_none());
        assert!(lifecycle.listening_time.take().abs() < f64::EPSILON);
    }
}
