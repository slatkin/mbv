//! The artwork policy (task 5.4, design D5; moved here by task 1.7): one policy
//! function per provider content type. The policy chooses the artwork shape from
//! provider metadata — never from the fetched image, and never from a
//! destination — and returns the provider's image-type chain and cache key.

use mbv_emby_model::EmbyItem;
use mbv_music_model::{MusicAlbum, MusicService};
use mbv_queue::{AudiobookshelfBookQueueItem, AudiobookshelfQueueItem, FeedEntry, FeedKind};

use crate::library_hero::{ArtworkShape, ArtworkSource, HeroArtwork, SERIES_LANDSCAPE_IMAGE_TYPES};
use crate::playback::{HeroImageState, MUSIC_ALBUM_IMAGE_TYPES};

// ── Artwork policy ─────────────────────────────────────────────────────

/// The artwork policy for one Emby item (design D5): Music (albums, tracks)
/// is always Square; everything else takes the first shape the provider
/// declares available in the order Landscape > Square > Portrait — a
/// declared `Thumb`/backdrop (an episode's series tags included) is
/// Landscape, a declared `Primary` poster alone is Portrait — and nothing
/// declared falls back to Landscape with the placeholder. An episode's own
/// `Primary` still counts as Landscape: the server serves an episode's
/// `Thumb`/`Backdrop`/`Logo` from its series, so `Primary` is the only art the
/// episode itself owns. Availability is provider metadata only, so the arm is
/// stable before the image loads.
#[must_use]
pub fn emby_artwork_policy(item: &EmbyItem) -> HeroArtwork {
    let music = item.item_type == "MusicAlbum" || item.is_audio();
    if music {
        return HeroArtwork {
            shape: ArtworkShape::Square,
            source: music_source(item),
            decoration: None,
            image: HeroImageState::None,
        };
    }
    let tags = &item.image_tags;
    let episode = item.item_type == "Episode";
    let landscape_declared = !tags.thumb.is_empty()
        || !tags.backdrops.is_empty()
        || !tags.series_thumb.is_empty()
        || !tags.series_backdrops.is_empty()
        || (episode && !tags.primary.is_empty());
    let poster_declared = !tags.primary.is_empty();
    if item.id.is_empty() {
        // Nothing to fetch: the Landscape placeholder (design D5's
        // nothing-declared fallback).
        return HeroArtwork {
            shape: ArtworkShape::Landscape,
            source: None,
            decoration: None,
            image: HeroImageState::None,
        };
    }
    if landscape_declared {
        HeroArtwork {
            shape: ArtworkShape::Landscape,
            source: Some(emby_source(item, landscape_image_chain(item))),
            decoration: movie_logo_source(item),
            image: HeroImageState::None,
        }
    } else if poster_declared {
        HeroArtwork {
            shape: ArtworkShape::Portrait,
            source: Some(emby_source(item, &["Primary", "Backdrop"])),
            decoration: None,
            image: HeroImageState::None,
        }
    } else {
        HeroArtwork {
            shape: ArtworkShape::Landscape,
            source: None,
            decoration: None,
            image: HeroImageState::None,
        }
    }
}

fn movie_logo_source(item: &EmbyItem) -> Option<ArtworkSource> {
    if item.item_type != "Movie" || item.image_tags.logo.is_empty() {
        return None;
    }
    let mut source = emby_source(item, &["Logo"]);
    // Unlike base artwork, a Logo is independently addressed by its provider
    // declaration. This prevents a changed Logo tag from reusing stale bytes.
    if let ArtworkSource::Emby { cache_key, .. } = &mut source {
        *cache_key = format!("{}:Logo:{}", item.id, item.image_tags.logo);
    }
    Some(source)
}

/// The artwork policy for an Audiobookshelf book (design D5): books declare
/// a portrait cover; no cover means the Portrait placeholder.
#[must_use]
pub fn abs_book_artwork_policy(book: &AudiobookshelfBookQueueItem) -> HeroArtwork {
    HeroArtwork {
        shape: ArtworkShape::Portrait,
        source: book
            .cover_path
            .as_deref()
            .filter(|id| !id.is_empty())
            .map(|_| ArtworkSource::AudiobookshelfCover {
                library_item_id: book.library_item_id.clone(),
                book: true,
            }),
        decoration: None,
        image: HeroImageState::None,
    }
}

/// The artwork policy for an Audiobookshelf podcast episode (design D5):
/// podcasts are always Square; the cover is Service-scoped.
#[must_use]
pub fn abs_episode_artwork_policy(episode: &AudiobookshelfQueueItem) -> HeroArtwork {
    HeroArtwork {
        shape: ArtworkShape::Square,
        source: episode
            .cover_path
            .as_deref()
            .filter(|id| !id.is_empty())
            .map(|_| ArtworkSource::AudiobookshelfCover {
                library_item_id: episode.library_item_id.clone(),
                book: false,
            }),
        decoration: None,
        image: HeroImageState::None,
    }
}

/// The artwork policy for a feed entry (design D5): podcast feeds (declared
/// `FeedKind::Audio`) are Square; video (and unknown-kind legacy) feeds fall
/// back to Landscape. When the feed declared an entry thumbnail or channel
/// cover URL (`entry.image_url`), that URL is the artwork source; otherwise
/// `source` is `None` and the shared placeholder paints.
#[must_use]
pub fn feed_artwork_policy(entry: &FeedEntry) -> HeroArtwork {
    let podcast = matches!(entry.feed_kind, Some(FeedKind::Audio));
    let source = entry
        .image_url
        .as_deref()
        .filter(|url| !url.is_empty())
        .map(|url| ArtworkSource::FeedImage {
            url: url.to_owned(),
        });
    HeroArtwork {
        shape: if podcast {
            ArtworkShape::Square
        } else {
            ArtworkShape::Landscape
        },
        source,
        decoration: None,
        image: HeroImageState::None,
    }
}

/// The Emby album art source (design D5): the album chain under the album's
/// `{id}:P` key. One constructor for every album-shaped caller — an Emby item's
/// own music arm and the Service-neutral album arm — so the chain and key
/// cannot drift.
fn emby_album_source(album_id: &str) -> ArtworkSource {
    ArtworkSource::Emby {
        item_id: album_id.to_owned(),
        series_id: String::new(),
        image_types: MUSIC_ALBUM_IMAGE_TYPES
            .iter()
            .map(ToString::to_string)
            .collect(),
        cache_key: format!("{album_id}:P"),
    }
}

fn album_source(item: &EmbyItem) -> Option<ArtworkSource> {
    (!item.id.is_empty()).then(|| emby_album_source(&item.id))
}

/// The Hero and row art source of one Service-neutral album row (design D5;
/// add-subsonic-service design D2): each Service addresses its own artwork, so
/// the source follows the Service that owns the album. The Emby arm keeps the
/// shared `AudioChild` chain under the album's `{id}:P` key, so an album that
/// has painted its Emby art keeps the same cache entry. The Subsonic arm names
/// the album's own cover id, and an album without one declares no source.
#[must_use]
pub fn music_album_source(album: &MusicAlbum, service: MusicService) -> Option<ArtworkSource> {
    match service {
        MusicService::Emby => (!album.id.is_empty()).then(|| emby_album_source(&album.id)),
        // A Subsonic album shows the cover the server names on its folder
        // entry, and an album the server gives no cover id shows the
        // placeholder instead (add-subsonic-service design D13).
        MusicService::Subsonic => album
            .cover_id
            .as_deref()
            .filter(|cover_id| !cover_id.is_empty())
            .map(|cover_id| ArtworkSource::SubsonicCover {
                cover_id: cover_id.to_owned(),
            }),
        // A Filesystem album's cover is a file on the origin machine, read with
        // `album_cover` through the `File` image source that lands with task
        // 8.4, so its album row paints the placeholder until then.
        MusicService::Filesystem => None,
    }
}

/// Music's image chain and cache key (design D5): albums use the shared album
/// chain under the album's `{id}:P` key; a track addresses the item its art
/// lives on ([`EmbyItem::artwork_item_id`]) with that same chain, under the
/// album's key — the queue-card convention. A track that names no album
/// addresses itself.
fn music_source(item: &EmbyItem) -> Option<ArtworkSource> {
    if item.item_type == "MusicAlbum" {
        return album_source(item);
    }
    let item_id = item.artwork_item_id();
    (!item_id.is_empty()).then(|| emby_album_source(item_id))
}

/// The artwork policy for a Music album row (design D5): always Square, always
/// the Service's own album art source ([`music_album_source`]). Album rows are
/// Service-neutral `MusicAlbum`s with no Emby content type, so
/// `emby_artwork_policy`'s type dispatch cannot recognise them: the Music
/// destination knows its rows are albums and asks for the music arm directly
/// (the pre-panel music painters' unconditional chain).
#[must_use]
pub fn music_album_artwork(album: &MusicAlbum, service: MusicService) -> HeroArtwork {
    HeroArtwork {
        shape: ArtworkShape::Square,
        source: music_album_source(album, service),
        decoration: None,
        image: HeroImageState::None,
    }
}

/// The landscape chain for a non-music item with a declared landscape image:
/// an episode leads with its own `Primary` still and then falls back to the
/// series-addressed kinds; a Series uses the `Thumb`-first series chain; other
/// videos keep the movie hero's backdrop-first chain with `Thumb` in front
/// (design D5). `Thumb` is load-bearing here: this arm is also reached by a
/// `Thumb`-only declaration (`landscape_declared` counts `ImageTags.Thumb`),
/// and a home video's landscape image is commonly a `Thumb` with no
/// Primary/Backdrop at all — omitting it left those items fetching nothing and
/// painting the placeholder while the artwork existed.
fn landscape_image_chain(item: &EmbyItem) -> &'static [&'static str] {
    match item.item_type.as_str() {
        "Episode" => EPISODE_LANDSCAPE_IMAGE_TYPES,
        "Series" => SERIES_LANDSCAPE_IMAGE_TYPES,
        "Movie" => &["Backdrop", "Primary"],
        _ => &["Thumb", "Backdrop", "Primary", "Logo"],
    }
}

/// The episode's landscape chain: its own `Primary` still first — a `Thumb`
/// request addresses the series, so a `Thumb`-first chain painted the show
/// where the episode has art of its own (the queue card's episode rule,
/// `card_image_types`) — then the series-addressed kinds the fetch falls back
/// to when the episode declares no still of its own.
const EPISODE_LANDSCAPE_IMAGE_TYPES: &[&str] = &["Primary", "Thumb", "Backdrop", "Logo"];

/// Emby `ArtworkSource` for `chain`: Series keep the `:ser:`-infix key the
/// Series artwork family and the image-completion gate are keyed by; every
/// other item uses `{id}:{chain}`.
#[must_use]
pub fn emby_source(item: &EmbyItem, chain: &[&str]) -> ArtworkSource {
    let image_types = chain.iter().map(ToString::to_string).collect();
    let cache_key = if item.item_type == "Series" {
        series_image_cache_key(&item.id, chain)
    } else {
        format!("{}:{}", item.id, chain.join(","))
    };
    ArtworkSource::Emby {
        item_id: item.id.clone(),
        series_id: item.series_id.clone(),
        image_types,
        cache_key,
    }
}

/// The `:ser:` infix that opens a Series artwork key: `{id}:ser:{types}`.
/// No other cache-key namespace uses it, which is what lets the
/// image-completion gate recognise the whole Series family from the key
/// alone. The one owner: `mbv-images` re-exports this and its
/// `series_image_cache_key` formatter, so the hero policy, the shell's
/// prefetch/loading lookups, and the completion gate cannot format the key
/// differently and silently miss each other's cache entries.
pub const SERIES_IMAGE_CACHE_KEY_INFIX: &str = ":ser:";

/// The Series artwork cache key under the `{id}:ser:{types}` scheme, shared by
/// the hero policy here and the shell-side prefetch/loading lookups.
#[must_use]
pub fn series_image_cache_key(item_id: &str, image_types: &[&str]) -> String {
    format!(
        "{item_id}{SERIES_IMAGE_CACHE_KEY_INFIX}{}",
        image_types.join(",")
    )
}
