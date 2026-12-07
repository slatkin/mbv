//! The GUI Library Hero's artwork (add-gui-library-panel design D5): the
//! picked item's art from the image cache, as the server sent it, and the
//! neighbour warm that fills the cache around the pick. The fetches
//! are issued here, as the TUI's hero projection issues its own, so the window
//! content never requests an image itself.
//!
//! `rows` holds the top-level row art model (gui-delineated-rows design D4): the
//! art state each row paints, its Hero artwork source, and the row cache read.

use mbv_music_model::MusicAlbum;
use mbv_queue::ServiceKind;
use mbv_ui_model::library_hero::producers::music_album_source;
use mbv_ui_model::library_hero::{ArtworkShape, ArtworkSource, painted_shape_for_pixels};
use mbv_ui_model::music_grouping::ArtistKey;

use crate::gui_core::GuiCore;
use mbv_client_core::App;
use mbv_client_core::dispatch::library::artist_lookup::ArtistNameLookup;
use mbv_images::SourceImage;

use super::tabs::MusicDestination;

mod rows;

pub(in crate::gui_core::gui_library) use self::rows::{
    ARTIST_NAME_ROW_ID_PREFIX, artist_id_row_source, artist_row_source, catalog_book_row_source,
    catalog_show_row_source, emby_media_kind, emby_row_source, episode_row_source, feed_media_kind,
    feed_row_source, queue_item_media_kind, upcoming_row_source,
};
pub use self::rows::{GuiRowArt, GuiRowMediaKind, GuiRowSource, artist_rows_in_view_id};
pub(crate) use self::rows::{
    audiobookshelf_updated_at_ms, queue_item_row_source, row_art, row_fetch_req,
};

/// The neighbour warm window's bounds (the TUI's grouped-Music rule,
/// `openspec/specs/music-library-hero/spec.md`): one entry behind the picked
/// one and three ahead of it, never the picked entry itself.
const HERO_WARM_BEHIND: usize = 1;
const HERO_WARM_AHEAD: usize = 3;

/// The Emby-side fetch parts of a Hero source — `(cache_key, item_id,
/// series_id, image_types)` — or `None` for a source this Client's Emby fetch
/// path does not cover, such as a Service-scoped Audiobookshelf cover. One
/// rule for every caller that turns a Hero's declared source into a fetch.
fn emby_fetch_parts(source: ArtworkSource) -> Option<(String, String, String, Vec<String>)> {
    match source {
        ArtworkSource::Emby {
            item_id,
            series_id,
            image_types,
            cache_key,
        } => Some((cache_key, item_id, series_id, image_types)),
        ArtworkSource::AudiobookshelfCover { .. } | ArtworkSource::SubsonicCover { .. } => None,
    }
}

/// What the Library Hero paints as its square artwork (design D5).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GuiLibraryArtwork {
    /// The album's cached artwork under `key`, as the server sent it. The
    /// window sizes and crops it: the TUI crops at its artwork box, and the
    /// window's `object-fit: cover` crops at the Hero's.
    Image { key: String, source: SourceImage },
    /// The album has no cached art and no fetch in flight.
    Placeholder,
    /// The album's art fetch is in flight or awaits its retry.
    Loading,
}

impl GuiCore {
    /// The image cache's source under `cache_key`, as the server sent it
    /// (`gui-change-driven-sections` design D7): the read-only read the GUI
    /// core answers `mbv-art` card requests with. It starts no fetch — the
    /// projections that own the fetches (`gui_library_artwork`,
    /// `queue_card_artwork`) do that — so an art request answers only what the
    /// cache already holds. The source's bytes clone once per request.
    #[must_use]
    pub fn gui_art_source(&self, cache_key: &str) -> Option<SourceImage> {
        art_source(&self.app, cache_key)
    }

    /// The source the Hero backdrop for the art cached under `cache_key`
    /// blurs (design D4): the tiny Backdrop image once it landed, and the
    /// Hero's own art when the item has no Backdrop image. `None` while the
    /// tiny image is still in flight, so the request answers `Missing` and the
    /// window asks again, rather than baking and keeping the wrong image.
    /// Like [`Self::gui_art_source`], it starts no fetch.
    #[must_use]
    pub fn gui_backdrop_source(&self, cache_key: &str) -> Option<(String, SourceImage)> {
        backdrop_source(&self.app, cache_key)
    }

    /// Project the Hero's artwork for the Service-neutral album `album` of
    /// the destination `dest` (design D5; add-subsonic-service design D2,
    /// D13).
    #[must_use]
    pub fn gui_library_artwork(
        &mut self,
        dest: MusicDestination,
        album: &MusicAlbum,
    ) -> GuiLibraryArtwork {
        library_artwork(&mut self.app, dest, album)
    }

    /// Project the artist page's artwork for `artist_key`
    /// (gui-music-artist-page design D5).
    #[must_use]
    pub fn gui_artist_artwork(
        &mut self,
        service: ServiceKind,
        artist_key: &ArtistKey,
    ) -> GuiLibraryArtwork {
        artist_artwork(&mut self.app, service, artist_key)
    }
}

/// The image cache's source under `cache_key`, as the server sent it
/// (`gui-change-driven-sections` design D7), over the `App` the GUI core owns.
#[must_use]
pub(in crate::gui_core::gui_library) fn art_source(
    app: &App,
    cache_key: &str,
) -> Option<SourceImage> {
    app.image_cache()
        .image(cache_key)
        .and_then(|entry| entry.source.clone())
}

/// The source the Hero backdrop for the art cached under `cache_key` blurs,
/// with the key it sits under: the tiny Backdrop image once it landed, the
/// Hero's own art when the item has no Backdrop image, and `None` while the
/// tiny image is in flight.
fn backdrop_source(app: &App, cache_key: &str) -> Option<(String, SourceImage)> {
    let backdrop_key = mbv_images::backdrop_cache_key(cache_key);
    match resolve_gui_art(app, &backdrop_key) {
        GuiLibraryArtwork::Image { key, source } => Some((key, source)),
        GuiLibraryArtwork::Loading => None,
        GuiLibraryArtwork::Placeholder => {
            art_source(app, cache_key).map(|source| (cache_key.to_owned(), source))
        }
    }
}

/// The artist page's artwork source for one Service artist identity
/// (gui-music-artist-page design D5; add-subsonic-service design D2): the
/// artist's own `Primary` image under the artist's `{id}:P` card key, through
/// the shared Hero art path. The source follows the Service that owns the
/// artist, as the album art does; a fallback name resolves its Emby artist id
/// through `ArtistNameLookup`, and no other Service names a Music artist this
/// path can resolve.
fn music_artist_source(
    app: &App,
    service: ServiceKind,
    artist_key: &ArtistKey,
) -> Option<ArtworkSource> {
    let id = match artist_key {
        ArtistKey::Service(id) => id.as_str(),
        ArtistKey::Fallback(name) => match service {
            ServiceKind::Emby => ArtistNameLookup::item_id(app, name)?,
            // The Audiobookshelf Service holds no Music, so it names no
            // artist. Subsonic resolves a fallback artist name once its folder
            // listing feeds the artist cache (task 9.6).
            ServiceKind::Audiobookshelf | ServiceKind::Subsonic => return None,
        },
    };
    if id.is_empty() {
        return None;
    }
    match service {
        ServiceKind::Emby => Some(ArtworkSource::Emby {
            item_id: id.to_owned(),
            series_id: String::new(),
            image_types: vec!["Primary".to_owned()],
            cache_key: mbv_images::emby_card_cache_key(id, ""),
        }),
        // Subsonic album and artist art arrives with its `ImageSource` in
        // task 9.5 of add-subsonic-service.
        ServiceKind::Audiobookshelf | ServiceKind::Subsonic => None,
    }
}

/// Project the artist page's artwork for `artist_key` (gui-music-artist-page
/// design D5): the artist's `Primary` image, fetched and resolved through the
/// shared Hero art path. A fallback name resolves its Service artist id
/// through `ArtistNameLookup`, as the row art does; a name with no resolved id
/// paints the placeholder.
#[must_use]
pub(in crate::gui_core::gui_library) fn artist_artwork(
    app: &mut App,
    service: ServiceKind,
    artist_key: &ArtistKey,
) -> GuiLibraryArtwork {
    if !app.image_cache().protocol_enabled() {
        return GuiLibraryArtwork::Placeholder;
    }
    let Some((cache_key, item_id, series_id, image_types)) =
        music_artist_source(app, service, artist_key).and_then(emby_fetch_parts)
    else {
        return GuiLibraryArtwork::Placeholder;
    };
    // A Music Hero fetches none (gui-hero-design-polish design D4): the artist
    // page blurs its own Primary art, so this projection starts the Primary
    // fetch alone and starts no tiny Backdrop fetch. `home_hero_artwork` — the
    // video heroes' shared path — also starts the tiny fetch, whose in-flight
    // state answers every backdrop request `Missing` and lets no bake run, so
    // the artist page's blur never painted on a first view (2026-11-27).
    let types: Vec<&str> = image_types.iter().map(String::as_str).collect();
    app.fetch_card_image(cache_key.clone(), item_id, series_id, &types);
    resolve_gui_art(app, &cache_key)
}

/// Pre-warm the Hero artwork of the entries neighbouring the picked one in
/// the painted order: the warm window is the TUI's grouped-Music rule
/// (`App::prefetch_neighbour_album_art`) over this Client's own projections —
/// one entry behind, three ahead, never the picked entry, whose art the Hero's
/// own fetch covers. `ids` is the visible order's identity per entry, `picked`
/// is the picked entry's index in it, and `source_of` derives an entry's Hero
/// source from the same producer the Hero's own fetch reads. Every fetch runs
/// through the shared navigation-idle gate, so fast navigation warms nothing,
/// and only an Emby-chained source warms: a Service-scoped Audiobookshelf
/// cover has no key this path fetches.
pub(in crate::gui_core::gui_library) fn warm_hero_neighbours(
    app: &mut App,
    ids: &[&str],
    picked: usize,
    source_of: impl Fn(&App, &str) -> Option<ArtworkSource>,
) {
    if !app.image_cache().protocol_enabled() || picked >= ids.len() {
        return;
    }
    let start = picked.saturating_sub(HERO_WARM_BEHIND);
    let end = (picked + HERO_WARM_AHEAD + 1).min(ids.len());
    for (offset, id) in ids[start..end].iter().enumerate() {
        if start + offset == picked {
            continue;
        }
        let Some((cache_key, item_id, series_id, image_types)) =
            source_of(app, id).and_then(emby_fetch_parts)
        else {
            continue;
        };
        let types: Vec<&str> = image_types.iter().map(String::as_str).collect();
        app.fetch_list_card_image_when_idle(cache_key, item_id, series_id, &types);
    }
}

/// Project the Hero's artwork for the Service-neutral album `album` of
/// `dest` (design D5; add-subsonic-service design D2, D13): the Service's own
/// album art source, fetched here and read from the image cache. The Emby arm
/// keeps the `AudioChild` chain under the album's `{id}:P` key; the Subsonic
/// arm fetches the folder's cover art under the destination's own library id,
/// so a cover of one folder never serves another. A Client that paints no
/// terminal protocols reads this state and hands the server's bytes to its own
/// presentation, as `App::queue_card_artwork` does for the visual slot.
#[must_use]
pub(in crate::gui_core::gui_library) fn library_artwork(
    app: &mut App,
    dest: MusicDestination,
    album: &MusicAlbum,
) -> GuiLibraryArtwork {
    if !app.image_cache().protocol_enabled() {
        return GuiLibraryArtwork::Placeholder;
    }
    if dest.service == ServiceKind::Subsonic {
        return subsonic_album_art(app, dest, album);
    }
    let Some((cache_key, item_id, series_id, image_types)) =
        music_album_source(album, dest.service).and_then(emby_fetch_parts)
    else {
        return GuiLibraryArtwork::Placeholder;
    };
    let types: Vec<&str> = image_types.iter().map(String::as_str).collect();
    app.fetch_card_image(cache_key.clone(), item_id, series_id, &types);
    resolve_gui_art(app, &cache_key)
}

/// The Subsonic album's Hero artwork (change `add-subsonic-service` design
/// D13): the cover the album's folder entry names, fetched under the
/// destination library's key at the Hero size. An album with no cover id, and
/// one whose destination names no listed folder, paint the placeholder and
/// fetch nothing until the list is reloaded.
fn subsonic_album_art(
    app: &mut App,
    dest: MusicDestination,
    album: &MusicAlbum,
) -> GuiLibraryArtwork {
    let (Some(library), Some(cover_id)) = (dest.library_ref(app), album.cover_id.as_deref()) else {
        return GuiLibraryArtwork::Placeholder;
    };
    if cover_id.is_empty() {
        return GuiLibraryArtwork::Placeholder;
    }
    let rendition = mbv_images::ImageRendition::Hero;
    let Some(cache_key) = app.subsonic_music_cover_key(&library.library_id, cover_id, &rendition)
    else {
        return GuiLibraryArtwork::Placeholder;
    };
    resolve_gui_art(app, &cache_key)
}

/// The Hero's art box: the declared policy arm, re-armed by the fetched
/// image's own pixels once the cache holds them — the rule the TUI's
/// [`mbv_ui_model::library_hero::HeroArtwork::painted_shape`] applies (design
/// D5). A `Primary` chain that serves a landscape still (an episode), or a
/// `Thumb` chain that falls through to the portrait poster, therefore paints
/// the box its image needs instead of the box its declaration named: without
/// this the GUI painted a 16:9 still inside a 3:4 box and a poster inside a
/// 16:9 band, where the TUI painted neither.
#[must_use]
pub(in crate::gui_core::gui_library) fn hero_shape(
    app: &App,
    declared: ArtworkShape,
    art: Option<&GuiLibraryArtwork>,
) -> ArtworkShape {
    let Some(GuiLibraryArtwork::Image { key, .. }) = art else {
        return declared;
    };
    let Some((width, height)) = app
        .image_cache()
        .image(key)
        .and_then(mbv_images::CachedImage::dimensions)
    else {
        return declared;
    };
    painted_shape_for_pixels(width, height)
}

/// The Hero's artwork for the artwork policy's declared Emby source
/// (add-gui-library-panel design D12, D15): the one dispatch every
/// destination's Emby-backed Hero runs, so a source the design excludes paints
/// no art in every Hero.
pub(in crate::gui_core::gui_library) fn emby_hero_art(
    app: &mut App,
    source: Option<&ArtworkSource>,
) -> Option<GuiLibraryArtwork> {
    match source {
        Some(ArtworkSource::Emby {
            item_id,
            series_id,
            image_types,
            cache_key,
        }) => Some(home_hero_artwork(
            app,
            cache_key,
            item_id,
            series_id,
            image_types,
        )),
        Some(ArtworkSource::AudiobookshelfCover { .. } | ArtworkSource::SubsonicCover { .. })
        | None => None,
    }
}

/// The Hero's artwork for an Audiobookshelf cover source: the Service-scoped
/// hero cover key (a book's or a show's), fetched and read from the image
/// cache. `None` with no Audiobookshelf server configured.
pub(in crate::gui_core::gui_library) fn abs_cover_art(
    app: &mut App,
    library_item_id: &str,
    book: bool,
) -> Option<GuiLibraryArtwork> {
    let cache_key = if book {
        app.audiobookshelf_book_cover_key(library_item_id)?
    } else {
        app.audiobookshelf_cover_key(library_item_id)?
    };
    Some(resolve_gui_art(app, &cache_key))
}

/// The Home Hero's artwork under the artwork policy's declared source
/// (add-gui-library-panel design D12): the policy chain and cache key the TUI
/// hero fetches, fetched here and read from the image cache.
pub(in crate::gui_core::gui_library) fn home_hero_artwork(
    app: &mut App,
    cache_key: &str,
    item_id: &str,
    series_id: &str,
    image_types: &[String],
) -> GuiLibraryArtwork {
    let types: Vec<&str> = image_types.iter().map(String::as_str).collect();
    app.fetch_card_image(
        cache_key.to_owned(),
        item_id.to_owned(),
        series_id.to_owned(),
        &types,
    );
    // The Hero's backdrop blurs a tiny Backdrop image of its own (design D4),
    // fetched beside the art it sits behind.
    app.fetch_backdrop_image(
        mbv_images::backdrop_cache_key(cache_key),
        item_id.to_owned(),
        series_id.to_owned(),
    );
    resolve_gui_art(app, cache_key)
}

/// One cast member's photo (gui-hero-design-polish design D3): the person's
/// Primary image under the person's own card key, fetched here and read from
/// the image cache. `None` with no id or no tag — the person paints their
/// initials — and `Some` with the fetch's loading state while it runs, so a
/// started fetch never looks like a person with no photo.
pub(in crate::gui_core::gui_library) fn emby_person_photo(
    app: &mut App,
    person_id: &str,
    image_tag: &str,
) -> Option<GuiLibraryArtwork> {
    if person_id.is_empty() || image_tag.is_empty() {
        return None;
    }
    // A cast photo paints as a small square circle, so it takes the square
    // row thumb (the Music artist's own Primary request), not the Hero size.
    let req = mbv_images::row::emby_row_primary_request(person_id);
    let cache_key = req.cache_key.clone();
    app.fetch_sized_image(req);
    Some(resolve_gui_art(app, &cache_key))
}

/// The cached art under `cache_key`, as the server sent it, or the empty
/// fetch's placeholder and the in-flight fetch's loading state — the queue
/// card's resolution. One resolution for every Library art: the Hero's box and
/// a row's box differ only in how the window sizes the image, never in the
/// bytes it holds.
pub(in crate::gui_core::gui_library) fn resolve_gui_art(
    app: &App,
    cache_key: &str,
) -> GuiLibraryArtwork {
    let source = app
        .image_cache()
        .image(cache_key)
        .and_then(|entry| entry.source.clone());
    match source {
        Some(source) => GuiLibraryArtwork::Image {
            key: cache_key.to_owned(),
            source,
        },
        None if app.image_cache().is_loading(cache_key)
            || app.image_cache().is_fetch_interrupted(cache_key) =>
        {
            GuiLibraryArtwork::Loading
        }
        None => GuiLibraryArtwork::Placeholder,
    }
}

#[cfg(test)]
mod tests;
