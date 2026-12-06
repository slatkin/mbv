use crate::sort_filter::{parse_album_folder_name, strip_article};
use crate::ui_util::natural_sort_key;
use mbv_music_model::MusicAlbum;
use std::collections::HashMap;
use std::hash::BuildHasher;

/// Stable identity of one artist group. `Service` carries the
/// resolved `ArtistItems` item ID — the only artist ID space mbv uses;
/// `/Artists` listing IDs never enter here. `Fallback` is the deterministic
/// grouping key for every absent, unmatched, or ambiguous `ArtistItems`
/// case: the display artist itself, so albums that name no usable artist
/// identity stay grouped by name while equal display names with distinct
/// valid IDs stay separate.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ArtistKey {
    Service(String),
    Fallback(String),
}

/// Synchronous artist resolution chain for one grouped album row: the album's
/// tagged artist -> resolved lookup (cache or fetch result) -> folder-name
/// parse -> literal "Unknown Artist". Never schedules artist resolution work.
#[must_use]
pub fn derive_album_artist(album: &MusicAlbum, resolved: Option<&str>) -> String {
    if !album.artist.is_empty() {
        return album.artist.clone();
    }
    if let Some(artist) = resolved
        && !artist.is_empty()
    {
        return artist.to_string();
    }
    if let Some((artist, _, _)) = parse_album_folder_name(&album.name) {
        return artist;
    }
    "Unknown Artist".to_string()
}

/// Display `(year, album_name)` for an album row, mirroring the renderer's
/// rule: a tagged album artist selects the tagged year and the raw display
/// name, otherwise a folder-name parse wins.
#[must_use]
pub fn derive_album_display_name(album: &MusicAlbum) -> (String, String) {
    if !album.artist.is_empty() {
        let year_str = if album.year > 0 {
            album.year.to_string()
        } else {
            String::new()
        };
        (year_str, album.name.clone())
    } else if let Some((_, year, name)) = parse_album_folder_name(&album.name) {
        let year_str = if year > 0 {
            year.to_string()
        } else {
            String::new()
        };
        (year_str, name)
    } else {
        (String::new(), album.name.clone())
    }
}

/// Extracts the four-digit year shown on an album row from its year text.
///
/// The first four ASCII digits win, whatever hidden or odd characters sit
/// among them, so a tag quirk cannot turn a dated album into an undated one.
fn parse_displayed_year(year: &str) -> Option<u32> {
    let mut value = 0_u32;
    let mut digits = 0_u8;
    for ch in year.chars().filter(char::is_ascii_digit).take(4) {
        value = value * 10 + ch.to_digit(10)?;
        digits += 1;
    }
    (digits == 4 && value > 0).then_some(value)
}

/// One grouped album's full display order key; undated albums sort last.
fn group_album_sort_key(artist: &str, year: &str, name: &str) -> (String, (bool, u32), String) {
    let year = parse_displayed_year(year);
    (
        natural_sort_key(strip_article(artist)),
        (year.is_none(), year.unwrap_or_default()),
        natural_sort_key(name),
    )
}

/// Orders grouped album facts by artist, displayed release year, then album name.
///
/// The input triples are `(artist, year, album_name)`. The year is the same
/// text the row paints, so a provider order or tag quirk cannot disagree with
/// the displayed year. Undated albums follow dated ones; equal years fall
/// back to the album name, then to the input order.
#[must_use]
pub fn sorted_group_album_order(album_info: &[(String, String, String)]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..album_info.len()).collect();
    order.sort_by_key(|&index| {
        let (artist, year, name) = &album_info[index];
        group_album_sort_key(artist, year, name)
    });
    order
}

/// Resolves the display artist for an album row in the grouped music views
/// synchronously, given the album-artist cache.
fn resolve_group_album_artist<S: BuildHasher>(
    album_artist_cache: &HashMap<String, String, S>,
    album: &MusicAlbum,
) -> String {
    derive_album_artist(album, album_artist_cache.get(&album.id).map(String::as_str))
}

/// Builds the `(artist, year, album_name)` display info and stable artist
/// identity for every album from the raw album rows and the App's
/// album-artist read, through the synchronous best-effort artist chain.
#[must_use]
pub fn group_album_plan<S: BuildHasher>(
    album_artist_cache: &HashMap<String, String, S>,
    albums: &[MusicAlbum],
) -> (Vec<(String, String, String)>, Vec<ArtistKey>) {
    let mut info = Vec::with_capacity(albums.len());
    let mut keys = Vec::with_capacity(albums.len());
    for album in albums {
        let artist = resolve_group_album_artist(album_artist_cache, album);
        let (year, name) = derive_album_display_name(album);
        keys.push(ArtistKey::Fallback(artist.clone()));
        info.push((artist, year, name));
    }
    (info, keys)
}
