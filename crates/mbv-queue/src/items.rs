use super::SlotProgress;
use mbv_emby_model::EmbyItem;

#[doc(inline)]
pub use super::audiobookshelf::{
    AudiobookshelfBookQueueItem, AudiobookshelfItem, AudiobookshelfQueueItem,
};
#[doc(inline)]
pub use super::filesystem::{FilesystemQueueItem, FilesystemShare};
#[doc(inline)]
pub use super::subsonic::SubsonicQueueItem;
#[doc(inline)]
pub use super::twitch::TwitchItem;

// ---------------------------------------------------------------------------
// Content identity — typed provider-qualified identity, avoiding formatted
// string matching like `format!("abs:{}:{}", lib, ep)`.
// ---------------------------------------------------------------------------

#[derive(
    Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(tag = "provider", content = "value")]
pub enum QueueItemContentId {
    Emby(String),
    Feed(String),
    Audiobookshelf {
        library_item_id: String,
        episode_id: String,
    },
    AudiobookshelfBook {
        library_item_id: String,
    },
    Twitch(String),
    Subsonic {
        library_id: String,
        track_id: String,
    },
    Filesystem {
        origin: String,
        library: String,
        path: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum QueueItemKind {
    Emby,
    Feed,
    Audiobookshelf,
    AudiobookshelfBook,
    Twitch,
    Subsonic,
    Filesystem,
}

// ---------------------------------------------------------------------------
// Now-playing title parts — typed, colour-free presentation metadata for the
// playback panel's title row: the item's own title part plus an optional
// context part naming the container it came from. Roles are closed; the
// painter resolves a role to a colour, never the producer.
// ---------------------------------------------------------------------------

/// The closed role a now-playing title part plays: the item's own name
/// (`Title`) or the container it came from (`Context`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PlaybackTitlePartRole {
    /// The item's own name: episode name, track name, entry title, ... .
    Title,
    /// The container the item came from: series, artist, show, subscription.
    Context,
}

/// One part of a now-playing title: its text and the closed role it plays.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaybackTitlePart {
    pub role: PlaybackTitlePartRole,
    pub text: String,
}

/// The now-playing title parts for a queue item: the item's own title part,
/// plus the optional context part naming the container it came from. Media
/// types with no container — and media types whose container name is absent
/// — carry the title part alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaybackTitleParts {
    pub title: PlaybackTitlePart,
    pub context: Option<PlaybackTitlePart>,
}

impl PlaybackTitleParts {
    pub(super) fn single(title: impl Into<String>) -> Self {
        PlaybackTitleParts {
            title: PlaybackTitlePart {
                role: PlaybackTitlePartRole::Title,
                text: title.into(),
            },
            context: None,
        }
    }

    pub(super) fn two(title: impl Into<String>, context: impl Into<String>) -> Self {
        let mut parts = Self::single(title);
        parts.context = Some(PlaybackTitlePart {
            role: PlaybackTitlePartRole::Context,
            text: context.into(),
        });
        parts
    }
}

pub(super) fn duration_ticks_as_i64(ticks: u64) -> i64 {
    // Preserve the persisted queue's existing two's-complement wrap semantics.
    i64::from_ne_bytes(ticks.to_ne_bytes())
}

/// Whole seconds as ticks, saturating rather than wrapping: a server-reported
/// length is never trusted to be small.
pub(super) fn duration_ticks_from_secs(seconds: u64) -> i64 {
    i64::try_from(seconds)
        .unwrap_or(i64::MAX)
        .saturating_mul(mbv_emby_model::TICKS_PER_SECOND)
}

/// A reported length in ticks, and `None` when the item reports no length: a
/// zero or negative count is no length.
pub(super) fn reported_ticks(ticks: i64) -> Option<u64> {
    u64::try_from(ticks).ok().filter(|ticks| *ticks > 0)
}

// ---------------------------------------------------------------------------
// FeedEntry — identity, playback, and resume fields for RSS/podcast/YouTube
// items. Identity (`feed_id`) and progress (`position_ticks`, `played`) are
// serde-defaulted so old queue payloads and ctrl snapshots remain loadable.
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
pub struct FeedEntry {
    pub guid: String,
    pub title: String,
    pub enclosure_url: Option<String>,
    pub link: Option<String>,
    pub mime_type: Option<String>,
    pub duration_ticks: Option<u64>,
    /// Publish time in unix seconds UTC (RSS `pubDate` / Atom
    /// `published`/`updated`), for the "All" group's newest-first sort.
    /// Missing dates sort last. `#[serde(default)]` keeps old
    /// `queue_state.json` files (pre-#471) loading.
    #[serde(default)]
    pub pub_date_secs: Option<u64>,
    /// Subscription's `FeedKind` carried into the queued snapshot. Canonical
    /// media kind when enclosure MIME is absent or unrecognized; enclosure MIME
    /// refines it when recognized. `None` means unknown — legacy
    /// persisted/wire data that predates this field.
    #[serde(default)]
    pub feed_kind: Option<crate::FeedKind>,
    /// Stable feed identity for the keyed feed-entry state store (#492).
    /// Set to the normalized subscription URL at fetch time. `None` means
    /// the entry cannot address the store (legacy or identity-less) and
    /// playback falls through to stateless behavior.
    #[serde(default)]
    pub feed_id: Option<String>,
    /// Playback position in ticks. Zero means start from the beginning
    /// (or the entry was marked played with position reset).
    #[serde(default)]
    pub position_ticks: i64,
    /// Whether the entry has been played to completion (known-runtime EOF
    /// or stop ≥ 95%). Played entries with position zero replay from start.
    #[serde(default)]
    pub played: bool,
    /// Thumbnail or artwork URL declared by the feed entry (e.g.
    /// `<media:thumbnail>`, `<itunes:image>`) or inherited from the feed's
    /// channel/feed-level image when the entry declares none. `#[serde(default)]`
    /// keeps persisted and wire payloads that predate this field loadable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image_url: Option<String>,
}

impl FeedEntry {
    /// The best playable URL: enclosure first, then link as fallback.
    #[must_use]
    pub fn primary_source(&self) -> Option<&str> {
        self.enclosure_url.as_deref().or(self.link.as_deref())
    }
}

// ---------------------------------------------------------------------------
// QueueItem — enum wrapping the three item kinds the playback queue can hold.
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub enum QueueItem {
    Emby(Box<EmbyItem>),
    Feed(FeedEntry),
    Audiobookshelf(AudiobookshelfItem),
    Twitch(TwitchItem),
    Subsonic(Box<SubsonicQueueItem>),
    Filesystem(Box<FilesystemQueueItem>),
}

/// A queued source that can be resolved directly to an mpv URL.
#[derive(Debug, Clone, Copy)]
pub enum MpvUrlSource<'a> {
    Emby(&'a EmbyItem),
    Feed(&'a FeedEntry),
    Twitch(&'a TwitchItem),
}

// Serialize through the original flat internally-tagged representation. This
// preserves both the legacy discriminator and the inner fields' wire order.
// The `JsonSchema` derive mirrors the same serde shape: `QueueItem`'s manual
// impl delegates to it (ctrl-protocol-conformance design D3).
#[derive(serde::Serialize, schemars::JsonSchema)]
#[serde(tag = "kind")]
enum QueueItemSerialize<'a> {
    #[serde(rename = "Emby")]
    Emby(&'a EmbyItem),
    #[serde(rename = "Feed")]
    Feed(&'a FeedEntry),
    #[serde(rename = "Audiobookshelf")]
    Audiobookshelf(&'a AudiobookshelfQueueItem),
    #[serde(rename = "AudiobookshelfBook")]
    AudiobookshelfBook(&'a AudiobookshelfBookQueueItem),
    #[serde(rename = "Twitch")]
    Twitch(&'a TwitchItem),
    #[serde(rename = "Subsonic")]
    Subsonic(&'a SubsonicQueueItem),
    #[serde(rename = "Filesystem")]
    Filesystem(&'a FilesystemQueueItem),
}

impl schemars::JsonSchema for QueueItem {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "QueueItem".into()
    }

    /// The emitted wire shape only: internally tagged by `kind`, with the
    /// payload flattened into the same object — delegated to the derived
    /// schema of `QueueItemSerialize` so the kind table is declared once
    /// (ctrl-protocol-conformance design D3). The permissive decode path (a
    /// legacy bare `EmbyItem` with no `kind`) stays a decode tolerance,
    /// never a schema variant.
    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        <QueueItemSerialize<'static> as schemars::JsonSchema>::json_schema(generator)
    }
}

impl serde::Serialize for QueueItem {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        let proxy = match self {
            Self::Emby(item) => QueueItemSerialize::Emby(item),
            Self::Feed(item) => QueueItemSerialize::Feed(item),
            Self::Audiobookshelf(AudiobookshelfItem::Episode(item)) => {
                QueueItemSerialize::Audiobookshelf(item)
            }
            Self::Audiobookshelf(AudiobookshelfItem::Book(item)) => {
                QueueItemSerialize::AudiobookshelfBook(item)
            }
            Self::Twitch(item) => QueueItemSerialize::Twitch(item),
            Self::Subsonic(item) => QueueItemSerialize::Subsonic(item),
            Self::Filesystem(item) => QueueItemSerialize::Filesystem(item),
        };
        proxy.serialize(serializer)
    }
}

/// Custom deserializer for `QueueItem` that accepts both the tagged form
/// (with `kind` discriminators) and legacy bare `EmbyItem` objects (no `kind`
/// field). This preserves backward compatibility with older queue state.
impl<'de> serde::Deserialize<'de> for QueueItem {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        use serde::de;

        let value = serde_json::Value::deserialize(deserializer)?;

        if let Some(kind) = value.get("kind").and_then(|k| k.as_str()) {
            return match kind {
                "Emby" => {
                    let item = EmbyItem::deserialize(value).map_err(de::Error::custom)?;
                    Ok(QueueItem::Emby(Box::new(item)))
                }
                "Feed" => {
                    let entry = FeedEntry::deserialize(value).map_err(de::Error::custom)?;
                    Ok(QueueItem::Feed(entry))
                }
                "Audiobookshelf" => {
                    let item =
                        AudiobookshelfQueueItem::deserialize(value).map_err(de::Error::custom)?;
                    Ok(QueueItem::Audiobookshelf(AudiobookshelfItem::Episode(item)))
                }
                "AudiobookshelfBook" => {
                    let item = AudiobookshelfBookQueueItem::deserialize(value)
                        .map_err(de::Error::custom)?;
                    Ok(QueueItem::Audiobookshelf(AudiobookshelfItem::Book(item)))
                }
                "Twitch" => {
                    let item = TwitchItem::deserialize(value).map_err(de::Error::custom)?;
                    Ok(QueueItem::Twitch(item))
                }
                "Subsonic" => {
                    let item = SubsonicQueueItem::deserialize(value).map_err(de::Error::custom)?;
                    Ok(QueueItem::Subsonic(Box::new(item)))
                }
                "Filesystem" => {
                    let item =
                        FilesystemQueueItem::deserialize(value).map_err(de::Error::custom)?;
                    Ok(QueueItem::Filesystem(Box::new(item)))
                }
                other => Err(de::Error::unknown_variant(
                    other,
                    &[
                        "Emby",
                        "Feed",
                        "Audiobookshelf",
                        "AudiobookshelfBook",
                        "Twitch",
                        "Subsonic",
                        "Filesystem",
                    ],
                )),
            };
        }

        // Legacy fallback: bare EmbyItem object (no `kind` field)
        let item = EmbyItem::deserialize(value).map_err(de::Error::custom)?;
        Ok(QueueItem::Emby(Box::new(item)))
    }
}

impl QueueItem {
    #[must_use]
    pub fn mpv_url_source(&self) -> Option<MpvUrlSource<'_>> {
        match self {
            Self::Emby(item) => Some(MpvUrlSource::Emby(item)),
            Self::Feed(entry) => Some(MpvUrlSource::Feed(entry)),
            Self::Twitch(item) => Some(MpvUrlSource::Twitch(item)),
            // The Player owner builds each of these sources from its own
            // setup, so none reaches mpv as a URL from here: a Filesystem
            // track prepares as the file on the machine that holds it or as
            // the share URL (design D6).
            Self::Audiobookshelf(_) | Self::Subsonic(_) | Self::Filesystem(_) => None,
        }
    }

    /// True when the Player owner builds this item's source when its slot
    /// becomes active — a fresh Subsonic stream request, or an opened
    /// Audiobookshelf session — rather than baking a direct mpv URL at
    /// submission. A run holding one plays through the active-file
    /// projection, whose per-slot preparation rebuilds that source.
    #[must_use]
    pub fn needs_active_file_projection(&self) -> bool {
        self.mpv_url_source().is_none()
    }

    #[must_use]
    pub fn title(&self) -> &str {
        match self {
            Self::Emby(item) => &item.name,
            Self::Feed(entry) => &entry.title,
            Self::Audiobookshelf(item) => item.title(),
            Self::Twitch(item) => &item.title,
            Self::Subsonic(item) => &item.title,
            Self::Filesystem(item) => &item.title,
        }
    }

    #[must_use]
    pub fn duration(&self) -> Option<u64> {
        match self {
            Self::Emby(item) => reported_ticks(item.runtime_ticks),
            Self::Feed(entry) => entry.duration_ticks,
            Self::Audiobookshelf(item) => item.duration(),
            // mpv reports a live stream's runtime; the item carries none.
            Self::Twitch(_) => None,
            Self::Subsonic(item) => item.duration(),
            Self::Filesystem(item) => item.duration(),
        }
    }

    #[must_use]
    pub fn media_kind(&self) -> &str {
        match self {
            Self::Emby(item) => &item.media_type,
            Self::Feed(entry) => match entry.mime_type.as_deref() {
                Some(m) if m.starts_with("audio/") => "Audio",
                Some(m) if m.starts_with("video/") => "Video",
                _ => entry.feed_kind.map_or("Video", |k| k.as_str()),
            },
            Self::Audiobookshelf(item) => item.media_kind(),
            // A Twitch stream is video, so audio-only owners refuse it.
            Self::Twitch(_) => "Video",
            Self::Subsonic(_) | Self::Filesystem(_) => "Audio",
        }
    }

    #[must_use]
    pub fn is_audio(&self) -> bool {
        match self {
            Self::Emby(item) => item.is_audio(),
            Self::Feed(entry) => match entry.mime_type.as_deref() {
                Some(m) if m.starts_with("audio/") => true,
                Some(m) if m.starts_with("video/") => false,
                _ => entry.feed_kind == Some(crate::FeedKind::Audio),
            },
            Self::Audiobookshelf(item) => item.is_audio(),
            Self::Twitch(_) => false,
            Self::Subsonic(_) | Self::Filesystem(_) => true,
        }
    }

    /// Whether this is a music item. Feeds and Audiobookshelf content are not music.
    #[must_use]
    pub fn is_music(&self) -> bool {
        match self {
            Self::Emby(item) => item.is_music(),
            // Feeds and Twitch streams are not music.
            Self::Feed(_) | Self::Twitch(_) => false,
            Self::Audiobookshelf(item) => item.is_music(),
            Self::Subsonic(_) | Self::Filesystem(_) => true,
        }
    }

    #[must_use]
    pub fn is_video(&self) -> bool {
        match self {
            Self::Emby(item) => item.is_video(),
            Self::Feed(entry) => match entry.mime_type.as_deref() {
                Some(m) if m.starts_with("video/") => true,
                Some(m) if m.starts_with("audio/") => false,
                _ => entry.feed_kind == Some(crate::FeedKind::Video),
            },
            Self::Audiobookshelf(item) => item.is_video(),
            Self::Twitch(_) => true,
            Self::Subsonic(_) | Self::Filesystem(_) => false,
        }
    }

    /// Whether this is an Emby TV episode. Next Up is only meaningful for
    /// `TVShow` library items, not movies, music, or feed entries.
    #[must_use]
    pub fn is_tv_episode(&self) -> bool {
        matches!(self, Self::Emby(item) if item.item_type == "Episode")
    }

    #[must_use]
    pub fn artwork_url(&self) -> Option<&str> {
        match self {
            // A Subsonic item holds a cover id, not a URL: its artwork source
            // builds the request (design D10). A Filesystem track's art is
            // read from its own disk by the album cover rule, and only on the
            // machine that holds it (design D4).
            Self::Emby(_)
            | Self::Feed(_)
            | Self::Twitch(_)
            | Self::Subsonic(_)
            | Self::Filesystem(_) => None,
            Self::Audiobookshelf(item) => item.artwork_url(),
        }
    }

    /// Audiobookshelf returns the episode ID; typed identity is via `content_id()`.
    #[must_use]
    pub fn id(&self) -> &str {
        match self {
            Self::Emby(item) => &item.id,
            Self::Feed(entry) => &entry.guid,
            Self::Audiobookshelf(item) => item.id(),
            // The URL is the only identity a Twitch item carries.
            Self::Twitch(item) => &item.url,
            Self::Subsonic(item) => &item.track_id,
            Self::Filesystem(item) => &item.path,
        }
    }

    #[must_use]
    pub fn display_name_parts(&self) -> (String, Option<String>) {
        match self {
            Self::Emby(item) => item.display_name_parts(),
            Self::Audiobookshelf(item) => item.display_name_parts(),
            other @ Self::Feed(_) => (other.display_name(), None),
            Self::Twitch(item) => (item.title.clone(), None),
            Self::Subsonic(item) => (item.title.clone(), None),
            Self::Filesystem(item) => (item.title.clone(), None),
        }
    }

    /// The now-playing title parts for the playback panel: the item's own
    /// title plus optional context. The feed subscription name is caller-resolved
    /// and ignored by every non-feed kind.
    #[must_use]
    pub fn playback_title_parts(&self, feed_subscription_name: Option<&str>) -> PlaybackTitleParts {
        match self {
            Self::Emby(item) => {
                if item.item_type == "Episode" && !item.series_name.is_empty() {
                    PlaybackTitleParts::two(item.name.clone(), item.series_name.clone())
                } else if item.is_audio() {
                    // The panel describes a single track, so the track's own
                    // `Artists` tag outranks the album artist; the album
                    // artist is only the fallback when the track tag is
                    // absent.
                    let context = if item.track_artist.is_empty() {
                        item.artist.as_str()
                    } else {
                        item.track_artist.as_str()
                    };
                    if context.is_empty() {
                        PlaybackTitleParts::single(item.name.clone())
                    } else {
                        PlaybackTitleParts::two(item.name.clone(), context.to_owned())
                    }
                } else {
                    PlaybackTitleParts::single(item.name.clone())
                }
            }
            Self::Feed(entry) => {
                if let Some(name) = feed_subscription_name.filter(|n| !n.is_empty()) {
                    PlaybackTitleParts::two(entry.title.clone(), name.to_owned())
                } else {
                    PlaybackTitleParts::single(entry.title.clone())
                }
            }
            Self::Audiobookshelf(item) => item.playback_title_parts(),
            Self::Twitch(item) => PlaybackTitleParts::single(item.title.clone()),
            // A track's own artist is its context part; a track with no
            // artist tag carries the title alone.
            Self::Subsonic(item) => {
                if item.artist.is_empty() {
                    PlaybackTitleParts::single(item.title.clone())
                } else {
                    PlaybackTitleParts::two(item.title.clone(), item.artist.clone())
                }
            }
            // A Filesystem track presents exactly as a Subsonic one does.
            Self::Filesystem(item) => {
                if item.artist.is_empty() {
                    PlaybackTitleParts::single(item.title.clone())
                } else {
                    PlaybackTitleParts::two(item.title.clone(), item.artist.clone())
                }
            }
        }
    }

    #[must_use]
    pub fn display_name(&self) -> String {
        match self {
            Self::Emby(item) => item.display_name(),
            Self::Feed(entry) => entry.title.clone(),
            Self::Audiobookshelf(item) => item.display_name(),
            Self::Twitch(item) => item.title.clone(),
            Self::Subsonic(item) => item.title.clone(),
            Self::Filesystem(item) => item.title.clone(),
        }
    }

    /// A short synopsis/overview for the item, when one is available. Used by
    /// Home's hero detail.
    #[must_use]
    pub fn overview(&self) -> Option<&str> {
        match self {
            Self::Emby(item) => (!item.overview.is_empty()).then_some(item.overview.as_str()),
            Self::Feed(_) | Self::Twitch(_) | Self::Subsonic(_) | Self::Filesystem(_) => None,
            Self::Audiobookshelf(item) => item.overview(),
        }
    }

    #[must_use]
    pub fn runtime_ticks(&self) -> i64 {
        match self {
            Self::Emby(item) => item.runtime_ticks,
            Self::Feed(entry) => duration_ticks_as_i64(entry.duration_ticks.unwrap_or(0)),
            Self::Audiobookshelf(item) => item.runtime_ticks(),
            Self::Twitch(_) => 0,
            Self::Subsonic(item) => item.duration_ticks(),
            Self::Filesystem(item) => item.duration_ticks(),
        }
    }

    /// The progress this item stores — the position it resumes from and whether
    /// it is played — or `None` for the kinds that keep no playback state: a
    /// Twitch stream (design D4) and a Subsonic track (design D10). This is the
    /// one exhaustive match over the kinds, so a new kind fails to compile until
    /// it says whether it keeps playback state.
    #[must_use]
    pub fn stored_progress(&self) -> Option<SlotProgress> {
        match self {
            Self::Emby(item) => Some(SlotProgress::from_item(item)),
            Self::Feed(entry) => Some(SlotProgress {
                position_ticks: entry.position_ticks,
                played: entry.played,
            }),
            Self::Audiobookshelf(item) => Some(SlotProgress {
                position_ticks: item.playback_position_ticks(),
                played: item.played(),
            }),
            Self::Twitch(_) | Self::Subsonic(_) | Self::Filesystem(_) => None,
        }
    }

    #[must_use]
    pub fn playback_position_ticks(&self) -> i64 {
        self.stored_progress()
            .map_or(0, |progress| progress.position_ticks)
    }

    #[must_use]
    pub fn played(&self) -> bool {
        self.stored_progress()
            .is_some_and(|progress| progress.played)
    }

    /// Returns the inner `EmbyItem` if this is an Emby variant.
    /// Used at boundaries that only operate on Emby items (`send_ep_info`,
    /// `set_current_item_metadata`, `start_item`, `mark_played`, etc.).
    #[must_use]
    pub fn as_emby(&self) -> Option<&EmbyItem> {
        match self {
            Self::Emby(item) => Some(item),
            _ => None,
        }
    }

    #[must_use]
    pub fn as_feed(&self) -> Option<&FeedEntry> {
        match self {
            Self::Feed(entry) => Some(entry),
            _ => None,
        }
    }

    #[must_use]
    pub fn as_audiobookshelf(&self) -> Option<&AudiobookshelfQueueItem> {
        match self {
            Self::Audiobookshelf(AudiobookshelfItem::Episode(item)) => Some(item),
            _ => None,
        }
    }

    #[must_use]
    pub fn as_audiobookshelf_book(&self) -> Option<&AudiobookshelfBookQueueItem> {
        match self {
            Self::Audiobookshelf(AudiobookshelfItem::Book(item)) => Some(item),
            _ => None,
        }
    }

    #[must_use]
    pub fn is_emby(&self) -> bool {
        matches!(self, Self::Emby(_))
    }

    #[must_use]
    pub fn is_feed(&self) -> bool {
        matches!(self, Self::Feed(_))
    }

    #[must_use]
    pub fn is_audiobookshelf(&self) -> bool {
        matches!(self, Self::Audiobookshelf(_))
    }

    #[must_use]
    pub fn is_subsonic(&self) -> bool {
        matches!(self, Self::Subsonic(_))
    }

    #[must_use]
    pub fn kind(&self) -> QueueItemKind {
        match self {
            Self::Emby(_) => QueueItemKind::Emby,
            Self::Feed(_) => QueueItemKind::Feed,
            Self::Audiobookshelf(item) => item.kind(),
            Self::Twitch(_) => QueueItemKind::Twitch,
            Self::Subsonic(_) => QueueItemKind::Subsonic,
            Self::Filesystem(_) => QueueItemKind::Filesystem,
        }
    }

    /// Typed Service-qualified content identity. Use this for matching
    /// and reconciliation instead of formatted string matching.
    #[must_use]
    pub fn content_id(&self) -> QueueItemContentId {
        match self {
            Self::Emby(item) => QueueItemContentId::Emby(item.id.clone()),
            Self::Feed(entry) => QueueItemContentId::Feed(entry.guid.clone()),
            Self::Audiobookshelf(item) => item.content_id(),
            Self::Twitch(item) => QueueItemContentId::Twitch(item.url.clone()),
            Self::Subsonic(item) => item.content_id(),
            Self::Filesystem(item) => item.content_id(),
        }
    }

    #[must_use]
    pub fn content_key(&self) -> QueueItemContentId {
        self.content_id()
    }

    /// The Remote Service required to play this item. Emby and Feed items
    /// retain their existing local/source behavior; Audiobookshelf admission
    /// is decided by the owner capability supplied to
    /// `admissible_for_owner`.
    #[must_use]
    pub fn required_service(&self) -> Option<crate::ServiceKind> {
        match self {
            Self::Audiobookshelf(_) => Some(crate::ServiceKind::Audiobookshelf),
            Self::Subsonic(_) => Some(crate::ServiceKind::Subsonic),
            Self::Filesystem(_) => Some(crate::ServiceKind::Filesystem),
            Self::Emby(_) | Self::Feed(_) | Self::Twitch(_) => None,
        }
    }

    /// The Service kind whose credential plays this item, Emby included, or
    /// `None` for an item that no Remote Service credential authenticates: a
    /// Feed entry or a Twitch URL.
    #[must_use]
    pub fn service_kind(&self) -> Option<crate::ServiceKind> {
        match self {
            Self::Emby(_) => Some(crate::ServiceKind::Emby),
            Self::Audiobookshelf(_) => Some(crate::ServiceKind::Audiobookshelf),
            Self::Subsonic(_) => Some(crate::ServiceKind::Subsonic),
            Self::Filesystem(_) => Some(crate::ServiceKind::Filesystem),
            Self::Feed(_) | Self::Twitch(_) => None,
        }
    }

    pub fn admissible_for_owner(
        &self,
        audio_only: bool,
        has_service: impl Fn(crate::ServiceKind) -> bool,
    ) -> bool {
        self.admissible_for_owner_with_audiobookshelf(audio_only, has_service, false)
    }

    pub fn admissible_for_owner_with_audiobookshelf(
        &self,
        audio_only: bool,
        has_service: impl Fn(crate::ServiceKind) -> bool,
        can_admit_audiobookshelf: bool,
    ) -> bool {
        if self.is_audiobookshelf() && !can_admit_audiobookshelf {
            return false;
        }
        (!audio_only || self.is_audio()) && self.required_service().is_none_or(has_service)
    }

    #[must_use]
    pub fn playlist_item_id(&self) -> &str {
        match self {
            Self::Emby(item) => &item.playlist_item_id,
            Self::Audiobookshelf(item) => item.playlist_item_id(),
            Self::Feed(_) | Self::Twitch(_) | Self::Subsonic(_) | Self::Filesystem(_) => "",
        }
    }

    /// Clear every Service-owned resume position: the Emby
    /// `playback_position_ticks` and the Audiobookshelf episode or book
    /// `position_ticks`. A Feed entry keeps its locally recorded position; a
    /// Twitch item and a Subsonic track keep no playback state. Persisted
    /// queue state applies this, so no Service position is written to or
    /// restored from disk.
    pub fn clear_service_positions(&mut self) {
        match self {
            Self::Emby(item) => item.playback_position_ticks = 0,
            Self::Audiobookshelf(AudiobookshelfItem::Episode(episode)) => {
                episode.position_ticks = 0;
            }
            Self::Audiobookshelf(AudiobookshelfItem::Book(book)) => book.position_ticks = 0,
            Self::Feed(_) | Self::Twitch(_) | Self::Subsonic(_) | Self::Filesystem(_) => {}
        }
    }
}
