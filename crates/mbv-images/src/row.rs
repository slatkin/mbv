//! Row-sized image requests (design D6): one image kind, the tag the item
//! declares for it, and the size its declared artwork arm asks for.
//!
//! A row shows the same image as its item's Hero, so the request addresses the
//! same source the Hero policy would (an episode's series image, for example).
//! Unlike the Hero's chain walk, the row request asks for exactly one kind: the
//! first in the row chain whose tag the addressed source declares. An item that
//! declares no tag in the chain asks for the whole chain, untagged. A Large or
//! Tile row prefers the item's own `Primary` image first and falls back to the
//! rest of the row chain when no `Primary` is declared (design D10).

use crate::{
    ImageFetchReq, ImageRendition, ImageSource, RowEmbyImage, RowRendition, RowSize,
    emby_row_cache_key,
};
use mbv_emby_model::{EmbyImageTags, EmbyItem};

/// The fixed row image chain, in preference order (design D6).
const ROW_IMAGE_KINDS: [&str; 4] = ["Thumb", "Backdrop", "Logo", "Primary"];

/// The image chain for Large and Tile rows (design D10): the item's own
/// `Primary` poster or cover first, falling back to the rest of the row chain
/// when the item declares no `Primary` (such as a home video that carries only
/// a `Thumb` or `Backdrop`).
const ROW_PRIMARY_FIRST_KINDS: [&str; 4] = ["Primary", "Thumb", "Backdrop", "Logo"];

/// The kind requested for an item whose only wanted image is its own `Primary`
/// (such as a Music artist).
const ROW_PRIMARY_KIND: &str = "Primary";

/// The `Row` request for one Emby item: the item its art is addressed to, its
/// series addressing, and the image tags that address declares. `square` is the
/// item's declared artwork arm, and `size` the painted size class the request
/// serves.
#[must_use]
pub fn emby_row_request(item: &EmbyItem, square: bool, size: RowSize) -> ImageFetchReq {
    emby_row_request_for(
        item.artwork_item_id(),
        &item.series_id,
        &item.artwork_tags(),
        square,
        size,
    )
}

/// The `Row` request for an Emby item's own `Primary` image, square: an item
/// whose only wanted image is its `Primary`, such as a Music artist, where the
/// chain's `Logo` or `Backdrop` would show a wordmark or a landscape instead of
/// the artist's picture. The tag is unknown, so the request is untagged.
#[must_use]
pub fn emby_row_primary_request(item_id: &str, size: RowSize) -> ImageFetchReq {
    ImageFetchReq {
        cache_key: emby_row_cache_key(item_id, None, size),
        item_id: item_id.to_owned(),
        series_id: String::new(),
        types: vec![ROW_PRIMARY_KIND.to_owned()],
        source: ImageSource::Emby,
        rendition: ImageRendition::Row(RowRendition {
            size,
            square: true,
            emby: None,
        }),
    }
}

/// The `Row` request from a raw address and declared tags. A caller whose row
/// is not an Emby item frame (a Music artist named only by its Service id)
/// passes an empty `series_id` and the default tags, which requests the chain
/// untagged.
#[must_use]
pub fn emby_row_request_for(
    item_id: &str,
    series_id: &str,
    tags: &EmbyImageTags,
    square: bool,
    size: RowSize,
) -> ImageFetchReq {
    let emby = row_image(tags, series_id, size);
    let types = emby.as_ref().map_or_else(
        || row_kinds(size).iter().map(ToString::to_string).collect(),
        |image| vec![image.kind.clone()],
    );
    ImageFetchReq {
        cache_key: emby_row_cache_key(item_id, emby.as_ref(), size),
        item_id: item_id.to_owned(),
        series_id: series_id.to_owned(),
        types,
        source: ImageSource::Emby,
        rendition: ImageRendition::Row(RowRendition { size, square, emby }),
    }
}

/// The image the request asks for: the Compact size walks the landscape-first
/// row chain, and the Large and Tile sizes prefer the item's own `Primary`
/// image before falling back to the rest of the chain (design D10).
fn row_image(tags: &EmbyImageTags, series_id: &str, size: RowSize) -> Option<RowEmbyImage> {
    row_kinds(size).iter().find_map(|kind| {
        let tag = declared_tag(tags, series_id, kind);
        (!tag.is_empty()).then(|| RowEmbyImage {
            kind: (*kind).to_owned(),
            tag: tag.to_owned(),
        })
    })
}

/// The image kinds a row of `size` walks, in order: the landscape-first row
/// chain for Compact, and `Primary` first with fallback to the rest of the
/// chain for Large and Tile (design D10).
const fn row_kinds(size: RowSize) -> &'static [&'static str] {
    match size {
        RowSize::Compact => &ROW_IMAGE_KINDS,
        RowSize::Large | RowSize::Tile => &ROW_PRIMARY_FIRST_KINDS,
    }
}

/// The tag the row chain's `kind` declares, read from the source the request
/// addresses: with a `series_id`, `Thumb` and `Backdrop` address the series
/// (`series_thumb`, `series_backdrops[0]`); without one they address the item
/// (`thumb`, `backdrops[0]`). `Primary` always addresses the item. The item DTO
/// declares no series Logo tag, so a series-addressed row never selects `Logo`.
fn declared_tag<'a>(tags: &'a EmbyImageTags, series_id: &str, kind: &str) -> &'a str {
    let series = !series_id.is_empty();
    match kind {
        "Thumb" if series => &tags.series_thumb,
        "Thumb" => &tags.thumb,
        "Backdrop" if series => tags.series_backdrops.first().map_or("", String::as_str),
        "Backdrop" => tags.backdrops.first().map_or("", String::as_str),
        "Logo" if series => "",
        "Logo" => &tags.logo,
        _ => &tags.primary,
    }
}
