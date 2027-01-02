//! Row-sized Library art (gui-delineated-rows design D4, D5, D6, D7): the art
//! state one top-level row paints, the source the row's Hero artwork policy
//! declares, and the cache read and `Row` request that source resolves to.
//!
//! A row shows the same image as its item's Hero, at a size near the painted
//! thumb (design D5). A projection never fetches: every frame reads the cache
//! (`row_art`), and only the in-view path (`super::super::rows_in_view`)
//! queues a `Row` fetch.

use mbv_audiobookshelf::{AudiobookshelfBook, AudiobookshelfShow};
use mbv_emby_model::{EmbyImageTags, EmbyItem, UpcomingPremiere};
use mbv_images::ImageFetchReq;
use mbv_queue::{
    AudiobookshelfBookQueueItem, AudiobookshelfItem, AudiobookshelfQueueItem, FeedEntry, FeedKind,
    FilesystemQueueItem, QueueItem,
};
use mbv_ui_model::library_hero::producers::{
    abs_book_artwork_policy, abs_episode_artwork_policy, emby_artwork_policy, feed_artwork_policy,
};
use mbv_ui_model::library_hero::{
    ArtworkShape, ArtworkSource, HeroArtwork, painted_shape_for_pixels,
};
use mbv_ui_model::music_grouping::ArtistKey;

use crate::gui_core::GuiCore;
use mbv_client_core::App;

use super::super::list_layout::{GuiListLayout, painted_row_size};

#[cfg(test)]
mod tests;

/// The media kind a row paints when it shows no image (design D4): the kind
/// icon of the missing and the no-source state. A book is its own kind (change
/// `add-opds-ebook-reader`, design D4), so a book row paints no music or video
/// icon in place of a cover.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GuiRowMediaKind {
    Audio,
    Video,
    Book,
}

/// The art one top-level Library row shows (design D4): its row-sized cached
/// image, a fetch in flight, a source that gave no image, or a row kind with
/// no art source.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GuiRowArt {
    /// The row's cached image under its row cache key. `square` comes from the
    /// image's own pixels: a square or portrait image shows whole, and a
    /// landscape image cover-fills the painted box.
    Image { key: String, square: bool },
    /// The row's image is not cached yet: its fetch is in flight, awaits its
    /// retry, or has not started because the row is out of view.
    Loading,
    /// The row's source answered with no usable image. Final.
    Missing,
    /// The row's kind declares no art source. Final, and no request is made.
    NoSource,
}

/// One row's image source (design D5, D6): what the row's Hero artwork policy
/// declares, in the terms a `Row` request and its cache key need.
#[derive(Clone, Debug, PartialEq)]
pub enum GuiRowSource {
    /// An Emby item's row chain: the addressed item, the series addressing the
    /// chain reads, the tags the item declares, and whether the declared arm
    /// is square.
    Emby {
        item_id: String,
        series_id: String,
        tags: EmbyImageTags,
        square: bool,
    },
    /// An Emby item's own `Primary` image, square (a Music artist).
    EmbyPrimary { item_id: String },
    /// An Audiobookshelf cover: the library item's id, whether it is a book,
    /// and the item's last update time in milliseconds (design D6).
    Audiobookshelf {
        library_item_id: String,
        book: bool,
        updated_at_ms: u64,
    },
    /// A Subsonic cover (`getCoverArt`, design D13): the library/folder id and
    /// cover art id.
    Subsonic {
        library_id: String,
        cover_id: String,
    },
    /// An OPDS book's cover (change `add-opds-ebook-reader`, design D4): the
    /// absolute cover URL the feed resolved, which is both the address the
    /// fetch asks and the identity its cache key carries.
    Opds { cover_href: String },
    /// A Filesystem album's cover (change `add-filesystem-service`, design D4):
    /// the album folder whose resolved cover this row shows. The folder's image
    /// or its first track's embedded picture is the core's own cache entry, so
    /// the source carries the album and the read touches no disk.
    Filesystem { album: String },
    /// An RSS/Atom feed entry's thumbnail or channel cover URL.
    Feed { image_url: String },
}

/// The row source of an Emby item's row (design D5): the item's Hero artwork
/// policy, so the row shows the image the item's Hero shows. A policy that
/// declares no source makes no request.
#[must_use]
pub(in crate::gui_core::gui_library) fn emby_row_source(item: &EmbyItem) -> Option<GuiRowSource> {
    let policy = emby_artwork_policy(item);
    emby_policy_source(&policy, item)
}

/// The row source an Emby item's Hero artwork policy declares: the policy's
/// declared arm sizes the request and its chain addresses the image. A policy
/// with no Emby source — the placeholder arms — declares none.
fn emby_policy_source(policy: &HeroArtwork, item: &EmbyItem) -> Option<GuiRowSource> {
    let Some(ArtworkSource::Emby { .. }) = &policy.source else {
        return None;
    };
    // The row addresses what the Hero addresses: a track's row asks the album
    // its art lives on, exactly as the track's Hero does, so the row shares the
    // album row's key.
    Some(emby_source(
        item.artwork_item_id(),
        &item.series_id,
        &item.artwork_tags(),
        policy.shape,
    ))
}

/// The row source of a Shows Upcoming row (design D5): the premiere's series
/// image, addressed to the series and tagged by the series item's own declared
/// images. A premiere whose series the Shows list does not carry requests the
/// chain untagged, as an item with no declared tag does.
#[must_use]
pub(in crate::gui_core::gui_library) fn upcoming_row_source(
    premiere: &UpcomingPremiere,
    series: Option<&EmbyItem>,
) -> GuiRowSource {
    let tags = series.map_or_else(EmbyImageTags::default, |item| item.image_tags.clone());
    emby_source(
        premiere.series_id.as_str(),
        "",
        &tags,
        ArtworkShape::Landscape,
    )
}

/// The row source of a Music artist row (design D5): the artist's own `Primary`
/// image, requested untagged because the artist row frame declares no tags.
/// Only a Service-named artist has one; the fallback identity has no source.
#[must_use]
pub(in crate::gui_core::gui_library) fn artist_row_source(artist_id: &str) -> GuiRowSource {
    GuiRowSource::EmbyPrimary {
        item_id: artist_id.to_owned(),
    }
}

/// The prefix a Service-named Music artist's `RowsInView` id carries (design
/// D7), so the core tells the Service identity from the fallback name.
pub(in crate::gui_core::gui_library) const ARTIST_ROW_ID_PREFIX: &str = "artist:";

/// The prefix a fallback Music artist's `RowsInView` id carries: the name the
/// albums were grouped by, which the core maps to a Service artist item id.
pub(in crate::gui_core::gui_library) const ARTIST_NAME_ROW_ID_PREFIX: &str = "artist-name:";

/// The id a Music artist row takes in `RowsInView` (design D7): the Service
/// identity the row was grouped by, or the fallback name when the Service
/// names no artist.
#[must_use]
pub fn artist_rows_in_view_id(artist: &ArtistKey) -> String {
    match artist {
        ArtistKey::Service(id) => format!("{ARTIST_ROW_ID_PREFIX}{id}"),
        ArtistKey::Fallback(name) => format!("{ARTIST_NAME_ROW_ID_PREFIX}{name}"),
    }
}

/// The prefix a Subsonic Music artist row's `RowsInView` id carries: the
/// library id and cover id of its representative album (`subsonic-cover:{lib}:{cover}`).
const SUBSONIC_COVER_ROW_ID_PREFIX: &str = "subsonic-cover:";

/// The `RowsInView` id for a Subsonic cover row.
#[must_use]
pub(in crate::gui_core::gui_library) fn subsonic_cover_rows_in_view_id(
    library_id: &str,
    cover_id: &str,
) -> String {
    format!("{SUBSONIC_COVER_ROW_ID_PREFIX}{library_id}:{cover_id}")
}

/// The row source a Subsonic cover `RowsInView` id names, if valid.
#[must_use]
pub(in crate::gui_core::gui_library) fn subsonic_cover_id_row_source(
    id: &str,
) -> Option<GuiRowSource> {
    let rest = id.strip_prefix(SUBSONIC_COVER_ROW_ID_PREFIX)?;
    let (library_id, cover_id) = rest.split_once(':')?;
    (!cover_id.is_empty()).then(|| GuiRowSource::Subsonic {
        library_id: library_id.to_owned(),
        cover_id: cover_id.to_owned(),
    })
}

/// The prefix a Filesystem album row's `RowsInView` id carries: the album
/// folder whose cover the row paints (`fs-cover:{album}`).
const FILESYSTEM_COVER_ROW_ID_PREFIX: &str = "fs-cover:";

/// The `RowsInView` id for a Filesystem album row's cover.
#[must_use]
pub(in crate::gui_core::gui_library) fn filesystem_cover_rows_in_view_id(album: &str) -> String {
    format!("{FILESYSTEM_COVER_ROW_ID_PREFIX}{album}")
}

/// The row source a Filesystem cover `RowsInView` id names, if valid.
#[must_use]
pub(in crate::gui_core::gui_library) fn filesystem_cover_id_row_source(
    id: &str,
) -> Option<GuiRowSource> {
    let album = id.strip_prefix(FILESYSTEM_COVER_ROW_ID_PREFIX)?;
    (!album.is_empty()).then(|| GuiRowSource::Filesystem {
        album: album.to_owned(),
    })
}

/// The row source of an OPDS book's cover (change `add-opds-ebook-reader`,
/// design D4): the cover URL the feed resolved, or none for a book that names
/// no cover, which paints its row without art.
#[must_use]
pub(in crate::gui_core::gui_library) fn opds_cover_row_source(
    cover_href: Option<&str>,
) -> Option<GuiRowSource> {
    let cover_href = cover_href.filter(|href| !href.is_empty())?;
    Some(GuiRowSource::Opds {
        cover_href: cover_href.to_owned(),
    })
}

/// The row source a Music artist row's `RowsInView` id names (design D5): the
/// Service artist's own image, and none for the fallback identity.
#[must_use]
pub(in crate::gui_core::gui_library) fn artist_id_row_source(id: &str) -> Option<GuiRowSource> {
    let artist_id = id.strip_prefix(ARTIST_ROW_ID_PREFIX)?;
    (!artist_id.is_empty()).then(|| artist_row_source(artist_id))
}

/// The row source of an Audiobookshelf book (design D5): the book artwork
/// policy's cover, keyed by the catalog record's last update time.
#[must_use]
pub(in crate::gui_core::gui_library) fn book_row_source(
    item: &AudiobookshelfBookQueueItem,
    updated_at_ms: u64,
) -> Option<GuiRowSource> {
    policy_row_source(&abs_book_artwork_policy(item), updated_at_ms)
}

/// The row source of an Audiobookshelf podcast episode (design D5): the episode
/// artwork policy's show cover, keyed by the show's last update time.
#[must_use]
pub(in crate::gui_core::gui_library) fn episode_row_source(
    item: &AudiobookshelfQueueItem,
    updated_at_ms: u64,
) -> Option<GuiRowSource> {
    policy_row_source(&abs_episode_artwork_policy(item), updated_at_ms)
}

/// The row source of a feed entry (design D5): the feed artwork policy's
/// entry thumbnail or channel cover URL when declared, else none.
#[must_use]
pub(in crate::gui_core::gui_library) fn feed_row_source(entry: &FeedEntry) -> Option<GuiRowSource> {
    policy_row_source(&feed_artwork_policy(entry), 0)
}

/// The row source of a catalog record's cover (design D5): `None` when the
/// record declares no cover, else its library item keyed by its update time.
fn catalog_cover_row_source(
    library_item_id: &str,
    cover_path: Option<&str>,
    book: bool,
    updated_at_ms: u64,
) -> Option<GuiRowSource> {
    cover_path
        .is_some_and(|cover| !cover.is_empty())
        .then(|| GuiRowSource::Audiobookshelf {
            library_item_id: library_item_id.to_owned(),
            book,
            updated_at_ms,
        })
}

/// The row source of a book catalog record (design D5), for a caller that holds
/// the record rather than its queue item: the same book artwork policy over the
/// record's cover, keyed by its update time.
#[must_use]
pub(in crate::gui_core::gui_library) fn catalog_book_row_source(
    book: &AudiobookshelfBook,
) -> Option<GuiRowSource> {
    catalog_cover_row_source(
        &book.library_item_id,
        book.cover_path.as_deref(),
        true,
        book.updated_at_ms,
    )
}

/// The row source of a podcast show's catalog record (design D5), for a caller
/// that holds the record rather than an episode's queue item: the episode
/// artwork policy names the parent show's cover, so the show's own record keys
/// the row. A show that declares no cover names no source.
#[must_use]
pub(in crate::gui_core::gui_library) fn catalog_show_row_source(
    show: &AudiobookshelfShow,
) -> Option<GuiRowSource> {
    catalog_cover_row_source(
        &show.library_item_id,
        show.cover_path.as_deref(),
        false,
        show.updated_at_ms,
    )
}

/// The media kind an Emby item's row shows without art (design D4).
#[must_use]
pub(in crate::gui_core::gui_library) fn emby_media_kind(item: &EmbyItem) -> GuiRowMediaKind {
    if item.is_audio() {
        GuiRowMediaKind::Audio
    } else {
        GuiRowMediaKind::Video
    }
}

/// The media kind a feed entry's row shows without art (design D4): the
/// declared `FeedKind::Audio` is audio, and every other entry is video.
#[must_use]
pub(in crate::gui_core::gui_library) fn feed_media_kind(entry: &FeedEntry) -> GuiRowMediaKind {
    if matches!(entry.feed_kind, Some(FeedKind::Audio)) {
        GuiRowMediaKind::Audio
    } else {
        GuiRowMediaKind::Video
    }
}

/// The media kind a queue item's row shows without art (design D4): an Emby
/// item's own kind, an Audiobookshelf book or episode's audio, a feed entry's
/// declared kind, and a Twitch stream's video. A Subsonic track and a Filesystem
/// track are audio.
#[must_use]
pub(in crate::gui_core::gui_library) fn queue_item_media_kind(item: &QueueItem) -> GuiRowMediaKind {
    match item {
        QueueItem::Emby(emby) => emby_media_kind(emby),
        QueueItem::Feed(entry) => feed_media_kind(entry),
        QueueItem::Audiobookshelf(_) | QueueItem::Subsonic(_) | QueueItem::Filesystem(_) => {
            GuiRowMediaKind::Audio
        }
        QueueItem::Twitch(_) => GuiRowMediaKind::Video,
    }
}

impl GuiCore {
    /// The art `source` resolves to for one row (design D4, D7): the cache
    /// read alone, so a cached row out of view still shows its image. A source
    /// with no row cache key — the Service setup the key needs is absent —
    /// shows no image, and a source that declares none is the no-source state.
    /// `layout` is the list's List layout, so the read names the size its rows
    /// request (design D10).
    #[must_use]
    pub fn gui_row_art(
        &self,
        layout: Option<GuiListLayout>,
        source: Option<&GuiRowSource>,
    ) -> GuiRowArt {
        row_art(&self.app, layout, source)
    }
}

/// The art `source` resolves to for one row (design D4, D7), over the `App`
/// the GUI core owns: the cache read alone, so a cached row out of view still
/// shows its image. A source with no row cache key — the Service setup the key
/// needs is absent — shows no image, and a source that declares none is the
/// no-source state.
///
/// `layout` is the List layout of the list the row paints in (design D10): the
/// size class it names is the size the row's key carries, so the read names the
/// image the rows in view request and a layout change paints the loading state
/// until the new size arrives.
#[must_use]
pub(crate) fn row_art(
    app: &App,
    layout: Option<GuiListLayout>,
    source: Option<&GuiRowSource>,
) -> GuiRowArt {
    let Some(source) = source else {
        return GuiRowArt::NoSource;
    };
    let Some(key) = row_cache_key(app, layout, source) else {
        return GuiRowArt::Missing;
    };
    let Some(entry) = app.image_cache().image(&key) else {
        return GuiRowArt::Loading;
    };
    if !entry.has_art() {
        return GuiRowArt::Missing;
    }
    GuiRowArt::Image {
        square: entry.dimensions().is_some_and(|(width, height)| {
            painted_shape_for_pixels(width, height) != ArtworkShape::Landscape
        }),
        key,
    }
}

/// The row cache key `source` names at `layout`'s size class (design D6, D10),
/// or `None` when the Service setup the key needs is absent.
fn row_cache_key(
    app: &App,
    layout: Option<GuiListLayout>,
    source: &GuiRowSource,
) -> Option<String> {
    let size = painted_row_size(layout);
    match source {
        GuiRowSource::Emby {
            item_id,
            series_id,
            tags,
            square,
        } => Some(
            mbv_images::row::emby_row_request_for(item_id, series_id, tags, *square, size)
                .cache_key,
        ),
        GuiRowSource::EmbyPrimary { item_id } => {
            Some(mbv_images::row::emby_row_primary_request(item_id, size).cache_key)
        }
        GuiRowSource::Audiobookshelf {
            library_item_id,
            updated_at_ms,
            ..
        } => app
            .audiobookshelf_server_url()
            .map(|url| mbv_images::abs_row_cache_key(&url, library_item_id, *updated_at_ms, size)),
        GuiRowSource::Subsonic {
            library_id,
            cover_id,
        } => Some(mbv_images::subsonic_cover_cache_key(
            library_id,
            cover_id,
            mbv_images::SUBSONIC_ROW_COVER_SIZE,
        )),
        GuiRowSource::Opds { cover_href } => Some(mbv_images::opds_cover_cache_key(cover_href)),
        GuiRowSource::Filesystem { album } => {
            app_filesystem_cover_key(app, album, mbv_images::FILESYSTEM_ROW_COVER_SIZE)
        }
        GuiRowSource::Feed { image_url } => Some(mbv_images::feed_art_cache_key(image_url)),
    }
}

/// The Filesystem cover cache key of `album` at `size` (change
/// `add-filesystem-service`, design D4), or `None` while the album records no
/// cover. It reads the core's cover cache alone, so the row's key costs no disk
/// read, and a recorded miss keeps answering `None` until the list reloads.
fn app_filesystem_cover_key(app: &App, album: &str, size: u32) -> Option<String> {
    let path = app.filesystem_album_cover(album)?.path().to_str()?;
    Some(mbv_images::filesystem_cover_cache_key(path, size))
}

/// The `Row` request that fills `source` at `layout`'s size class (design D5,
/// D6, D10), or `None` when the Service setup it needs is absent.
pub(crate) fn row_fetch_req(
    app: &App,
    layout: Option<GuiListLayout>,
    source: &GuiRowSource,
) -> Option<ImageFetchReq> {
    let size = painted_row_size(layout);
    match source {
        GuiRowSource::Emby {
            item_id,
            series_id,
            tags,
            square,
        } => Some(mbv_images::row::emby_row_request_for(
            item_id, series_id, tags, *square, size,
        )),
        GuiRowSource::EmbyPrimary { item_id } => {
            Some(mbv_images::row::emby_row_primary_request(item_id, size))
        }
        GuiRowSource::Audiobookshelf {
            library_item_id,
            book,
            updated_at_ms,
        } => app.audiobookshelf_row_request(library_item_id, *book, *updated_at_ms, size),
        GuiRowSource::Subsonic {
            library_id,
            cover_id,
        } => app.subsonic_row_request(library_id, cover_id, size),
        // A cover is the feed's own URL, so it takes no row size: the request
        // the Hero's cover makes is the one the row makes, and both read the
        // bytes it lands under (design D4).
        GuiRowSource::Opds { cover_href } => app.opds_cover_request(cover_href),
        GuiRowSource::Filesystem { album } => {
            let rendition = mbv_images::ImageRendition::Row(mbv_images::RowRendition {
                size,
                square: true,
                emby: None,
            });
            let cover = app.filesystem_album_cover(album)?;
            app.filesystem_cover_request(cover, &rendition)
        }
        GuiRowSource::Feed { image_url } => Some(app.feed_art_request(image_url)),
    }
}

/// The row art source of a queue item's row (design D5): its provider's Hero
/// artwork policy, with the catalog's update time for an Audiobookshelf cover.
#[must_use]
pub(crate) fn queue_item_row_source(app: &App, item: &QueueItem) -> Option<GuiRowSource> {
    match item {
        QueueItem::Emby(emby) => emby_row_source(emby),
        QueueItem::Audiobookshelf(AudiobookshelfItem::Episode(episode)) => {
            let updated_at = audiobookshelf_updated_at_ms(app, &episode.library_item_id);
            episode_row_source(episode, updated_at)
        }
        QueueItem::Audiobookshelf(AudiobookshelfItem::Book(book)) => {
            let updated_at = audiobookshelf_updated_at_ms(app, &book.library_item_id);
            book_row_source(book, updated_at)
        }
        QueueItem::Feed(entry) => feed_row_source(entry),
        // A track's row art source rides the Subsonic image source (task 9.5),
        // so it declares none until then.
        QueueItem::Twitch(_) | QueueItem::Subsonic(_) => None,
        QueueItem::Filesystem(item) => filesystem_row_source(app, item),
    }
}

/// The row source of a Filesystem track (change `add-filesystem-service`, design
/// D4): its album's cover, and only for a track this machine holds. Another
/// machine's track paints the media-kind placeholder, because its files are not
/// this machine's to read, and the album's cover is the core's own resolved
/// entry, so the read touches no disk.
fn filesystem_row_source(app: &App, item: &FilesystemQueueItem) -> Option<GuiRowSource> {
    if item.origin != app.filesystem_origin() {
        return None;
    }
    let album = filesystem_track_album(app, item)?;
    Some(GuiRowSource::Filesystem { album })
}

/// The album folder of a Filesystem queue item (change `add-filesystem-service`,
/// design D4): the folder its album's cover and track count are cached under. It
/// is the core's own album-depth rule, so a track of a disc folder resolves to
/// the album folder that holds the disc rather than to the disc itself.
fn filesystem_track_album(app: &App, item: &FilesystemQueueItem) -> Option<String> {
    app.filesystem_album_folder(&item.library, &item.path)
}

/// The last update time the browse catalogs hold for a library item (design
/// D6), or `0` when no catalog carries it — the row key's unknown arm.
pub(crate) fn audiobookshelf_updated_at_ms(app: &App, library_item_id: &str) -> u64 {
    app.audiobookshelf_browse_states()
        .iter()
        .flat_map(|state| state.shows.iter())
        .find(|show| show.library_item_id == library_item_id)
        .map(|show| show.updated_at_ms)
        .or_else(|| {
            app.audiobookshelf_book_states()
                .iter()
                .flat_map(|state| state.books.iter())
                .find(|book| book.library_item_id == library_item_id)
                .map(|book| book.updated_at_ms)
        })
        .unwrap_or(0)
}

/// One Emby row source, from the item's address and the tags it declares.
fn emby_source(
    item_id: &str,
    series_id: &str,
    tags: &EmbyImageTags,
    shape: ArtworkShape,
) -> GuiRowSource {
    GuiRowSource::Emby {
        item_id: item_id.to_owned(),
        series_id: series_id.to_owned(),
        tags: tags.clone(),
        square: painted_square(shape),
    }
}

/// The row source an Audiobookshelf cover policy declares: the book and
/// episode policies both name the Service-scoped cover, and the catalog's last
/// update time keys the row's bytes. A policy with no cover declares none.
fn policy_row_source(policy: &HeroArtwork, updated_at_ms: u64) -> Option<GuiRowSource> {
    match &policy.source {
        Some(ArtworkSource::AudiobookshelfCover {
            library_item_id,
            book,
        }) => Some(GuiRowSource::Audiobookshelf {
            library_item_id: library_item_id.clone(),
            book: *book,
            updated_at_ms,
        }),
        Some(ArtworkSource::FeedImage { url }) => Some(GuiRowSource::Feed {
            image_url: url.clone(),
        }),
        Some(ArtworkSource::Emby { .. } | ArtworkSource::SubsonicCover { .. }) | None => None,
    }
}

/// Whether a declared artwork arm asks for a square row image (design D6):
/// only `Square` does; `Landscape` and `Portrait` both cover-fill the painted
/// box at one width.
fn painted_square(shape: ArtworkShape) -> bool {
    shape == ArtworkShape::Square
}
