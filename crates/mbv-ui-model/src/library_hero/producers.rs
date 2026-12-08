//! The artwork policy and hero producers (task 5.4, design D5; moved here by
//! task 1.7): one policy function per provider content type, one producer per
//! content type. The policy chooses the artwork shape from provider metadata —
//! never from the fetched image, and never from a destination — and returns the
//! Emby image-type chain and cache key; the producers fill [`HeroFacts`] with
//! plain `meta_rows` (no `Span`/`Style`/width — the header painter colours,
//! truncates and wraps).

mod artwork;
mod content;

use crate::library_hero::HeroFacts;

pub use self::artwork::{
    SERIES_IMAGE_CACHE_KEY_INFIX, abs_book_artwork_policy, abs_episode_artwork_policy,
    emby_artwork_policy, emby_source, feed_artwork_policy, music_album_artwork, music_album_source,
    series_image_cache_key,
};
pub use self::content::{
    emby_hero_meta_rows_plain, hero_content_abs_book, hero_content_abs_episode, hero_content_emby,
    hero_content_feed, hero_content_music_album, hero_content_queue,
    hero_content_series_with_episode, hero_content_twitch, seasons_label, series_years_range,
};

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

#[cfg(test)]
mod tests;
