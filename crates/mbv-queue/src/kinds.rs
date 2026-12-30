/// Media kind of a feed subscription, declared by the user in
/// `[[feeds]]` config entries. The stored kind is the default for the
/// subscription; per-entry kind can be refined from the enclosure MIME
/// at parse time (#471). Not currently used for routing — only for
/// display and future refinement (#472).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "lowercase")]
pub enum FeedKind {
    Audio,
    Video,
}

impl Default for FeedKind {
    /// Absent/unparseable `kind` values default to Video (RSS video
    /// feeds predominate; MIME inference refines per entry).
    fn default() -> Self {
        FeedKind::Video
    }
}

impl FeedKind {
    /// The `kind` key as written to `config.toml` (`[[feeds]]` rows).
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            FeedKind::Audio => "audio",
            FeedKind::Video => "video",
        }
    }

    /// Parse a `kind` value from config; unknown values yield `None` so
    /// callers fall back to `FeedKind::default()`.
    #[must_use]
    pub fn parse(s: &str) -> Option<FeedKind> {
        match s.trim().to_ascii_lowercase().as_str() {
            "audio" => Some(FeedKind::Audio),
            "video" => Some(FeedKind::Video),
            _ => None,
        }
    }
}

/// Singleton Service kind identifier. Each variant represents exactly one
/// configured instance of that Service within mbv.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Hash,
    serde::Serialize,
    serde::Deserialize,
    schemars::JsonSchema,
)]
pub enum ServiceKind {
    Emby,
    /// Reserved; not yet implemented. Added now to establish the pattern
    /// and the per-Service secret path. No Audiobookshelf auth, browsing,
    /// playback, or credential logic is introduced here.
    Audiobookshelf,
    /// Reserved; the Subsonic Service identity only. Its setup, runtime, and
    /// queue items arrive in the later tasks of `add-subsonic-service`
    /// (design D9).
    Subsonic,
    /// The Filesystem Service: a Music library read from the folders the user
    /// adds. It is one Service kind because it makes queue items
    /// (`add-filesystem-service` design D3).
    Filesystem,
}

impl ServiceKind {
    /// Every Service kind, in the fixed order Emby, Audiobookshelf, Subsonic,
    /// Filesystem.
    pub const ALL: [Self; 4] = [
        Self::Emby,
        Self::Audiobookshelf,
        Self::Subsonic,
        Self::Filesystem,
    ];

    /// The name a user-facing reason gives this Service kind.
    #[must_use]
    pub fn display_name(self) -> &'static str {
        match self {
            ServiceKind::Emby => "Emby",
            ServiceKind::Audiobookshelf => "Audiobookshelf",
            ServiceKind::Subsonic => "Subsonic",
            ServiceKind::Filesystem => "Filesystem",
        }
    }

    /// Filesystem-safe name for this Service kind, used for per-Service
    /// secret file names.
    #[must_use]
    pub fn secret_name(self) -> &'static str {
        match self {
            ServiceKind::Emby => "emby",
            ServiceKind::Audiobookshelf => "audiobookshelf",
            ServiceKind::Subsonic => "subsonic",
            ServiceKind::Filesystem => "filesystem",
        }
    }
}
