//! The pure mappers each Global Search worker runs over its Service's own
//! answer (design D3 of `expand-global-search-services`).
//!
//! Nothing here reads `App`: a Service's worker snapshots what it needs, hands
//! it to one orchestrator, and sends the result. That keeps every layout rule
//! -- Subsonic's album-only shape against its `["group", "album"]` one,
//! Audiobookshelf's 0-episode shows and its cached episodes, and each Service's
//! hit cap -- testable with no server, no thread, and no `App`.

use mbv_audiobookshelf::{
    AudiobookshelfDownloadedEpisode, AudiobookshelfError, AudiobookshelfFailureClass,
    AudiobookshelfSearchResults,
};
use mbv_emby_model::EmbyItem;
use mbv_subsonic::{Search2Album, Search2Artist, Search2Song, SearchResult2, SubsonicError};
use mbv_ui_model::context_menu::FindInLibraryRequest;
use mbv_ui_model::search_sidebar::{GlobalSearchHit, is_navigable_type};
use std::collections::{HashMap, HashSet};

use super::matches_query;

/// The cap one Service's answer is held to, so one large catalog never
/// crowds the other Services out of the dropdown.
pub(in crate::app) const MAX_HITS_PER_SERVICE: usize = 25;

/// The rows one Emby search asks its server for. The cap applies after the
/// navigable-type filter, and `search_items` sends no `IncludeItemTypes`, so the
/// request has to ask for more than the cap: a query whose first
/// [`MAX_HITS_PER_SERVICE`] matches are all a kind Find in Library cannot
/// navigate to would otherwise answer with no rows at all (PR 1165 review).
pub(in crate::app) const EMBY_SEARCH_REQUEST_HITS: usize = 100;

/// One Emby search's items as Global Search hits: the kinds Find in Library can
/// navigate to, the first [`MAX_HITS_PER_SERVICE`] of them.
///
/// A series' child — an episode, a season — answers only when the query names it
/// itself ([`matched_by_own_name`]): Emby matches such a row on its series' name
/// too, so one matching show would otherwise fill the group with every episode
/// under it, each row painting the show's title again. An item the answer lists
/// twice lands once, so no two rows carry one `GuiRowKey` (PR 1165 review).
#[must_use]
pub(in crate::app) fn map_emby_search_hits(
    items: Vec<EmbyItem>,
    query: &str,
) -> Vec<GlobalSearchHit> {
    let query = query.trim().to_lowercase();
    let mut hits = dedupe(
        items
            .into_iter()
            .filter(|item| is_navigable_type(&item.item_type))
            .filter(|item| matched_by_own_name(item, &query))
            .map(|item| emby_hit(&item))
            .collect(),
    );
    hits.truncate(MAX_HITS_PER_SERVICE);
    hits
}

/// Whether `item` answers `query` (already trimmed and lowercased) by a name of
/// its own, or carries no series name a match could come from instead.
///
/// A row under a series — an episode, a season — is the one case Emby brings
/// back on a name its row does not paint: the answer names the series, and every
/// child of it matches. The series' own row is the answer there, so the child
/// stays only when the query holds part of the child's own name (`pilot` for
/// *Lost*'s *Pilot*).
fn matched_by_own_name(item: &EmbyItem, query: &str) -> bool {
    item.series_name.is_empty() || matches_query(&item.name, query)
}

fn emby_hit(item: &EmbyItem) -> GlobalSearchHit {
    let (title, episode_title) = item.display_name_parts();
    GlobalSearchHit {
        key: format!("emby:{}", item.id),
        title,
        subtitle: emby_subtitle(item, episode_title.as_deref()),
        target: FindInLibraryRequest::Emby {
            item_id: item.id.clone(),
            item_type: item.item_type.clone(),
        },
        // The answer's own item, because the Emby menu builder reads it and no
        // store holds a row this library never listed.
        menu_item: Some(Box::new(item.clone())),
    }
}

/// The second display line of one Emby hit: the media kind, and the context
/// that tells two same-named rows apart (design D3). An audio row names the
/// album its track sits on before its artist: one track title by one artist on
/// two albums is two rows, and only the album tells them apart (PR 1165 review).
fn emby_subtitle(item: &EmbyItem, episode_title: Option<&str>) -> String {
    match item.item_type.as_str() {
        "Episode" => context_label("Episode", &[episode_title]),
        "Audio" => context_label(
            "Track",
            &[
                Some(item.album.as_str()),
                non_blank(&item.track_artist).or_else(|| non_blank(&item.artist)),
            ],
        ),
        "MusicAlbum" => context_label("Album", &[Some(item.artist.as_str())]),
        "MusicArtist" => "Artist".to_owned(),
        // The remaining navigable kinds name themselves.
        named => named.to_owned(),
    }
}

/// One folder's `search2` answer as its row groups in display order: the
/// artists, the albums, then the tracks (design D3).
///
/// `album_only` selects how the answer's album list reads. In the album-only
/// shape a root folder holds the albums themselves, so the `search2.artist`
/// entries are albums and the `search2.album` entries are their disc folders,
/// which no row addresses. In the `["group", "album"]` shape an album is a
/// folder inside a group folder, so the `search2.album` entries are the albums
/// and carry the group their queue items name.
///
/// `search2.artist` never becomes an artist row: the artist rows Global Search
/// addresses are the tag-voted display names `cached_artists` holds for this
/// folder and the `artist` tags the answer carries, never a raw folder name.
#[must_use]
fn subsonic_kind_groups(
    folder_id: &str,
    album_only: bool,
    query: &str,
    cached_artists: &[String],
    result: &SearchResult2,
) -> [Vec<GlobalSearchHit>; 3] {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return [Vec::new(), Vec::new(), Vec::new()];
    }
    let albums = if album_only {
        root_album_hits(folder_id, &result.artist)
    } else {
        folder_album_hits(folder_id, &result.album)
    };
    [
        artist_hits(folder_id, &query, cached_artists, result),
        albums,
        track_hits(folder_id, &result.song),
    ]
}

/// The artist rows the answer names, once each: `cached_artists` (the names the
/// folder's own tracks voted) plus the `artist` tags of the albums and tracks it
/// matched, case-insensitively deduplicated and kept only where the name holds
/// `query` (already trimmed and lowercased).
fn artist_hits(
    folder_id: &str,
    query: &str,
    cached_artists: &[String],
    result: &SearchResult2,
) -> Vec<GlobalSearchHit> {
    let mut seen = HashSet::new();
    let candidates = cached_artists.iter().map(String::as_str).chain(
        result
            .album
            .iter()
            .filter_map(|album| album.artist.as_deref()),
    );
    let candidates = candidates.chain(result.song.iter().filter_map(|song| song.artist.as_deref()));
    let mut hits = Vec::new();
    for candidate in candidates {
        let Some(name) = non_blank(candidate) else {
            continue;
        };
        let lower = name.to_lowercase();
        if !lower.contains(query) || !seen.insert(lower.clone()) {
            continue;
        }
        hits.push(GlobalSearchHit {
            key: format!("sub:artist:{folder_id}:{lower}"),
            title: name.to_owned(),
            subtitle: "Artist".to_owned(),
            target: FindInLibraryRequest::Subsonic {
                library_id: folder_id.to_owned(),
                group_id: None,
                artist_name: Some(name.to_owned()),
                album_id: None,
                track_id: None,
            },
            // A Subsonic menu builder resolves the row's ids from `target`
            // alone, so an artist row's albums are no part of the hit.
            menu_item: None,
        });
    }
    hits
}

/// The album rows of the album-only shape: the `search2.artist` entries are the
/// folder's albums, as the shape's one level holds them.
fn root_album_hits(folder_id: &str, entries: &[Search2Artist]) -> Vec<GlobalSearchHit> {
    entries
        .iter()
        .map(|entry| GlobalSearchHit {
            key: format!("sub:album:{folder_id}:{}", entry.id),
            title: entry.name.clone().unwrap_or_default(),
            subtitle: "Album".to_owned(),
            target: FindInLibraryRequest::Subsonic {
                library_id: folder_id.to_owned(),
                group_id: None,
                artist_name: None,
                album_id: Some(entry.id.clone()),
                track_id: None,
            },
            menu_item: None,
        })
        .collect()
}

/// The album rows of the `["group", "album"]` shape: each `search2.album` entry
/// is an album folder inside the group folder `parent` names.
fn folder_album_hits(folder_id: &str, albums: &[Search2Album]) -> Vec<GlobalSearchHit> {
    albums
        .iter()
        .map(|album| GlobalSearchHit {
            key: format!("sub:album:{folder_id}:{}", album.id),
            title: album
                .title
                .clone()
                .or_else(|| album.album.clone())
                .unwrap_or_default(),
            subtitle: context_label("Album", &[album.artist.as_deref()]),
            target: FindInLibraryRequest::Subsonic {
                library_id: folder_id.to_owned(),
                group_id: album.parent.clone(),
                artist_name: None,
                album_id: Some(album.id.clone()),
                track_id: None,
            },
            menu_item: None,
        })
        .collect()
}

/// The track rows of the answer. A track's album row is the folder it sits in
/// (`song.parent`), never the ID3 `albumId` the wire omits: only a folder is a
/// directory the library lists. The line under the title still names the album
/// the answer tags the track with (`song.album`), because one track title by one
/// artist on two albums is two rows and only that tag tells them apart (PR 1165
/// review).
fn track_hits(folder_id: &str, songs: &[Search2Song]) -> Vec<GlobalSearchHit> {
    songs
        .iter()
        .map(|song| GlobalSearchHit {
            key: format!("sub:track:{folder_id}:{}", song.id),
            title: song.title.clone().unwrap_or_default(),
            subtitle: context_label("Track", &[song.album.as_deref(), song.artist.as_deref()]),
            target: FindInLibraryRequest::Subsonic {
                library_id: folder_id.to_owned(),
                group_id: None,
                artist_name: None,
                album_id: song.parent.clone(),
                track_id: Some(song.id.clone()),
            },
            menu_item: None,
        })
        .collect()
}

/// One library's cached podcast catalog, as Global Search reads it (design D3):
/// the shows the catalog holds and the downloaded episodes whose own title
/// matched the query.
///
/// A library's search only sees what that library's index holds, so an episode
/// the Client downloaded but the index does not carry would otherwise never
/// answer; every cached episode lands exactly as a server hit lands. The shows
/// are the other half: a server episode names its show by id alone, so its
/// subtitle reads the title the Podcasts tree lists that show under (PR 1165
/// review).
pub(in crate::app) struct CachedPodcastLibrary {
    pub(in crate::app) library_id: String,
    /// The library's shows, as the `(show id, title)` pairs the Podcasts tree
    /// lists them under.
    pub(in crate::app) shows: Vec<(String, String)>,
    pub(in crate::app) episodes: Vec<AudiobookshelfDownloadedEpisode>,
}

/// One library's search answer as Global Search hits (design D3): its books,
/// then its podcasts, then its episodes, capped at [`MAX_HITS_PER_SERVICE`].
///
/// A show the server reports with no episode paints no band in the Podcasts
/// tree, so Find in Library could never land on it; such a show is left out
/// here for the same reason. `cached_libraries` are merged after the server's
/// own: an episode both lists hold lands once, under the key its identity
/// gives it.
#[must_use]
pub(in crate::app) fn map_audiobookshelf_search_hits(
    library_id: &str,
    results: &AudiobookshelfSearchResults,
    cached_libraries: &[CachedPodcastLibrary],
) -> Vec<GlobalSearchHit> {
    let cached = cached_libraries
        .iter()
        .find(|library| library.library_id == library_id);
    let show_titles = episode_show_titles(results, cached);
    let mut hits = Vec::new();
    for book in &results.books {
        if hits.len() >= MAX_HITS_PER_SERVICE {
            break;
        }
        hits.push(GlobalSearchHit {
            key: format!("abs:book:{library_id}:{}", book.library_item_id),
            title: book.title.clone(),
            subtitle: context_label("Book", &[book.author_display.as_deref()]),
            target: FindInLibraryRequest::AudiobookshelfBook {
                library_id: Some(library_id.to_owned()),
                library_item_id: book.library_item_id.clone(),
            },
            menu_item: None,
        });
    }
    for show in &results.podcasts {
        if hits.len() >= MAX_HITS_PER_SERVICE {
            break;
        }
        if show.has_no_episodes() {
            continue;
        }
        hits.push(GlobalSearchHit {
            key: format!("abs:show:{library_id}:{}", show.library_item_id),
            title: show.title.clone(),
            subtitle: context_label("Podcast", &[show.author.as_deref()]),
            target: FindInLibraryRequest::AudiobookshelfPodcast {
                library_id: Some(library_id.to_owned()),
                library_item_id: show.library_item_id.clone(),
                episode_id: None,
            },
            // A podcast show paints an expandable row and no row menu of its
            // own, so its hit names no menu item either.
            menu_item: None,
        });
    }
    let mut seen = HashSet::new();
    for episode in results.episodes.iter().chain(cached_episodes(cached)) {
        if hits.len() >= MAX_HITS_PER_SERVICE {
            break;
        }
        let hit = episode_hit(library_id, &show_titles, episode);
        if seen.insert(hit.key.clone()) {
            hits.push(hit);
        }
    }
    hits
}

/// The show titles a library's episodes read, by show id: the server's own
/// podcast list, then the catalog's shows over it.
///
/// An episode names its show by id alone, so its subtitle needs the title from
/// somewhere: the answer's own podcast list covers a show the query matched, and
/// the catalog covers one it did not — an episode whose title matched while its
/// show's did not still paints `Episode · <Show>` (PR 1165 review).
fn episode_show_titles<'a>(
    results: &'a AudiobookshelfSearchResults,
    cached: Option<&'a CachedPodcastLibrary>,
) -> HashMap<&'a str, &'a str> {
    let mut titles: HashMap<&str, &str> = results
        .podcasts
        .iter()
        .map(|show| (show.library_item_id.as_str(), show.title.as_str()))
        .collect();
    if let Some(cached) = cached {
        titles.extend(
            cached
                .shows
                .iter()
                .map(|(id, title)| (id.as_str(), title.as_str())),
        );
    }
    titles
}

/// One library's cached episodes, newest first: the publish instant descending
/// with an undated episode last, then the episode id as the tie-break.
///
/// The cache the episodes come from is a `HashMap`, so its iteration order is
/// any order at all; the sort is what makes two searches over the same cache
/// paint the same rows (PR 1165 review).
fn cached_episodes(cached: Option<&CachedPodcastLibrary>) -> Vec<&AudiobookshelfDownloadedEpisode> {
    let Some(cached) = cached else {
        return Vec::new();
    };
    let mut episodes: Vec<&AudiobookshelfDownloadedEpisode> = cached.episodes.iter().collect();
    episodes.sort_by(|a, b| {
        b.published_at
            .cmp(&a.published_at)
            .then_with(|| a.episode_id.cmp(&b.episode_id))
    });
    episodes
}

fn episode_hit(
    library_id: &str,
    show_titles: &HashMap<&str, &str>,
    episode: &AudiobookshelfDownloadedEpisode,
) -> GlobalSearchHit {
    let show_title = show_titles.get(episode.library_item_id.as_str()).copied();
    GlobalSearchHit {
        key: format!(
            "abs:ep:{library_id}:{}:{}",
            episode.library_item_id, episode.episode_id
        ),
        title: episode.title.clone(),
        subtitle: context_label("Episode", &[show_title]),
        target: FindInLibraryRequest::AudiobookshelfPodcast {
            library_id: Some(library_id.to_owned()),
            library_item_id: episode.library_item_id.clone(),
            episode_id: Some(episode.episode_id.clone()),
        },
        // An episode's menu resolves the show and episode ids its `target`
        // already carries.
        menu_item: None,
    }
}

/// One Music folder a Subsonic Global Search asks: the folder, the shape its
/// `search2` answer is read in, and the tag-voted artist names the folder's own
/// albums carry.
///
/// A vote belongs to the folder that listed the album it voted on, so a folder
/// carries only its own: the artists another folder listed belong to albums this
/// folder cannot navigate to, so handing them to every folder would answer rows
/// that folder's Find in Library cannot land.
pub(in crate::app) struct SubsonicSearchFolder {
    pub(in crate::app) id: String,
    pub(in crate::app) album_only: bool,
    pub(in crate::app) cached_artists: Vec<String>,
}

/// Every listed folder's `search2` answer merged into one capped hit list
/// (design D3). Every folder is asked, and the merged list keeps the row order
/// artist, then album, then track, with each kind holding a share of the cap
/// across the folders (see `merge_subsonic_folders`). A folder that fails is
/// logged and skipped while another one still answers, so one broken folder
/// never empties the whole Service's answer; an unreachable server or a
/// rejected credential ends the walk at once, so the remaining folders never
/// stack one bound each behind it.
///
/// # Errors
///
/// Every listed folder failed. The first failure's message is the answer.
pub(in crate::app) fn search_subsonic_folders<F>(
    query: &str,
    folders: &[SubsonicSearchFolder],
    mut fetch: F,
) -> Result<Vec<GlobalSearchHit>, String>
where
    F: FnMut(&str) -> Result<SearchResult2, SubsonicError>,
{
    walk_service_sources(
        folders,
        |folder| {
            let result = fetch(&folder.id)?;
            Ok(subsonic_kind_groups(
                &folder.id,
                folder.album_only,
                query,
                &folder.cached_artists,
                &result,
            ))
        },
        merge_subsonic_folders,
        |error| {
            matches!(
                error,
                SubsonicError::Unreachable | SubsonicError::CredentialRejected
            )
        },
        |folder, error| {
            tracing::warn!(
                name: "search.subsonic.folder_failed",
                target: "search",
                folder_id = %folder.id,
                error = %error,
                "Subsonic Global Search folder failed"
            );
        },
    )
}

/// Every listed library's search answer merged into one capped hit list, with
/// the same partial-failure rule the Subsonic folders follow (design D3): one
/// failing library is logged and skipped, while an unavailable Service or a
/// rejected credential ends the walk at once.
///
/// Every library is asked, and the cap is shared round-robin over them, so a
/// Books library with a full cap of hits no longer hides the Podcasts library's
/// podcasts and episodes (PR 1165 review). One library can still take the whole
/// cap when it alone answers, which is why each library's own answer is read up
/// to the cap.
///
/// # Errors
///
/// Every listed library failed. The first failure's message is the answer.
pub(in crate::app) fn search_audiobookshelf_libraries<F>(
    libraries: &[(String, String)],
    cached_libraries: &[CachedPodcastLibrary],
    mut fetch: F,
) -> Result<Vec<GlobalSearchHit>, String>
where
    F: FnMut(&str) -> Result<AudiobookshelfSearchResults, AudiobookshelfError>,
{
    walk_service_sources(
        libraries,
        |(library_id, _)| {
            let results = fetch(library_id)?;
            Ok(map_audiobookshelf_search_hits(
                library_id,
                &results,
                cached_libraries,
            ))
        },
        round_robin,
        |error: &AudiobookshelfError| {
            matches!(
                error.class,
                AudiobookshelfFailureClass::Unavailable
                    | AudiobookshelfFailureClass::AuthenticationRejected
            )
        },
        |(library_id, media_type), error| {
            tracing::warn!(
                name: "search.audiobookshelf.library_failed",
                target: "search",
                library_id = %library_id,
                media_type = %media_type,
                error = %error,
                "Audiobookshelf Global Search library failed"
            );
        },
    )
}

/// The walk every Service's Global Search answer takes over its own sources
/// (design D3): ask every source, and hand the answers that came back to
/// `merge`, which orders them into the Service's one list. A source that fails
/// is logged and skipped while another one still answers, so one broken source
/// never empties the whole Service's answer; a failure `is_fatal` calls fatal
/// ends the walk at once, so the remaining sources never stack one bound each
/// behind it.
///
/// A full cap never ends the walk: a first source whose hits fill it must not
/// hide the hits of the sources behind it, so `merge` shares the cap over every
/// source that answered and `finish` holds the merged list to it (PR 1165
/// review).
///
/// `answer` is one source's request and the mapping of its reply; `merge` turns
/// the sources' answers into the Service's rows; `log_failure` names that
/// source the way the Service's own log line does.
///
/// # Errors
///
/// Every source failed. The first failure's message is the answer.
fn walk_service_sources<S, E, T>(
    sources: &[S],
    mut answer: impl FnMut(&S) -> Result<T, E>,
    merge: impl FnOnce(Vec<T>) -> Vec<GlobalSearchHit>,
    is_fatal: impl Fn(&E) -> bool,
    mut log_failure: impl FnMut(&S, &E),
) -> Result<Vec<GlobalSearchHit>, String>
where
    E: ToString,
{
    let mut answers = Vec::new();
    let mut failure = None;
    let mut answered = 0_usize;
    for source in sources {
        match answer(source) {
            Ok(mapped) => {
                answered += 1;
                answers.push(mapped);
            }
            Err(error) => {
                log_failure(source, &error);
                failure.get_or_insert_with(|| error.to_string());
                if is_fatal(&error) {
                    break;
                }
            }
        }
    }
    finish(merge(answers), answered, failure)
}

/// One row from each source in turn, so every source that answered holds a
/// place in the Service's answer and a source with fewer rows hands the places
/// it cannot fill to the sources that still have rows.
fn round_robin(per_source: Vec<Vec<GlobalSearchHit>>) -> Vec<GlobalSearchHit> {
    let mut queues: Vec<std::vec::IntoIter<GlobalSearchHit>> =
        per_source.into_iter().map(Vec::into_iter).collect();
    let mut merged = Vec::new();
    loop {
        let mut took = false;
        for queue in &mut queues {
            if let Some(hit) = queue.next() {
                merged.push(hit);
                took = true;
            }
        }
        if !took {
            return merged;
        }
    }
}

/// Every folder's row groups merged into the Service's one list (design D3):
/// the artists, then the albums, then the tracks, each kind taking one folder's
/// row after another's so a folder that answers early never hides a folder
/// behind it.
///
/// Each kind keeps its own share of the cap, so a query that matches more
/// cached artists than the cap still answers the folders' albums and tracks
/// (see `quota_by_kind`).
fn merge_subsonic_folders(per_folder: Vec<[Vec<GlobalSearchHit>; 3]>) -> Vec<GlobalSearchHit> {
    let mut per_kind: [Vec<Vec<GlobalSearchHit>>; 3] = std::array::from_fn(|_| Vec::new());
    for groups in per_folder {
        for (kind, rows) in per_kind.iter_mut().zip(groups) {
            kind.push(rows);
        }
    }
    let [artists, albums, tracks] = per_kind;
    quota_by_kind([
        round_robin(artists),
        round_robin(albums),
        round_robin(tracks),
    ])
}

/// The walk's answer: the hits one or more sources gave, or the first failure
/// when none answered. Each `merge` already kept its rows unique, so this is
/// where the Service's cap applies, once, over the merged list.
fn finish(
    mut hits: Vec<GlobalSearchHit>,
    answered: usize,
    failure: Option<String>,
) -> Result<Vec<GlobalSearchHit>, String> {
    if answered == 0
        && let Some(error) = failure
    {
        return Err(error);
    }
    hits.truncate(MAX_HITS_PER_SERVICE);
    Ok(hits)
}

/// The rows three hit kinds keep inside one Service's cap, in the display order
/// the kinds arrive in: artist, then album, then track.
///
/// Each kind is deduplicated first, so a repeated row never spends a place, and
/// then holds an equal share of [`MAX_HITS_PER_SERVICE`]. Every place a kind
/// leaves empty goes to the kinds that still have rows, so a query matching
/// more cached artists than the cap still answers the folders' albums and
/// tracks instead of spending the whole dropdown on artists -- and a kind with
/// few rows hands its share back to the kinds that have more (PR 1165 review).
fn quota_by_kind(kinds: [Vec<GlobalSearchHit>; 3]) -> Vec<GlobalSearchHit> {
    let kinds = kinds.map(dedupe);
    let share = MAX_HITS_PER_SERVICE / kinds.len();
    let mut taken = kinds.each_ref().map(|hits| hits.len().min(share));
    let mut leftover = MAX_HITS_PER_SERVICE - taken.iter().sum::<usize>();
    for (hits, taken) in kinds.iter().zip(taken.iter_mut()) {
        let give = (hits.len() - *taken).min(leftover);
        *taken += give;
        leftover -= give;
    }
    kinds
        .into_iter()
        .zip(taken)
        .flat_map(|(hits, taken)| hits.into_iter().take(taken))
        .collect()
}

/// `hits` with each row key kept once, so a row an answer repeated never takes
/// a share of the cap. A key names the row's own identity -- the Service, the
/// folder that answered it, and the item inside that one -- so two folders
/// matching the same title keep both rows, and only a row one folder's answer
/// listed twice collapses.
fn dedupe(hits: Vec<GlobalSearchHit>) -> Vec<GlobalSearchHit> {
    let mut seen = HashSet::new();
    hits.into_iter()
        .filter(|hit| seen.insert(hit.key.clone()))
        .collect()
}

/// The one separator between a hit's media kind and its context parts, and
/// between two context parts.
const CONTEXT_SEPARATOR: &str = " · ";

/// The second display line of one hit: the media kind, then each context part
/// that names something (`"Album · Artist"`, `"Track · Album · Artist"`). A part
/// that names nothing is dropped, so the line never holds an empty separator.
pub(in crate::app) fn context_label(kind: &str, context: &[Option<&str>]) -> String {
    let mut label = kind.to_owned();
    for part in context.iter().flatten() {
        let Some(part) = non_blank(part) else {
            continue;
        };
        label.push_str(CONTEXT_SEPARATOR);
        label.push_str(part);
    }
    label
}

/// `value`, trimmed, when it names anything at all.
pub(in crate::app) fn non_blank(value: &str) -> Option<&str> {
    let value = value.trim();
    (!value.is_empty()).then_some(value)
}
