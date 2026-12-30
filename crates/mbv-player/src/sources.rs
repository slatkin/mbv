use super::{
    AudiobookshelfBookPlaybackLifecycle, AudiobookshelfPlaybackLifecycle, PreparedLifecycle,
    mpv_title_opt, mpv_url_for_queue_item,
};
use crate::resume::{ResumeSource, resume_source, resume_start_pos, session_start_seconds};
use mbv_audiobookshelf::{
    AudiobookshelfAudioSource, AudiobookshelfClient, AudiobookshelfError,
    AudiobookshelfFailureClass, AudiobookshelfSourceMethod,
};
use mbv_config::{AudiobookshelfSetup, SubsonicSetup};
use mbv_core::service_runtime::SetupGeneration;
use mbv_filesystem::PlayTarget;
use mbv_queue::{
    AudiobookshelfBookQueueItem, AudiobookshelfQueueItem, FilesystemQueueItem, MpvUrlSource,
};
use mbv_queue::{AudiobookshelfItem, QueueItem, SubsonicQueueItem};
use mbv_subsonic::SubsonicAuth;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

#[derive(Clone, Debug, PartialEq)]
pub struct AudiobookshelfProgressUpdate {
    pub generation: SetupGeneration,
    pub library_item_id: String,
    pub episode_id: String,
    pub current_time_seconds: f64,
    pub duration_seconds: f64,
    pub is_finished: bool,
}

/// Book-shaped progress, keyed by `library_item_id` only (no episode
/// identity). Mirrors `AudiobookshelfProgressUpdate` but never carries an
/// `episode_id`, so a book update can't be matched against an episode slot.
#[derive(Clone, Debug, PartialEq)]
pub struct AudiobookshelfBookProgressUpdate {
    pub generation: SetupGeneration,
    pub library_item_id: String,
    pub current_time_seconds: f64,
    pub duration_seconds: f64,
    pub is_finished: bool,
}

/// In-process Audiobookshelf access owned by a Player. The credential is
/// redacted from Debug and absent from every serializable boundary.
#[derive(Clone)]
pub struct AudiobookshelfPlayerContext {
    generation: SetupGeneration,
    setup: AudiobookshelfSetup,
    credential: String,
    device_id: String,
    progress_updates: Option<std::sync::mpsc::Sender<AudiobookshelfProgressUpdate>>,
    book_progress_updates: Option<std::sync::mpsc::Sender<AudiobookshelfBookProgressUpdate>>,
}

impl std::fmt::Debug for AudiobookshelfPlayerContext {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AudiobookshelfPlayerContext")
            .field("generation", &self.generation)
            .field("setup", &self.setup)
            .field("device_id", &self.device_id)
            .field("credential", &"<redacted>")
            .finish_non_exhaustive()
    }
}

impl AudiobookshelfPlayerContext {
    #[must_use]
    pub fn new(
        generation: SetupGeneration,
        setup: AudiobookshelfSetup,
        credential: String,
        device_id: String,
    ) -> Option<Self> {
        (!setup.server_url.is_empty()
            && !credential.trim().is_empty()
            && !device_id.trim().is_empty())
        .then_some(Self {
            generation,
            setup,
            credential,
            device_id,
            progress_updates: None,
            book_progress_updates: None,
        })
    }

    #[must_use]
    pub fn with_progress_updates(
        mut self,
        sender: std::sync::mpsc::Sender<AudiobookshelfProgressUpdate>,
    ) -> Self {
        self.progress_updates = Some(sender);
        self
    }

    #[must_use]
    pub fn with_book_progress_updates(
        mut self,
        sender: std::sync::mpsc::Sender<AudiobookshelfBookProgressUpdate>,
    ) -> Self {
        self.book_progress_updates = Some(sender);
        self
    }

    #[must_use]
    pub const fn generation(&self) -> SetupGeneration {
        self.generation
    }

    #[must_use]
    pub(crate) fn server_url(&self) -> &str {
        &self.setup.server_url
    }

    #[must_use]
    pub(crate) fn credential(&self) -> &str {
        &self.credential
    }
}

/// In-process Subsonic access owned by a Player (change `add-subsonic-service`,
/// design D11). The stream request is built from this context when a track
/// becomes the active slot, so the credential is redacted from Debug and absent
/// from every serializable boundary. A Local Owner holds the Service password;
/// a packaged owner holds the fixed token pair of its Queue credential
/// (`mbvd-queue-credentials`, design D6).
#[derive(Clone)]
pub struct SubsonicPlayerContext {
    generation: SetupGeneration,
    setup: SubsonicSetup,
    auth: SubsonicAuth,
    /// What hears a Service rejection of `auth`, when the owner installed the
    /// context on a route that reports one (design D5a of
    /// `mbvd-queue-credentials`). A context with no hook plays a rejected
    /// track unreported, as every context did before the local route carried
    /// one. Debug omits it: the hook is a closure and names no credential.
    rejection_hook: Option<crate::ScrobbleRejectionHook>,
}

impl std::fmt::Debug for SubsonicPlayerContext {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SubsonicPlayerContext")
            .field("generation", &self.generation)
            .field("setup", &self.setup)
            .field("auth", &self.auth)
            .finish_non_exhaustive()
    }
}

impl SubsonicPlayerContext {
    /// The context of `setup` and `auth`, with `rejection_hook` hearing a
    /// Service rejection of that credential. `None` for a blank setup or
    /// credential.
    #[must_use]
    pub fn new(
        generation: SetupGeneration,
        setup: SubsonicSetup,
        auth: SubsonicAuth,
        rejection_hook: Option<crate::ScrobbleRejectionHook>,
    ) -> Option<Self> {
        (!setup.server_url.is_empty() && !setup.username.trim().is_empty() && !auth.is_blank())
            .then_some(Self {
                generation,
                setup,
                auth,
                rejection_hook,
            })
    }

    #[must_use]
    pub const fn generation(&self) -> SetupGeneration {
        self.generation
    }

    /// The hook a rejected credential reaches, when the owner installed one.
    #[must_use]
    pub(crate) fn rejection_hook(&self) -> Option<&crate::ScrobbleRejectionHook> {
        self.rejection_hook.as_ref()
    }

    #[must_use]
    pub(crate) fn server_url(&self) -> &str {
        &self.setup.server_url
    }

    /// The client a track's stream and scrobble requests go through, built from
    /// this context. `None` only for a blank setup or credential, which
    /// [`Self::new`] already refuses.
    #[must_use]
    pub(crate) fn client(&self) -> Option<mbv_subsonic::SubsonicClient> {
        mbv_subsonic::SubsonicClient::new(&self.setup.server_url, &self.setup.username, &self.auth)
            .ok()
    }
}

/// The Service player contexts one playback run carries, in one value: a new
/// Service adds a field here, not another parameter along the controller →
/// submit → run → [`prepare_source`] chain.
pub(crate) struct ServiceContexts {
    /// The Player's live Audiobookshelf context, shared by `Arc` so a Queue
    /// credential installed after a live audio run starts (e.g., Subsonic ->
    /// ABS) reaches the next prepared slot.
    pub(crate) audiobookshelf: Arc<Mutex<Option<AudiobookshelfPlayerContext>>>,
    /// The Player's live Subsonic context, shared by `Arc` instead of copied at
    /// cold-start time, so a credential change or a server replacement reaches
    /// a slot the run prepares afterwards (add-subsonic-service review). The
    /// run is synchronous: read it at slot-preparation time and drop the guard.
    pub(crate) subsonic: Arc<Mutex<Option<SubsonicPlayerContext>>>,
    /// The Filesystem folders a local file plays from, shared by `Arc` so the
    /// Owner's folder list, when it changes, reaches the next track the run
    /// prepares (PR 1174 review). Read it at preparation time.
    pub(crate) filesystem_folders: Arc<Mutex<Vec<PathBuf>>>,
}

impl ServiceContexts {
    pub(crate) const fn new(
        audiobookshelf: Arc<Mutex<Option<AudiobookshelfPlayerContext>>>,
        subsonic: Arc<Mutex<Option<SubsonicPlayerContext>>>,
        filesystem_folders: Arc<Mutex<Vec<PathBuf>>>,
    ) -> Self {
        Self {
            audiobookshelf,
            subsonic,
            filesystem_folders,
        }
    }
}

pub(crate) struct PreparedSource {
    pub(crate) url: String,
    /// Options applied to every source `loadfile` (the per-file bearer header
    /// for direct Audiobookshelf sources); empty for plain Emby/Feed sources.
    pub(crate) mpv_options: Vec<String>,
    pub(crate) start_seconds: f64,
    /// Remaining sources appended after `url` to project a book's audio files
    /// as one continuous merged timeline.
    pub(super) book_extra_sources: Vec<AudiobookshelfAudioSource>,
    /// Whether this source is projected as a merged multi-file timeline
    /// (books) rather than a single `loadfile`.
    pub(super) merged_timeline: bool,
    lifecycle: Option<PreparedLifecycle>,
    /// Whether `url` carries a credential in its query string: a Subsonic
    /// stream's token, salt, and user. mpv names the URL it fails to open in its
    /// log lines, so such a source's log lines are dropped as a session's are.
    credential_in_url: bool,
}

impl PreparedSource {
    fn plain(
        item: &QueueItem,
        source: mbv_queue::MpvUrlSource<'_>,
        server_url: &str,
        token: &str,
    ) -> Self {
        Self {
            url: mpv_url_for_queue_item(source, server_url, token),
            mpv_options: Vec::new(),
            start_seconds: resume_start_pos(item),
            book_extra_sources: Vec::new(),
            merged_timeline: false,
            lifecycle: None,
            credential_in_url: false,
        }
    }

    pub(crate) fn override_jump_resume(&mut self, item: &QueueItem, resume_ticks: Option<i64>) {
        match resume_source(item) {
            // The session position is already baked into the prepared source.
            // A jump's target is never a replacement's start slot either: the
            // `Handoff` override is one-time at the replacement's own start
            // (queue-handoff-and-take design D4), and `resume_source` derives
            // no `Handoff`, so the arm only keeps the match total.
            ResumeSource::Session | ResumeSource::Handoff(_) => {}
            // Every other source applies the owner's ticks, or the beginning.
            ResumeSource::Server | ResumeSource::Local | ResumeSource::Beginning => {
                self.start_seconds = resume_ticks.map_or(0.0, mbv_emby_model::ticks_to_seconds);
            }
        }
    }

    /// The one-time start override of a queue replacement that carries a start
    /// position (queue-handoff-and-take design D4): the carried position
    /// replaces what the per-medium source baked in, with no one-percent gate.
    pub(super) fn override_start_seconds(&mut self, seconds: f64) {
        self.start_seconds = seconds;
    }

    /// Options for the first source load (title, resume start, per-file
    /// header). For a merged timeline the resume start is omitted here and
    /// applied as an absolute seek after loading, so the position is
    /// unambiguous across the whole book.
    pub(super) fn mpv_load_options(&self, item: &QueueItem) -> String {
        let mut options = vec![mpv_title_opt(&item.display_name())];
        if self.start_seconds > 0.0 && !self.merged_timeline {
            options.push(format!("start={}", self.start_seconds));
        }
        options.extend(self.mpv_options.iter().cloned());
        options.join(",")
    }

    /// Header-only options for appended merged-timeline sources (no title,
    /// no resume start).
    pub(super) fn extra_source_options(&self) -> String {
        self.mpv_options.join(",")
    }

    pub(super) fn close(&mut self, current_time: f64) {
        if let Some(lifecycle) = self.lifecycle.as_mut() {
            lifecycle.close(mbv_emby_model::saturating_i64_from_f64(
                current_time.max(0.0) * mbv_emby_model::TICKS_PER_SECOND_F64,
            ));
        }
        self.lifecycle = None;
    }

    pub(super) fn take_lifecycle(&mut self) -> Option<PreparedLifecycle> {
        self.lifecycle.take()
    }

    /// Whether mpv's log lines must not be forwarded while this source plays:
    /// a playback session, or a URL that carries a credential.
    pub(super) fn has_sensitive_source(&self) -> bool {
        self.lifecycle.is_some() || self.credential_in_url
    }
}

pub(super) fn prepare_source(
    item: &QueueItem,
    server_url: &str,
    token: &str,
    contexts: &ServiceContexts,
) -> Result<PreparedSource, AudiobookshelfError> {
    match item {
        QueueItem::Audiobookshelf(AudiobookshelfItem::Episode(episode)) => {
            let context = contexts.audiobookshelf.lock().unwrap().clone();
            prepare_episode_source(episode, context.as_ref())
        }
        QueueItem::Audiobookshelf(AudiobookshelfItem::Book(book)) => {
            let context = contexts.audiobookshelf.lock().unwrap().clone();
            prepare_book_source(book, context.as_ref())
        }
        QueueItem::Emby(emby) => Ok(PreparedSource::plain(
            item,
            MpvUrlSource::Emby(emby),
            server_url,
            token,
        )),
        QueueItem::Feed(entry) => Ok(PreparedSource::plain(
            item,
            MpvUrlSource::Feed(entry),
            server_url,
            token,
        )),
        // A Twitch item plays through mpv's built-in yt-dlp hook, so it is a
        // plain source like Emby and Feed (design D3).
        QueueItem::Twitch(twitch) => Ok(PreparedSource::plain(
            item,
            MpvUrlSource::Twitch(twitch),
            server_url,
            token,
        )),
        // A track's stream URL comes from the Player owner's Subsonic setup,
        // built with a new salt each time the slot is prepared (design D11).
        QueueItem::Subsonic(track) => {
            prepare_subsonic_source(item, track, contexts.subsonic.lock().unwrap().as_ref())
        }
        // A Filesystem track plays the file at its path on the machine that
        // holds it, and the share URL it carries elsewhere (design D6).
        QueueItem::Filesystem(track) => prepare_filesystem_source(item, track, contexts),
    }
}

/// A Filesystem track's source: the file on this machine, or the share the
/// machine that holds it serves. A target that resolves to neither is a load
/// failure that names the track, so the caller's failed-load report names what
/// could not be fetched (design D6). The folders are read now, so a folder the
/// Owner removed since the run started plays no local file (PR 1174 review).
fn prepare_filesystem_source(
    item: &QueueItem,
    track: &FilesystemQueueItem,
    contexts: &ServiceContexts,
) -> Result<PreparedSource, AudiobookshelfError> {
    let this_machine = mbv_filesystem::this_machine();
    let folders = contexts.filesystem_folders.lock().unwrap().clone();
    match mbv_filesystem::play_target(track, &this_machine, &folders) {
        Some(PlayTarget::File(path)) => Ok(PreparedSource {
            url: path.to_string_lossy().into_owned(),
            mpv_options: Vec::new(),
            start_seconds: resume_start_pos(item),
            book_extra_sources: Vec::new(),
            merged_timeline: false,
            lifecycle: None,
            // A local path carries no credential.
            credential_in_url: false,
        }),
        // A share URL carries its token, and mpv names the URL it fails to open
        // in its log lines, so this source's log lines are dropped.
        Some(PlayTarget::Url(share)) => Ok(PreparedSource {
            url: share.url,
            mpv_options: Vec::new(),
            start_seconds: resume_start_pos(item),
            book_extra_sources: Vec::new(),
            merged_timeline: false,
            lifecycle: None,
            credential_in_url: true,
        }),
        None => Err(AudiobookshelfError::from_message(
            AudiobookshelfFailureClass::Unavailable,
            format!("the Filesystem track {} is not playable here", track.title),
        )),
    }
}

/// A Subsonic track's source: the raw stream URL of the track, built from the
/// owner's setup and credential. A password credential makes a new salt for the
/// request; a token credential sends its fixed pair. It starts at 0 because a
/// track keeps no resume position: the one per-kind decision (`resume_source`)
/// puts it at the beginning (design D11), so `resume_start_pos` yields 0 here.
fn prepare_subsonic_source(
    item: &QueueItem,
    track: &SubsonicQueueItem,
    context: Option<&SubsonicPlayerContext>,
) -> Result<PreparedSource, AudiobookshelfError> {
    // A Subsonic failure must not surface as Audiobookshelf, so the message
    // names Subsonic even though the shared path carries this crate's error
    // type.
    let context = context.ok_or_else(|| {
        AudiobookshelfError::from_message(
            AudiobookshelfFailureClass::Unavailable,
            "no Subsonic server is connected",
        )
    })?;
    Ok(PreparedSource {
        url: mbv_subsonic::stream_url(
            &context.setup.server_url,
            &context.setup.username,
            &context.auth,
            &track.track_id,
        ),
        mpv_options: Vec::new(),
        start_seconds: resume_start_pos(item),
        book_extra_sources: Vec::new(),
        merged_timeline: false,
        lifecycle: None,
        credential_in_url: true,
    })
}

fn prepare_episode_source(
    episode: &AudiobookshelfQueueItem,
    context: Option<&AudiobookshelfPlayerContext>,
) -> Result<PreparedSource, AudiobookshelfError> {
    let context = context
        .ok_or_else(|| AudiobookshelfError::from_class(AudiobookshelfFailureClass::Unavailable))?;
    let client = AudiobookshelfClient::new(&context.setup.server_url)?;
    let session = client.create_playback_session_bounded(
        &context.credential,
        &context.device_id,
        &episode.library_item_id,
        &episode.episode_id,
        false,
        AudiobookshelfClient::REQUEST_HARD_BOUND,
    )?;
    let start_seconds =
        session_start_seconds(session.current_time_seconds, session.duration_seconds);
    let mut prepared = PreparedSource {
        url: session.source.url,
        mpv_options: Vec::new(),
        start_seconds,
        book_extra_sources: Vec::new(),
        merged_timeline: false,
        credential_in_url: false,
        lifecycle: Some(PreparedLifecycle::Episode(
            AudiobookshelfPlaybackLifecycle::new(
                context.generation,
                client.clone(),
                context.credential.clone(),
                session.id,
                episode.library_item_id.clone(),
                Some(episode.episode_id.clone()),
                start_seconds,
                session.duration_seconds,
                context.progress_updates.clone(),
            ),
        )),
    };
    match session.source.method {
        AudiobookshelfSourceMethod::Direct => {
            let header = format!("Authorization: Bearer {}", context.credential);
            prepared
                .mpv_options
                .push(format!("http-header-fields=%{}%{header}", header.len()));
        }
        AudiobookshelfSourceMethod::Hls => {
            if let Err(error) = client
                .wait_for_hls_ready_bounded(&prepared.url, AudiobookshelfClient::HLS_READY_BOUND)
            {
                prepared.close(0.0);
                return Err(error);
            }
        }
    }
    Ok(prepared)
}

fn prepare_book_source(
    book: &AudiobookshelfBookQueueItem,
    context: Option<&AudiobookshelfPlayerContext>,
) -> Result<PreparedSource, AudiobookshelfError> {
    let context = context
        .ok_or_else(|| AudiobookshelfError::from_class(AudiobookshelfFailureClass::Unavailable))?;
    let client = AudiobookshelfClient::new(&context.setup.server_url)?;
    let session = client.create_book_playback_session_bounded(
        &context.credential,
        &context.device_id,
        &book.library_item_id,
        false,
        AudiobookshelfClient::REQUEST_HARD_BOUND,
    )?;
    let mut sources = session.sources;
    let first = sources
        .drain(..1)
        .next()
        .ok_or_else(|| AudiobookshelfError::from_class(AudiobookshelfFailureClass::Protocol))?;
    let first_method = first.method;
    let start_seconds =
        session_start_seconds(session.current_time_seconds, session.duration_seconds);
    let mut prepared = PreparedSource {
        url: first.url,
        mpv_options: Vec::new(),
        start_seconds,
        book_extra_sources: sources,
        merged_timeline: true,
        credential_in_url: false,
        lifecycle: Some(PreparedLifecycle::Book(
            AudiobookshelfBookPlaybackLifecycle::new(
                context.generation,
                client.clone(),
                context.credential.clone(),
                session.id,
                book.library_item_id.clone(),
                None,
                start_seconds,
                session.duration_seconds,
                context.book_progress_updates.clone(),
            ),
        )),
    };
    match first_method {
        AudiobookshelfSourceMethod::Direct => {
            let header = format!("Authorization: Bearer {}", context.credential);
            prepared
                .mpv_options
                .push(format!("http-header-fields=%{}%{header}", header.len()));
        }
        AudiobookshelfSourceMethod::Hls => {
            for source in std::iter::once(&prepared.url)
                .chain(prepared.book_extra_sources.iter().map(|s| &s.url))
            {
                if let Err(error) =
                    client.wait_for_hls_ready_bounded(source, AudiobookshelfClient::HLS_READY_BOUND)
                {
                    prepared.close(0.0);
                    return Err(error);
                }
            }
        }
    }
    Ok(prepared)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn player_context_debug_redacts_credential() {
        let Some(context) = AudiobookshelfPlayerContext::new(
            SetupGeneration::default(),
            AudiobookshelfSetup::new("http://abs:13378"),
            "abs-secret-credential".to_string(),
            "device-1".to_string(),
        ) else {
            panic!("valid context");
        };
        let rendered = format!("{context:?}");
        assert!(rendered.contains("AudiobookshelfPlayerContext"));
        assert!(!rendered.contains("abs-secret-credential"));
    }

    /// One track to prepare: the identity its stream URL has to carry.
    fn track() -> QueueItem {
        QueueItem::Subsonic(Box::new(SubsonicQueueItem {
            library_id: "music".into(),
            group_id: String::new(),
            album_id: "album-1".into(),
            track_id: "track-1".into(),
            title: "Song".into(),
            artist: "Artist".into(),
            album: "Album".into(),
            duration_secs: 210,
            cover_id: None,
            suffix: Some("flac".into()),
        }))
    }

    fn subsonic_context() -> SubsonicPlayerContext {
        let Some(context) = SubsonicPlayerContext::new(
            SetupGeneration::default(),
            SubsonicSetup::new("https://music.example.test", "alice"),
            SubsonicAuth::Password("subsonic-secret-credential".to_string()),
            None,
        ) else {
            panic!("valid context");
        };
        context
    }

    fn prepare_track() -> PreparedSource {
        let contexts = ServiceContexts::new(
            Arc::new(Mutex::new(None)),
            Arc::new(Mutex::new(Some(subsonic_context()))),
            Arc::new(Mutex::new(Vec::new())),
        );
        prepare_source(&track(), "", "", &contexts)
            .expect("a track prepares from the owner's setup")
    }

    /// The `s` query value of a prepared URL.
    fn salt_of(url: &str) -> String {
        url.split("&s=")
            .nth(1)
            .and_then(|rest| rest.split('&').next())
            .expect("a salted URL")
            .to_string()
    }

    /// Contract: a Subsonic track prepares as the server's stored file, from
    /// its beginning, with the password absent from the URL (design D11).
    #[test]
    fn subsonic_source_streams_the_stored_file_from_its_beginning() {
        let prepared = prepare_track();
        assert!(prepared.url.contains("/rest/stream.view?"));
        assert!(prepared.url.contains("id=track-1"));
        assert!(prepared.url.contains("format=raw"));
        assert_eq!(prepared.start_seconds, 0.0);
        assert!(!prepared.url.contains("subsonic-secret-credential"));
    }

    /// Contract: a Subsonic stream's URL carries a credential, so its mpv log
    /// lines are dropped as an Audiobookshelf session's are (the mpv log path
    /// names the URL it fails to open).
    #[test]
    fn subsonic_source_suppresses_mpv_log_lines() {
        assert!(prepare_track().has_sensitive_source());
    }

    /// Contract: each preparation makes a new salt, so a token is never
    /// replayed (design D5, D11).
    #[test]
    fn two_prepared_sources_carry_different_salts() {
        assert_ne!(
            salt_of(&prepare_track().url),
            salt_of(&prepare_track().url),
            "a fresh salt per preparation"
        );
    }

    /// Contract: a Subsonic track without the owner's Subsonic context fails
    /// with a message that names Subsonic, never Audiobookshelf's generic
    /// text.
    #[test]
    fn subsonic_track_without_context_fails_naming_subsonic() {
        let contexts = ServiceContexts::new(
            Arc::new(Mutex::new(None)),
            Arc::new(Mutex::new(None)),
            Arc::new(Mutex::new(Vec::new())),
        );
        let Err(error) = prepare_source(&track(), "", "", &contexts) else {
            panic!("a track without a Subsonic context fails");
        };
        assert_eq!(error.to_string(), "no Subsonic server is connected");
    }

    #[test]
    fn subsonic_context_debug_redacts_its_credential() {
        let rendered = format!("{:?}", subsonic_context());
        assert!(rendered.contains("SubsonicPlayerContext"));
        assert!(!rendered.contains("subsonic-secret-credential"));
    }

    /// One Filesystem track: it says another machine holds its file, so no test
    /// reads this host's disk, and carries a share when `share` is set.
    fn filesystem_track(share: Option<&str>) -> QueueItem {
        QueueItem::Filesystem(Box::new(FilesystemQueueItem {
            origin: "machine-1".into(),
            library: "/music".into(),
            path: "Album/01 - Track.flac".into(),
            title: "01 - Track".into(),
            artist: "Artist".into(),
            album: "Album".into(),
            duration_secs: Some(200),
            extension: "flac".into(),
            share: share.map(|url| mbv_queue::FilesystemShare { url: url.into() }),
        }))
    }

    fn no_contexts() -> ServiceContexts {
        ServiceContexts::new(
            Arc::new(Mutex::new(None)),
            Arc::new(Mutex::new(None)),
            Arc::new(Mutex::new(Vec::new())),
        )
    }

    /// Contract: spec `filesystem-playback` *A failed fetch of a shared track is
    /// reported* — a track with neither a file here nor a share is a load
    /// failure that names the track, so the failed-load report names what could
    /// not be fetched (design D6).
    #[test]
    fn a_filesystem_track_with_no_play_target_fails_naming_the_track() {
        let Err(error) = prepare_source(&filesystem_track(None), "", "", &no_contexts()) else {
            panic!("a track with neither a file nor a share fails");
        };
        assert_eq!(
            error.to_string(),
            "the Filesystem track 01 - Track is not playable here"
        );
    }

    /// Contract: spec `filesystem-playback` *An owner plays the file on its
    /// machine and the share elsewhere* — a shared track plays its share URL
    /// from its beginning, and its token stays out of the mpv log lines
    /// (design D6).
    #[test]
    fn a_shared_filesystem_track_plays_its_url_and_suppresses_mpv_log_lines() {
        let prepared = prepare_source(
            &filesystem_track(Some("http://192.168.1.5:41234/fs/0a1b2c3d4e5f6071")),
            "",
            "",
            &no_contexts(),
        )
        .expect("a shared track prepares from its share");
        assert_eq!(prepared.url, "http://192.168.1.5:41234/fs/0a1b2c3d4e5f6071");
        assert_eq!(prepared.start_seconds, 0.0);
        assert!(prepared.has_sensitive_source());
    }
}
