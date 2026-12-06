use std::{backtrace::Backtrace, error::Error, fmt};

#[derive(Debug)]
pub struct CastError {
    kind: CastErrorKind,
    message: String,
    source: Option<Box<dyn Error + Send + Sync>>,
    backtrace: Backtrace,
}

#[derive(Debug, Clone, Copy)]
enum CastErrorKind {
    Transport(TransportKind),
    Discovery,
    Dispatch(DispatchKind),
    Worker(WorkerKind),
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum TransportKind {
    Connect,
    ReceiverPlatformConnect,
    ReceiverStatus,
    LaunchApp,
    AppTransportConnect,
    ReconnectRefused,
    Teardown,
    KeepAlive,
    Load,
    Play,
    Pause,
    Stop,
    Seek,
    SetVolume,
    SetMuted,
    Status,
    StatusNoEntries,
    NoSessionId,
}

#[derive(Debug, Clone, Copy)]
enum DispatchKind {
    FeedNoUrl,
    TwitchPageUrl,
    AudiobookshelfHls,
    AudiobookshelfBook,
    EmbyUnavailable,
    EmbyPlaybackInfo,
    AudiobookshelfUnavailable,
    AudiobookshelfSession,
    SubsonicUnavailable,
}

#[derive(Debug, Clone, Copy)]
enum WorkerKind {
    NotReady,
    ReceiverNotFound,
    NotConnected,
    Gone,
}

impl CastError {
    /// Backtrace captured when this error was created.
    #[must_use]
    pub fn backtrace(&self) -> &Backtrace {
        &self.backtrace
    }

    fn new(kind: CastErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
            source: None,
            backtrace: Backtrace::capture(),
        }
    }

    fn with_source<E>(kind: CastErrorKind, context: &str, source: E) -> Self
    where
        E: Error + Send + Sync + 'static,
    {
        Self {
            kind,
            message: format!("{context}: {source}"),
            source: Some(Box::new(source)),
            backtrace: Backtrace::capture(),
        }
    }

    pub(crate) fn transport<E>(kind: TransportKind, source: E) -> Self
    where
        E: Error + Send + Sync + 'static,
    {
        Self::with_source(CastErrorKind::Transport(kind), kind.context(), source)
    }

    #[must_use]
    pub fn status_no_entries() -> Self {
        Self::transport_message(TransportKind::StatusNoEntries)
    }

    pub(crate) fn no_session_id() -> Self {
        Self::transport_message(TransportKind::NoSessionId)
    }

    pub(crate) fn reconnect_refused() -> Self {
        Self::transport_message(TransportKind::ReconnectRefused)
    }

    fn transport_message(kind: TransportKind) -> Self {
        Self::new(CastErrorKind::Transport(kind), kind.context())
    }

    #[must_use]
    pub fn feed_no_url(title: &str) -> Self {
        Self::new(
            CastErrorKind::Dispatch(DispatchKind::FeedNoUrl),
            format!("\"{title}\" has no media URL to cast"),
        )
    }

    /// A Twitch item's URL is a page URL, not a castable media URL.
    #[must_use]
    pub fn twitch_page_url(title: &str) -> Self {
        Self::new(
            CastErrorKind::Dispatch(DispatchKind::TwitchPageUrl),
            format!("\"{title}\" is a Twitch URL and can't be cast"),
        )
    }

    pub(crate) fn audiobookshelf_hls() -> Self {
        Self::new(
            CastErrorKind::Dispatch(DispatchKind::AudiobookshelfHls),
            "Audiobookshelf HLS renditions are not castable",
        )
    }

    #[must_use]
    pub fn audiobookshelf_book(title: &str) -> Self {
        Self::new(
            CastErrorKind::Dispatch(DispatchKind::AudiobookshelfBook),
            format!("\"{title}\" is a multi-file audiobook and can't be cast"),
        )
    }

    #[must_use]
    pub fn worker_not_ready() -> Self {
        Self::new(
            CastErrorKind::Worker(WorkerKind::NotReady),
            "cast worker thread exited before reporting readiness",
        )
    }

    #[must_use]
    pub fn receiver_not_found() -> Self {
        Self::new(
            CastErrorKind::Worker(WorkerKind::ReceiverNotFound),
            "receiver not found",
        )
    }

    #[must_use]
    pub fn not_connected() -> Self {
        Self::new(
            CastErrorKind::Worker(WorkerKind::NotConnected),
            "not connected to the receiver yet",
        )
    }

    #[must_use]
    pub fn worker_gone() -> Self {
        Self::new(
            CastErrorKind::Worker(WorkerKind::Gone),
            "cast worker is gone",
        )
    }

    #[must_use]
    pub fn emby_unavailable(title: &str) -> Self {
        Self::new(
            CastErrorKind::Dispatch(DispatchKind::EmbyUnavailable),
            format!("\"{title}\" needs Emby, which isn't connected"),
        )
    }

    #[must_use]
    pub fn emby_playback_info<E>(source: E) -> Self
    where
        E: Error + Send + Sync + 'static,
    {
        Self {
            kind: CastErrorKind::Dispatch(DispatchKind::EmbyPlaybackInfo),
            message: source.to_string(),
            source: Some(Box::new(source)),
            backtrace: Backtrace::capture(),
        }
    }

    #[must_use]
    pub fn audiobookshelf_unavailable(title: &str) -> Self {
        Self::new(
            CastErrorKind::Dispatch(DispatchKind::AudiobookshelfUnavailable),
            format!("\"{title}\" needs Audiobookshelf, which isn't connected"),
        )
    }

    /// A track's Cast source is built from the owner's Subsonic setup, which
    /// the Cast resolve does not carry (add-subsonic-service task 7.4).
    #[must_use]
    pub fn subsonic_unavailable(title: &str) -> Self {
        Self::new(
            CastErrorKind::Dispatch(DispatchKind::SubsonicUnavailable),
            format!("\"{title}\" needs Subsonic, which isn't connected"),
        )
    }

    #[must_use]
    pub fn audiobookshelf_session<E>(title: &str, source: E) -> Self
    where
        E: Error + Send + Sync + 'static,
    {
        Self {
            kind: CastErrorKind::Dispatch(DispatchKind::AudiobookshelfSession),
            message: format!("\"{title}\" Audiobookshelf session failed: {source}"),
            source: Some(Box::new(source)),
            backtrace: Backtrace::capture(),
        }
    }

    #[must_use]
    pub fn kind_name(&self) -> &'static str {
        self.kind.kind_name()
    }
}

impl CastErrorKind {
    fn kind_name(self) -> &'static str {
        match self {
            Self::Transport(kind) => kind.kind_name(),
            Self::Discovery => "cast.discovery",
            Self::Dispatch(kind) => kind.kind_name(),
            Self::Worker(kind) => kind.kind_name(),
        }
    }
}

impl TransportKind {
    fn context(self) -> &'static str {
        match self {
            Self::Connect => "cast connect failed",
            Self::ReceiverPlatformConnect => "cast receiver-platform connect failed",
            Self::ReceiverStatus => "cast receiver get_status failed",
            Self::LaunchApp => "cast launch_app failed",
            Self::AppTransportConnect => "cast app-transport connect failed",
            Self::ReconnectRefused => {
                "cast reconnect refused: another receiver application is running"
            }
            Self::Teardown => "cast teardown failed",
            Self::KeepAlive => "cast keep_alive failed",
            Self::Load => "cast load failed",
            Self::Play => "cast play failed",
            Self::Pause => "cast pause failed",
            Self::Stop => "cast stop failed",
            Self::Seek => "cast seek failed",
            Self::SetVolume => "cast set_volume failed",
            Self::SetMuted => "cast set_muted failed",
            Self::Status => "cast get_status failed",
            Self::StatusNoEntries => "cast get_status returned no entries",
            Self::NoSessionId => "cast command failed: nothing loaded yet",
        }
    }

    fn kind_name(self) -> &'static str {
        match self {
            Self::Connect => "cast.connect",
            Self::ReceiverPlatformConnect => "cast.receiver_platform_connect",
            Self::ReceiverStatus => "cast.receiver_status",
            Self::LaunchApp => "cast.launch_app",
            Self::AppTransportConnect => "cast.app_transport_connect",
            Self::ReconnectRefused => "cast.reconnect_refused",
            Self::Teardown => "cast.teardown",
            Self::KeepAlive => "cast.keep_alive",
            Self::Load => "cast.load",
            Self::Play => "cast.play",
            Self::Pause => "cast.pause",
            Self::Stop => "cast.stop",
            Self::Seek => "cast.seek",
            Self::SetVolume => "cast.set_volume",
            Self::SetMuted => "cast.set_muted",
            Self::Status => "cast.status",
            Self::StatusNoEntries => "cast.status_no_entries",
            Self::NoSessionId => "cast.no_session_id",
        }
    }
}

impl DispatchKind {
    fn kind_name(self) -> &'static str {
        match self {
            Self::FeedNoUrl => "cast.feed_no_url",
            Self::TwitchPageUrl => "cast.twitch_page_url",
            Self::AudiobookshelfHls => "cast.audiobookshelf_hls",
            Self::AudiobookshelfBook => "cast.audiobookshelf_book",
            Self::EmbyUnavailable => "cast.emby_unavailable",
            Self::EmbyPlaybackInfo => "cast.emby_playback_info",
            Self::AudiobookshelfUnavailable => "cast.audiobookshelf_unavailable",
            Self::AudiobookshelfSession => "cast.audiobookshelf_session",
            Self::SubsonicUnavailable => "cast.subsonic_unavailable",
        }
    }
}

impl WorkerKind {
    fn kind_name(self) -> &'static str {
        match self {
            Self::NotReady => "cast.worker_not_ready",
            Self::ReceiverNotFound => "cast.receiver_not_found",
            Self::NotConnected => "cast.not_connected",
            Self::Gone => "cast.worker_gone",
        }
    }
}

impl fmt::Display for CastError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl From<mdns_sd::Error> for CastError {
    fn from(source: mdns_sd::Error) -> Self {
        Self {
            kind: CastErrorKind::Discovery,
            message: source.to_string(),
            source: Some(Box::new(source)),
            backtrace: Backtrace::capture(),
        }
    }
}

impl Error for CastError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.source
            .as_deref()
            .map(|source| source as &(dyn Error + 'static))
    }
}
