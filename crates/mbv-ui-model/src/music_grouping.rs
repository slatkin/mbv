use crate::sort_filter::{parse_album_folder_name, strip_article};
use crate::ui_util::natural_sort_key;
use mbv_music_model::{MusicAlbum, MusicArtistRef};
use std::collections::{HashMap, HashSet};
use std::hash::BuildHasher;
use std::time::Instant;

/// Monotonic counter identifying a loaded source snapshot for a music album
/// browse level. Bumped whenever the level's items change.
pub type SourceRevision = u64;

/// A resolving snapshot of a music album level. Records which album IDs
/// still need a terminal artist identity and which have already resolved.
#[derive(Clone, Debug)]
pub struct MusicGroupCandidate {
    pub revision: SourceRevision,
    pub parent_id: String,
    pub unresolved: HashSet<String>,
    pub resolved: HashMap<String, String>,
    pub created_at: Instant,
}

#[derive(Clone, Debug)]
pub struct GroupedAlbumEntry {
    pub album_index: usize,
    pub album_id: String,
    pub artist: String,
    /// Stable artist identity for this entry's group: the `ArtistItems` ID
    /// resolved against the settled display artist, or a deterministic
    /// fallback key when no payload identity applies. Never derived from
    /// display position.
    // Carried by task 1.3; first read by the Grouped Music tree owner
    // (task 2.1 of add-grouped-music-tree-browser).
    pub artist_key: ArtistKey,
    pub sort_key: String,
    pub year: String,
    pub name: String,
}

/// Stable identity of one settled artist group. `Service` carries the
/// resolved `ArtistItems` item ID — the only artist ID space mbv uses;
/// `/Artists` listing IDs never enter here. `Fallback` is the deterministic
/// grouping key for every absent, unmatched, or ambiguous `ArtistItems`
/// case: the settled display artist itself, so albums without valid
/// payload identity stay grouped exactly as they are today while equal
/// display names with distinct valid IDs stay separate.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ArtistKey {
    Service(String),
    Fallback(String),
}

/// A settled, source-derived grouping for one music album browse level:
/// resolved artist identities, display metadata, precomputed sort keys,
/// sorted album order, group boundaries, and identity lookups.
#[derive(Clone, Debug)]
pub struct GroupedAlbumCatalog {
    pub revision: SourceRevision,
    pub parent_id: String,
    /// Entries sorted by artist, displayed release year, then album name;
    /// `entries[i].album_index` indexes the raw `items` slice the catalog was
    /// built from.
    pub entries: Vec<GroupedAlbumEntry>,
    /// raw album index -> position in `entries`.
    pub index_to_entry: HashMap<usize, usize>,
    /// album id -> position in `entries`.
    pub id_to_entry: HashMap<String, usize>,
}

/// Per-music-album-level grouping lifecycle state.
#[derive(Clone, Debug)]
pub struct MusicGroupingState {
    pub revision: SourceRevision,
    pub candidate: Option<MusicGroupCandidate>,
    pub settled: Option<GroupedAlbumCatalog>,
}

impl Default for MusicGroupingState {
    fn default() -> Self {
        Self::new()
    }
}

impl MusicGroupingState {
    #[must_use]
    pub fn new() -> Self {
        Self {
            revision: 0,
            candidate: None,
            settled: None,
        }
    }
}

/// Synchronous artist resolution chain shared by catalog building and the
/// pre-settle render fallback: the album's tagged artist -> resolved lookup
/// (cache or fetch result) -> folder-name parse -> literal "Unknown Artist".
/// Never schedules artist resolution work.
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
/// synchronously, given the album-artist cache. Mirrors
/// `App::resolve_group_album_artist` without borrowing `App`.
fn resolve_group_album_artist<S: BuildHasher>(
    album_artist_cache: &HashMap<String, String, S>,
    album: &MusicAlbum,
) -> String {
    derive_album_artist(album, album_artist_cache.get(&album.id).map(String::as_str))
}

/// One album's display info plus its stable artist identity: the settled
/// catalog's resolved entry when available, otherwise the deterministic
/// fallback over the synchronous best-effort artist chain (design D2 of
/// `add-grouped-music-tree-browser`).
fn resolve_group_album<S: BuildHasher>(
    album_artist_cache: &HashMap<String, String, S>,
    albums: &[MusicAlbum],
    catalog: Option<&GroupedAlbumCatalog>,
    index: usize,
) -> (String, String, String, ArtistKey) {
    if let Some(cat) = catalog {
        let pos = cat.index_to_entry.get(&index).copied().unwrap_or(0);
        let entry = &cat.entries[pos];
        (
            entry.artist.clone(),
            entry.year.clone(),
            entry.name.clone(),
            entry.artist_key.clone(),
        )
    } else {
        let album = &albums[index];
        let artist = resolve_group_album_artist(album_artist_cache, album);
        let (year, name) = derive_album_display_name(album);
        let key = ArtistKey::Fallback(artist.clone());
        (artist, year, name, key)
    }
}

/// Builds the `(artist, year, album_name)` display info and stable artist
/// identity for every album (design D2 of `add-grouped-music-tree-browser`),
/// consuming the settled catalog when available (no artist derivation) and
/// falling back to a synchronous best-effort chain otherwise.
#[must_use]
pub fn group_album_plan<S: BuildHasher>(
    album_artist_cache: &HashMap<String, String, S>,
    albums: &[MusicAlbum],
    catalog: Option<&GroupedAlbumCatalog>,
) -> (Vec<(String, String, String)>, Vec<ArtistKey>) {
    let mut info = Vec::with_capacity(albums.len());
    let mut keys = Vec::with_capacity(albums.len());
    for i in 0..albums.len() {
        let (artist, year, name, key) = resolve_group_album(album_artist_cache, albums, catalog, i);
        info.push((artist, year, name));
        keys.push(key);
    }
    (info, keys)
}

/// The `matched_artist_item_id` rule over an album's `MusicArtistRef`s
/// (add-subsonic-service task 3.1): a pair applies only when its trimmed name
/// case-insensitively equals the settled display artist and its id is
/// non-empty, and only a single applicable pair resolves — zero matches, or
/// several equal-name pairs, resolve nothing rather than picking an
/// arbitrary first pair.
fn matched_artist_ref_id<'a>(refs: &'a [MusicArtistRef], display_artist: &str) -> Option<&'a str> {
    let target = display_artist.trim().to_lowercase();
    if target.is_empty() {
        return None;
    }
    let mut matched: Option<&str> = None;
    for pair in refs {
        if pair.id.is_empty() || pair.name.trim().to_lowercase() != target {
            continue;
        }
        if matched.is_some() {
            return None;
        }
        matched = Some(pair.id.as_str());
    }
    matched
}

/// Resolves an album's stable artist grouping key from its `MusicArtistRef`s
/// against the settled display artist. Pure: no app state, no network.
fn resolve_artist_key(album: &MusicAlbum, display_artist: &str) -> ArtistKey {
    match matched_artist_ref_id(&album.artist_refs, display_artist) {
        Some(id) => ArtistKey::Service(id.to_string()),
        None => ArtistKey::Fallback(display_artist.to_string()),
    }
}

/// Builds the settled grouped catalog for a source snapshot from the raw
/// album rows and a resolved artist lookup. Pure: no app state, no network.
pub fn build_grouped_album_catalog<S: std::hash::BuildHasher>(
    albums: &[MusicAlbum],
    resolved: &HashMap<String, String, S>,
) -> GroupedAlbumCatalog {
    let mut entries: Vec<GroupedAlbumEntry> = Vec::with_capacity(albums.len());
    for (album_index, album) in albums.iter().enumerate() {
        let artist = derive_album_artist(album, resolved.get(&album.id).map(String::as_str));
        let (year, name) = derive_album_display_name(album);
        let sort_key = natural_sort_key(strip_article(&artist));
        entries.push(GroupedAlbumEntry {
            album_index,
            album_id: album.id.clone(),
            artist: artist.clone(),
            artist_key: resolve_artist_key(album, &artist),
            sort_key,
            year,
            name,
        });
    }
    entries.sort_by_key(|entry| group_album_sort_key(&entry.artist, &entry.year, &entry.name));

    let mut index_to_entry = HashMap::with_capacity(entries.len());
    let mut id_to_entry = HashMap::with_capacity(entries.len());
    for (pos, entry) in entries.iter().enumerate() {
        index_to_entry.insert(entry.album_index, pos);
        id_to_entry.insert(entry.album_id.clone(), pos);
    }

    GroupedAlbumCatalog {
        revision: 0,
        parent_id: String::new(),
        entries,
        index_to_entry,
        id_to_entry,
    }
}
