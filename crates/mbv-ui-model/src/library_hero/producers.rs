//! The artwork policy and hero producers (task 5.4, design D5; moved here by
//! task 1.7): one policy function per provider content type, one producer per
//! content type. The policy chooses the artwork shape from provider metadata —
//! never from the fetched image, and never from a destination — and returns the
//! Emby image-type chain and cache key; the producers fill [`HeroFacts`] with
//! plain `meta_rows` (no `Span`/`Style`/width — the header painter colours,
//! truncates and wraps).

use mbv_emby_model::{EmbyItem, TICKS_PER_SECOND};
use mbv_music_model::MusicAlbum;
use mbv_queue::{
    AudiobookshelfBookQueueItem, AudiobookshelfQueueItem, FeedEntry, FeedKind, QueueItem,
    ServiceKind, SubsonicQueueItem, TwitchItem,
};

use crate::library_hero::{
    ArtworkShape, ArtworkSource, HeroArtwork, HeroFacts, HeroLink, SERIES_LANDSCAPE_IMAGE_TYPES,
};
use crate::meta::{MetaKind, MetaSegment};
use crate::playback::{HeroImageState, MUSIC_ALBUM_IMAGE_TYPES};
use crate::ui_util::{clean_overview, fmt_duration_hms, fmt_publish_date, format_release_date};

/// One hero credit block row: a person's name and their role (`Director`,
/// `Actor`). Plain text — the painter colours and truncates.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HeroCredit {
    pub name: String,
    pub role: String,
}

/// A producer's output (design D5): the facts plus the item's overview.
/// Destinations attach a `Workspace` when assembling `HeroContent`; the header
/// painter and Library Hero overlay both consume this.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HeroContentData {
    pub facts: HeroFacts,
    pub overview: Option<String>,
    pub credits: Option<Vec<HeroCredit>>,
}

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

/// The artwork policy for a feed entry (design D5): no artwork source exists
/// for feed entries. Podcast feeds (declared `FeedKind::Audio`) are Square;
/// video (and unknown-kind legacy) feeds fall back to Landscape — both with
/// the shared placeholder.
#[must_use]
pub fn feed_artwork_policy(entry: &FeedEntry) -> HeroArtwork {
    let podcast = matches!(entry.feed_kind, Some(FeedKind::Audio));
    HeroArtwork {
        shape: if podcast {
            ArtworkShape::Square
        } else {
            ArtworkShape::Landscape
        },
        source: None,
        decoration: None,
        image: HeroImageState::None,
    }
}

/// The Emby album art source (design D5): the `AudioChild` chain under the
/// album's `{id}:P` key. One constructor for every album-shaped caller — an
/// Emby item's own music arm and the Service-neutral album arm — so the chain
/// and key cannot drift.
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
pub fn music_album_source(album: &MusicAlbum, service: ServiceKind) -> Option<ArtworkSource> {
    match service {
        ServiceKind::Emby => (!album.id.is_empty()).then(|| emby_album_source(&album.id)),
        // A Subsonic album shows the cover the server names on its folder
        // entry, and an album the server gives no cover id shows the
        // placeholder instead (add-subsonic-service design D13).
        ServiceKind::Subsonic => album
            .cover_id
            .as_deref()
            .filter(|cover_id| !cover_id.is_empty())
            .map(|cover_id| ArtworkSource::SubsonicCover {
                cover_id: cover_id.to_owned(),
            }),
        // The Audiobookshelf Service holds books and podcasts, never Music, so
        // no album row of its kind has art.
        ServiceKind::Audiobookshelf => None,
    }
}

/// Music's image chain and cache key (design D5): albums use the shared
/// `AudioChild` album chain under the album's `{id}:P` key; tracks the
/// `Primary` chain under the album's key when the album id is known (the
/// queue-card convention), else the item's own.
fn music_source(item: &EmbyItem) -> Option<ArtworkSource> {
    if item.item_type == "MusicAlbum" {
        return album_source(item);
    }
    if item.id.is_empty() && item.album_id.is_empty() {
        return None;
    }
    let key_scope = if item.album_id.is_empty() {
        &item.id
    } else {
        &item.album_id
    };
    Some(ArtworkSource::Emby {
        item_id: item.id.clone(),
        series_id: String::new(),
        image_types: vec!["Primary".into()],
        cache_key: format!("{key_scope}:P"),
    })
}

/// The artwork policy for a Music album row (design D5): always Square, always
/// the Service's own album art source ([`music_album_source`]). Album rows are
/// Service-neutral `MusicAlbum`s with no Emby content type, so
/// `emby_artwork_policy`'s type dispatch cannot recognise them: the Music
/// destination knows its rows are albums and asks for the music arm directly
/// (the pre-panel music painters' unconditional chain).
#[must_use]
pub fn music_album_artwork(album: &MusicAlbum, service: ServiceKind) -> HeroArtwork {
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
fn emby_source(item: &EmbyItem, chain: &[&str]) -> ArtworkSource {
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

// ── Hero producers (one per content type) ──────────────────────────────

/// The Emby item producer (design D5): plain title, plain meta rows (the
/// series line, release date, duration), cleaned overview, policy artwork.
#[must_use]
pub fn hero_content_emby(item: &EmbyItem) -> HeroContentData {
    let movie = item.item_type == "Movie";
    let (mut meta_rows, duration_row) = emby_hero_meta_rows_plain(item);
    if movie {
        let links = item
            .external_urls
            .iter()
            .filter(|link| link.name == "IMDb")
            .take(1)
            .map(|link| HeroLink {
                name: link.name.clone(),
                url: link.url.clone(),
            })
            .collect::<Vec<_>>();
        if !links.is_empty() {
            meta_rows.push(vec![MetaSegment::plain(
                links
                    .iter()
                    .map(|link| link.name.as_str())
                    .collect::<Vec<_>>()
                    .join("|"),
            )]);
        }
        let genres = item
            .genres
            .iter()
            .filter(|genre| !genre.is_empty())
            .cloned()
            .collect::<Vec<_>>()
            .join("/");
        if !genres.is_empty() {
            meta_rows.push(vec![MetaSegment::plain(genres)]);
        }
        let mut credits = Vec::new();
        credits.extend(
            item.people
                .iter()
                .filter(|person| person.kind == "Director")
                .map(|person| HeroCredit {
                    name: person.name.clone(),
                    role: if person.role.is_empty() {
                        person.kind.clone()
                    } else {
                        person.role.clone()
                    },
                }),
        );
        credits.extend(
            item.people
                .iter()
                .filter(|person| person.kind != "Director")
                .map(|person| HeroCredit {
                    name: person.name.clone(),
                    role: if person.role.is_empty() {
                        person.kind.clone()
                    } else {
                        person.role.clone()
                    },
                }),
        );
        let credits = (!credits.is_empty()).then_some(credits);
        let facts = HeroFacts {
            title: item.name.clone(),
            meta_rows,
            duration_row,
            progress_row: None,
            links,
            artwork: emby_artwork_policy(item),
        };
        let overview = clean_overview(&item.overview);
        return HeroContentData {
            facts,
            overview: (!overview.is_empty()).then_some(overview),
            credits,
        };
    }
    let facts = HeroFacts {
        title: item.name.clone(),
        meta_rows,
        duration_row,
        progress_row: None,
        links: Vec::new(),
        artwork: emby_artwork_policy(item),
    };
    let overview = clean_overview(&item.overview);
    HeroContentData {
        facts,
        overview: (!overview.is_empty()).then_some(overview),
        credits: None,
    }
}

/// The TV series producer with the Workspace selection overlay. When the
/// Workspace has focus, the air-date and duration rows reflect the episode
/// selected in the Workspace (the selection is component-local, so the
/// overlay happens at production time), falling back per row to the series'
/// own value when the episode does not carry one; the overview and the hero
/// artwork likewise become the episode's (its Primary still, landscape).
/// Without Workspace focus the rows are show-level: the year range, no
/// duration row, and the series' overview and artwork. The show's season
/// count and network are show-level rows in both states.
#[must_use]
pub fn hero_content_series_with_episode(
    series: &EmbyItem,
    episode: Option<&EmbyItem>,
    workspace_focused: bool,
    seasons: Option<usize>,
) -> HeroContentData {
    let release_date = |item: &EmbyItem| {
        (!item.premiere_date.is_empty()).then(|| format_release_date(&item.premiere_date))
    };
    let runtime = |item: &EmbyItem| {
        (item.runtime_ticks > 0).then(|| fmt_duration_hms(item.runtime_ticks / TICKS_PER_SECOND))
    };
    let focused_episode = episode.filter(|_| workspace_focused);
    let mut meta_rows: Vec<Vec<MetaSegment>> = series
        .genres
        .first()
        .map(|genre| genre.to_uppercase())
        .filter(|genre| !genre.is_empty())
        .map(|genre| vec![MetaSegment::plain(genre)])
        .into_iter()
        .collect();
    let date = if workspace_focused {
        focused_episode
            .and_then(release_date)
            .or_else(|| release_date(series))
    } else {
        series_years_range(series).or_else(|| release_date(series))
    };
    meta_rows.extend(date.map(|text| vec![MetaSegment::new(text, MetaKind::Date)]));
    let duration = workspace_focused
        .then(|| {
            focused_episode
                .and_then(runtime)
                .or_else(|| runtime(series))
        })
        .flatten();
    let duration_row = duration.is_some().then_some(meta_rows.len());
    meta_rows.extend(duration.map(|text| vec![MetaSegment::new(text, MetaKind::Time)]));
    let mut overview_item = series;
    let mut artwork = emby_artwork_policy(series);
    if let Some(episode) = focused_episode {
        if !episode.overview.is_empty() {
            overview_item = episode;
        }
        // The selected episode's own still: its Primary image is a
        // landscape frame, fetched straight off the episode.
        if !episode.id.is_empty() {
            artwork = HeroArtwork {
                shape: ArtworkShape::Landscape,
                source: Some(emby_source(episode, &["Primary"])),
                decoration: None,
                image: HeroImageState::None,
            };
        }
    }
    if let Some(seasons) = seasons
        && seasons > 0
    {
        meta_rows.push(vec![MetaSegment::new(
            seasons_label(seasons),
            MetaKind::Count,
        )]);
    }
    if let Some(network) = series_network(series) {
        meta_rows.push(vec![MetaSegment::plain(network)]);
    }
    let facts = HeroFacts {
        title: series.name.clone(),
        meta_rows,
        duration_row,
        progress_row: None,
        links: Vec::new(),
        artwork,
    };
    let overview = clean_overview(&overview_item.overview);
    HeroContentData {
        facts,
        overview: (!overview.is_empty()).then_some(overview),
        credits: None,
    }
}

/// The show's year range: `1982 - 1993` for an ended show, `2026 - Present`
/// for an ongoing one (no end year), `1982` for a single-year series.
/// The show's year range: shared with the GUI Hero facts.
#[must_use]
pub fn series_years_range(series: &EmbyItem) -> Option<String> {
    let start = series.production_year;
    (start > 0).then(|| {
        if series.end_year > start {
            format!("{start} - {}", series.end_year)
        } else if series.end_year > 0 {
            start.to_string()
        } else {
            format!("{start} - Present")
        }
    })
}

/// The show's network: its first studio (NBC, BBC, Netflix).
fn series_network(series: &EmbyItem) -> Option<String> {
    series.studios.first().cloned().filter(|n| !n.is_empty())
}

/// The show's season count, pluralised.
/// The pluralised season-count label: shared with the GUI Hero facts.
#[must_use]
pub fn seasons_label(seasons: usize) -> String {
    if seasons == 1 {
        "1 Season".to_string()
    } else {
        format!("{seasons} Seasons")
    }
}

/// The Music album producer (design D5; add-subsonic-service design D1, D2):
/// the Service-neutral album row's facts — its display name, its album artist,
/// and its release year — with the Service's own album artwork
/// ([`music_album_artwork`]). The row carries no content type and no overview,
/// so neither is read here.
#[must_use]
pub fn hero_content_music_album(album: &MusicAlbum, service: ServiceKind) -> HeroContentData {
    let mut meta_rows = Vec::new();
    if !album.artist.is_empty() {
        meta_rows.push(vec![MetaSegment::new(
            album.artist.clone(),
            MetaKind::Secondary,
        )]);
    }
    if album.year > 0 {
        meta_rows.push(vec![MetaSegment::new(
            album.year.to_string(),
            MetaKind::Date,
        )]);
    }
    let facts = HeroFacts {
        title: album.name.clone(),
        meta_rows,
        duration_row: None,
        progress_row: None,
        links: Vec::new(),
        artwork: music_album_artwork(album, service),
    };
    HeroContentData {
        facts,
        overview: None,
        credits: None,
    }
}

/// The queue-item producer (design D5): dispatches to the item kind's
/// producer, so a queued item and its source item share one set of facts.
#[must_use]
pub fn hero_content_queue(item: &QueueItem) -> HeroContentData {
    match item {
        QueueItem::Emby(item) => hero_content_emby(item),
        QueueItem::Audiobookshelf(mbv_queue::AudiobookshelfItem::Episode(episode)) => {
            hero_content_abs_episode(episode)
        }
        QueueItem::Audiobookshelf(mbv_queue::AudiobookshelfItem::Book(book)) => {
            hero_content_abs_book(book)
        }
        QueueItem::Feed(entry) => hero_content_feed(entry),
        QueueItem::Twitch(item) => hero_content_twitch(item),
        QueueItem::Subsonic(item) => hero_content_subsonic(item),
    }
}

/// The Subsonic track producer (add-subsonic-service design D10): the track's
/// title, its artist and album name as meta rows, and its server-reported
/// length as the duration row. The track's cover is a Subsonic cover id, which
/// needs the Subsonic image source of task 9.5, so the hero paints the
/// placeholder of its Square box until then.
#[must_use]
pub fn hero_content_subsonic(item: &SubsonicQueueItem) -> HeroContentData {
    let mut meta_rows = Vec::new();
    let mut duration_row = None;
    if !item.artist.is_empty() {
        meta_rows.push(vec![MetaSegment::new(
            item.artist.clone(),
            MetaKind::Secondary,
        )]);
    }
    if !item.album.is_empty() {
        meta_rows.push(vec![MetaSegment::new(
            item.album.clone(),
            MetaKind::Secondary,
        )]);
    }
    if item.duration_secs > 0 {
        duration_row = Some(meta_rows.len());
        meta_rows.push(vec![MetaSegment::new(
            fmt_duration_hms(i64::try_from(item.duration_secs).unwrap_or(i64::MAX)),
            MetaKind::Time,
        )]);
    }
    let facts = HeroFacts {
        title: item.title.clone(),
        meta_rows,
        duration_row,
        progress_row: None,
        links: Vec::new(),
        artwork: HeroArtwork {
            shape: ArtworkShape::Square,
            source: None,
            decoration: None,
            image: HeroImageState::None,
        },
    };
    HeroContentData {
        facts,
        overview: None,
        credits: None,
    }
}

/// The Twitch producer (design D8): the URL-derived title only — a Twitch
/// item carries no provider metadata, duration, or progress.
#[must_use]
pub fn hero_content_twitch(item: &TwitchItem) -> HeroContentData {
    let facts = HeroFacts {
        title: item.title.clone(),
        meta_rows: Vec::new(),
        duration_row: None,
        progress_row: None,
        links: Vec::new(),
        artwork: HeroArtwork {
            shape: ArtworkShape::Landscape,
            source: None,
            decoration: None,
            image: HeroImageState::None,
        },
    };
    HeroContentData {
        facts,
        overview: None,
        credits: None,
    }
}

/// The Audiobookshelf book producer (design D5): title, author, duration and
/// plain-text progress as meta rows. Every destination — Home rows included —
/// calls this producer for the same book, so Home's row and the Books tab
/// render one set of facts. The book's queue snapshot is the one input both
/// paths hold (the Books tab resolves its selection through
/// `audiobookshelf_book_queue_item`); narrator/year fields return with the
/// tab's conversion in task 10.1.
#[must_use]
pub fn hero_content_abs_book(book: &AudiobookshelfBookQueueItem) -> HeroContentData {
    let (meta_rows, duration_row, progress_row) = abs_book_meta_rows(book);
    let facts = HeroFacts {
        title: book.title.clone(),
        meta_rows,
        duration_row,
        progress_row,
        links: Vec::new(),
        artwork: abs_book_artwork_policy(book),
    };
    HeroContentData {
        facts,
        overview: None,
        credits: None,
    }
}

fn abs_book_meta_rows(
    book: &AudiobookshelfBookQueueItem,
) -> (Vec<Vec<MetaSegment>>, Option<usize>, Option<usize>) {
    let mut rows = Vec::new();
    let mut duration_row = None;
    let mut progress_row = None;
    if let Some(author) = book.author.as_deref().filter(|a| !a.is_empty()) {
        rows.push(vec![MetaSegment::plain(author)]);
    }
    if let Some(ticks) = book.duration_ticks.filter(|t| *t > 0) {
        duration_row = Some(rows.len());
        rows.push(vec![MetaSegment::new(
            fmt_duration_hms(i64::try_from(ticks / TICKS_PER_SECOND as u64).unwrap_or(i64::MAX)),
            MetaKind::Time,
        )]);
    }
    if book.is_finished {
        rows.push(vec![MetaSegment::plain("Finished")]);
    } else if book.position_ticks > 0
        && let Some(duration_ticks) = book.duration_ticks.filter(|ticks| *ticks > 0)
    {
        let numerator = book.position_ticks.checked_mul(100).unwrap_or(i64::MAX);
        let denominator = i64::try_from(duration_ticks).unwrap_or(i64::MAX);
        let percent = (mbv_emby_model::ticks_to_seconds(numerator)
            / mbv_emby_model::ticks_to_seconds(denominator))
        .floor()
        .clamp(1.0, 99.0);
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "percent is clamped to [1.0, 99.0] just above; the cast is exact"
        )]
        let pct = percent as u8;
        progress_row = Some(rows.len());
        rows.push(vec![MetaSegment::plain(format!("{pct}%"))]);
    }
    (rows, duration_row, progress_row)
}

/// The Audiobookshelf podcast episode producer (design D7, row 3.5): the
/// episode title, then the parent show's name, duration and publish date as
/// plain meta rows, the cleaned episode description as the overview, and the
/// parent show's Square cover. There is no credits block and no author row:
/// no such field exists on the episode payload. One producer for every
/// destination that presents the episode (podcast tab, queue panel, Home
/// rows), so the facts cannot drift.
pub fn hero_content_abs_episode(episode: &AudiobookshelfQueueItem) -> HeroContentData {
    let mut meta_rows = Vec::new();
    let mut duration_row = None;
    if let Some(show) = episode.show_title.as_deref().filter(|s| !s.is_empty()) {
        meta_rows.push(vec![MetaSegment::new(show, MetaKind::Secondary)]);
    }
    if let Some(ticks) = episode.duration_ticks.filter(|t| *t > 0) {
        duration_row = Some(meta_rows.len());
        meta_rows.push(vec![MetaSegment::new(
            fmt_duration_hms(i64::try_from(ticks / TICKS_PER_SECOND as u64).unwrap_or(i64::MAX)),
            MetaKind::Time,
        )]);
    }
    if let Some(secs) = episode.pub_date_secs {
        meta_rows.push(vec![MetaSegment::new(
            fmt_publish_date(secs),
            MetaKind::Date,
        )]);
    }
    let facts = HeroFacts {
        title: episode.title.clone(),
        meta_rows,
        duration_row,
        progress_row: None,
        links: Vec::new(),
        artwork: abs_episode_artwork_policy(episode),
    };
    let overview = episode
        .description
        .as_deref()
        .map(clean_overview)
        .filter(|d| !d.is_empty());
    HeroContentData {
        facts,
        overview,
        credits: None,
    }
}

/// The feed entry producer (design D5): title and duration; no overview and
/// no artwork source exist for feed entries (design D5 keeps the
/// placeholder).
#[must_use]
pub fn hero_content_feed(entry: &FeedEntry) -> HeroContentData {
    let has_duration = entry.duration_ticks.is_some_and(|t| t > 0);
    let facts = HeroFacts {
        title: entry.title.clone(),
        meta_rows: entry
            .duration_ticks
            .filter(|t| *t > 0)
            .map(|ticks| {
                vec![vec![MetaSegment::new(
                    fmt_duration_hms(
                        i64::try_from(ticks / TICKS_PER_SECOND as u64).unwrap_or(i64::MAX),
                    ),
                    MetaKind::Time,
                )]]
            })
            .unwrap_or_default(),
        duration_row: has_duration.then_some(0),
        progress_row: None,
        links: Vec::new(),
        artwork: feed_artwork_policy(entry),
    };
    HeroContentData {
        facts,
        overview: None,
        credits: None,
    }
}

/// Typed meta rows for the shared hero header, plus the index of the duration
/// row (for the painter's `DURATION` colour). Each row is a list of typed
/// segments; the TUI joins a row's text, the GUI paints each segment's kind.
#[must_use]
pub fn emby_hero_meta_rows_plain(item: &EmbyItem) -> (Vec<Vec<MetaSegment>>, Option<usize>) {
    let mut rows = Vec::new();
    let mut duration_row = None;
    if item.item_type == "Series" {
        let year_range = match (item.production_year, item.end_year) {
            (s, e) if s > 0 && e > 0 && e != s => format!("{s}-{e}"),
            (s, _) if s > 0 => format!("{s}"),
            _ => String::new(),
        };
        let genre_upper = item
            .genres
            .first()
            .map(|genre| genre.to_uppercase())
            .unwrap_or_default();
        let line = crate::meta::join_segments(
            [
                MetaSegment::new(year_range, MetaKind::Date),
                MetaSegment::plain(genre_upper),
            ],
            "  ",
        );
        if !line.is_empty() {
            rows.push(line);
        }
    }
    if !item.premiere_date.is_empty() {
        rows.push(vec![MetaSegment::new(
            format_release_date(&item.premiere_date),
            MetaKind::Date,
        )]);
    }
    if item.runtime_ticks > 0 {
        duration_row = Some(rows.len());
        rows.push(vec![MetaSegment::new(
            fmt_duration_hms(item.runtime_ticks / TICKS_PER_SECOND),
            MetaKind::Time,
        )]);
    }
    (rows, duration_row)
}

#[cfg(test)]
mod tests;
