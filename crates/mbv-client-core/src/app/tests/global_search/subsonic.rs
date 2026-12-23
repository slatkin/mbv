//! The Subsonic arm of Global Search's answers
//! (`expand-global-search-services` task 3.3, design D3): how one folder's
//! `search2` answer reads in the album-only shape against the `["group",
//! "album"]` one, which artist rows the tag votes address, and how the folders'
//! answers merge into one capped list.
//!
//! The mappers are pure, so these tests drive them with the answers a server
//! would send and assert the rows a user would see. The multi-folder walk takes
//! the request itself as a closure, so a failing folder is one the test decides
//! to fail.

use crate::app::dispatch::library::search::global::{
    MAX_HITS_PER_SERVICE, SubsonicSearchFolder, search_subsonic_folders,
};
use crate::app::music::music_key;
use crate::app::tests::make_app_stub;
use mbv_music_model::MusicAlbum;
use mbv_queue::ServiceKind;
use mbv_subsonic::{
    IndexChild, MusicFolder, Search2Album, Search2Artist, Search2Song, SearchResult2, SubsonicError,
};
use mbv_ui_model::context_menu::FindInLibraryRequest;
use mbv_ui_model::search_sidebar::GlobalSearchHit;

fn search2_artist(id: &str, name: &str) -> Search2Artist {
    Search2Artist {
        id: id.into(),
        name: Some(name.into()),
    }
}

fn search2_album(
    id: &str,
    parent: Option<&str>,
    title: &str,
    artist: Option<&str>,
) -> Search2Album {
    Search2Album {
        id: id.into(),
        parent: parent.map(str::to_owned),
        title: Some(title.into()),
        album: None,
        artist: artist.map(str::to_owned),
    }
}

fn search2_song(id: &str, parent: Option<&str>, title: &str, artist: Option<&str>) -> Search2Song {
    Search2Song {
        id: id.into(),
        parent: parent.map(str::to_owned),
        title: Some(title.into()),
        album: None,
        artist: artist.map(str::to_owned),
    }
}

/// One Music folder row the walk asks, holding no artist vote of its own.
fn search_folder(id: &str, album_only: bool) -> SubsonicSearchFolder {
    SubsonicSearchFolder {
        id: id.into(),
        album_only,
        cached_artists: Vec::new(),
    }
}

/// One folder's `search2` answer as Global Search paints it: the walk over that
/// one folder, so a folder's layout rule is read through the same kind shares
/// and cap the Service's answer takes.
fn one_folder_hits(
    folder_id: &str,
    album_only: bool,
    query: &str,
    cached_artists: &[String],
    result: &SearchResult2,
) -> Vec<GlobalSearchHit> {
    let folders = vec![SubsonicSearchFolder {
        id: folder_id.to_owned(),
        album_only,
        cached_artists: cached_artists.to_vec(),
    }];
    search_subsonic_folders(query, &folders, |_folder_id| Ok(result.clone()))
        .expect("the one folder answered")
}

/// Contract (design D3): a root folder a `search2` matched is an album in the
/// album-only shape and never an artist, because the artist rows Find in
/// Library addresses are tag-voted display names.
#[test]
fn subsonic_root_folders_read_as_artists_only_where_the_shape_says_so() {
    let result = SearchResult2 {
        artist: vec![search2_artist("root-1", "Blue Train")],
        album: Vec::new(),
        song: Vec::new(),
    };

    let group_hits = one_folder_hits("folder-a", false, "blue", &[], &result);
    assert!(
        group_hits.is_empty(),
        "a root folder is not an artist row: {group_hits:?}"
    );

    let album_only_hits = one_folder_hits("folder-a", true, "blue", &[], &result);
    assert_eq!(album_only_hits.len(), 1);
    assert_eq!(album_only_hits[0].key, "sub:album:folder-a:root-1");
    assert_eq!(album_only_hits[0].title, "Blue Train");
    assert_eq!(album_only_hits[0].subtitle.as_deref(), Some("Album"));
    assert_eq!(
        album_only_hits[0].target,
        FindInLibraryRequest::Subsonic {
            library_id: "folder-a".into(),
            group_id: None,
            artist_name: None,
            album_id: Some("root-1".into()),
            track_id: None,
        }
    );
}

/// Contract (design D3): in the `["group", "album"]` shape an album is a folder
/// inside the group folder its `parent` names, and the album-only shape's disc
/// folders are never rows of their own.
#[test]
fn subsonic_album_rows_follow_the_folder_shape() {
    let result = SearchResult2 {
        artist: Vec::new(),
        album: vec![search2_album(
            "album-1",
            Some("group-1"),
            "Kind of Blue",
            Some("Miles Davis"),
        )],
        song: Vec::new(),
    };

    let group_hits = one_folder_hits("folder-a", false, "kind", &[], &result);
    assert_eq!(group_hits.len(), 1);
    assert_eq!(group_hits[0].key, "sub:album:folder-a:album-1");
    assert_eq!(group_hits[0].title, "Kind of Blue");
    assert_eq!(
        group_hits[0].subtitle.as_deref(),
        Some("Album · Miles Davis")
    );
    assert_eq!(
        group_hits[0].target,
        FindInLibraryRequest::Subsonic {
            library_id: "folder-a".into(),
            group_id: Some("group-1".into()),
            artist_name: None,
            album_id: Some("album-1".into()),
            track_id: None,
        }
    );

    // The same answer is a disc folder in the album-only shape: no row.
    let album_only_hits = one_folder_hits("folder-a", true, "kind", &[], &result);
    assert!(album_only_hits.is_empty(), "a disc folder is not an album");
}

/// Contract (design D3): artist rows are the tag-voted names the cache holds and
/// the `artist` tags the answer carries, once each case-insensitively.
#[test]
fn subsonic_artist_rows_come_from_tag_votes_and_tags() {
    let result = SearchResult2 {
        artist: Vec::new(),
        album: vec![search2_album(
            "album-1",
            Some("group-1"),
            "Kind of Blue",
            Some("Miles Davis"),
        )],
        song: vec![search2_song(
            "song-1",
            Some("album-1"),
            "So What",
            Some("Miles Davis Quintet"),
        )],
    };
    let cached = ["Miles Davis".to_owned(), "miles davis".to_owned()];

    let hits = one_folder_hits("folder-a", false, "miles", &cached, &result);

    let artists: Vec<&mbv_ui_model::search_sidebar::GlobalSearchHit> = hits
        .iter()
        .filter(|hit| hit.subtitle.as_deref() == Some("Artist"))
        .collect();
    assert_eq!(artists.len(), 2, "artists: {artists:?}");
    assert_eq!(artists[0].title, "Miles Davis");
    assert_eq!(artists[0].key, "sub:artist:folder-a:miles davis");
    assert_eq!(
        artists[0].target,
        FindInLibraryRequest::Subsonic {
            library_id: "folder-a".into(),
            group_id: None,
            artist_name: Some("Miles Davis".into()),
            album_id: None,
            track_id: None,
        }
    );
    assert_eq!(artists[1].title, "Miles Davis Quintet");
}

/// Contract (design D3): a track's album is the folder it sits in, never the ID3
/// album id the folder view does not list.
#[test]
fn subsonic_track_rows_carry_the_folder_parent() {
    let result = SearchResult2 {
        artist: Vec::new(),
        album: Vec::new(),
        song: vec![search2_song(
            "song-1",
            Some("disc-2"),
            "So What",
            Some("Miles Davis"),
        )],
    };

    let hits = one_folder_hits("folder-a", false, "so what", &[], &result);

    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].key, "sub:track:folder-a:song-1");
    assert_eq!(hits[0].subtitle.as_deref(), Some("Track · Miles Davis"));
    assert_eq!(
        hits[0].target,
        FindInLibraryRequest::Subsonic {
            library_id: "folder-a".into(),
            group_id: None,
            artist_name: None,
            album_id: Some("disc-2".into()),
            track_id: Some("song-1".into()),
        }
    );
}

/// Contract (PR 1165 review): a track row names the album the answer tags it
/// with, so one track title by one artist on two albums is two rows a reader can
/// tell apart, and neither row's identity merges into the other's.
#[test]
fn subsonic_track_rows_name_the_album_so_same_titled_tracks_differ() {
    let mut kind_of_blue = search2_song("song-1", Some("album-1"), "So What", Some("Miles Davis"));
    kind_of_blue.album = Some("Kind of Blue".into());
    let mut bitches_brew = search2_song("song-2", Some("album-2"), "So What", Some("Miles Davis"));
    bitches_brew.album = Some("Bitches Brew".into());
    let result = SearchResult2 {
        artist: Vec::new(),
        album: Vec::new(),
        song: vec![kind_of_blue, bitches_brew],
    };

    let hits = one_folder_hits("folder-a", false, "so what", &[], &result);

    let subtitles: Vec<&str> = hits
        .iter()
        .filter_map(|hit| hit.subtitle.as_deref())
        .collect();
    assert_eq!(
        subtitles,
        [
            "Track · Kind of Blue · Miles Davis",
            "Track · Bitches Brew · Miles Davis"
        ]
    );
}

/// Contract (design D3): one folder's answer is capped at a Service's limit and
/// holds each row key once.
#[test]
fn subsonic_hits_are_capped_and_deduplicated() {
    let mut songs: Vec<Search2Song> = (0..MAX_HITS_PER_SERVICE + 5)
        .map(|index| search2_song(&format!("song-{index}"), None, "Track", None))
        .collect();
    songs.push(search2_song("song-0", None, "Track", None));
    let result = SearchResult2 {
        artist: Vec::new(),
        album: Vec::new(),
        song: songs,
    };

    let hits = one_folder_hits("folder-a", false, "track", &[], &result);

    assert_eq!(hits.len(), MAX_HITS_PER_SERVICE);
    let keys: std::collections::HashSet<&str> = hits.iter().map(|hit| hit.key.as_str()).collect();
    assert_eq!(keys.len(), hits.len(), "every row key is unique");
}

/// Contract (design D3, PR 1165 review): one kind never spends the whole
/// Service cap. A query matching more cached artists than the cap still answers
/// the folder's albums and tracks, and the artists keep the cap's first places.
#[test]
fn subsonic_artist_flood_leaves_room_for_albums_and_tracks() {
    let cached: Vec<String> = (0..MAX_HITS_PER_SERVICE + 15)
        .map(|index| format!("The Artist {index}"))
        .collect();
    let result = SearchResult2 {
        artist: Vec::new(),
        album: vec![search2_album("album-1", Some("group-1"), "The Album", None)],
        song: vec![search2_song("song-1", Some("album-1"), "The Track", None)],
    };

    let hits = one_folder_hits("folder-a", false, "the", &cached, &result);

    assert_eq!(hits.len(), MAX_HITS_PER_SERVICE);
    assert_eq!(hits[0].subtitle.as_deref(), Some("Artist"));
    assert!(
        hits.iter()
            .any(|hit| hit.subtitle.as_deref() == Some("Album")),
        "the album answers beside the artists: {hits:?}"
    );
    assert!(
        hits.iter()
            .any(|hit| hit.subtitle.as_deref() == Some("Track")),
        "the track answers beside the artists: {hits:?}"
    );
}

/// One Music folder row, as `getMusicFolders` lists it.
fn music_folder(id: &str) -> MusicFolder {
    MusicFolder {
        id: id.into(),
        name: Some(id.into()),
    }
}

/// One album row of an album-level listing, by its folder id and its name.
fn album_row(id: &str, name: &str) -> MusicAlbum {
    MusicAlbum {
        id: id.into(),
        name: name.into(),
        artist: String::new(),
        artist_refs: Vec::new(),
        year: 0,
        child_count: None,
        cover_id: None,
    }
}

/// One group entry of a folder's `getIndexes` listing: a folder the server
/// reports albums for, so the `["group", "album"]` shape lists it as a group.
fn index_group(id: &str) -> IndexChild {
    IndexChild {
        id: id.into(),
        name: Some(id.into()),
        cover_art: None,
        album_count: Some(2),
    }
}

/// Contract (design D3): the artist votes a folder's own albums carry answer
/// under that folder alone. Two folders never share one, so folder B never
/// names an artist only folder A's albums could land on, and a vote no loaded
/// listing places in a folder answers nowhere at all.
#[test]
fn cached_subsonic_artists_stay_in_the_folder_that_listed_them() {
    let mut app = make_app_stub();
    app.subsonic_runtime.folders = vec![music_folder("folder-a"), music_folder("folder-b")];
    // Folder A lists its albums in the album-only shape, whose one implicit
    // group is the folder itself; folder B lists them in the `["group",
    // "album"]` shape, under the group its `getIndexes` listing names.
    app.subsonic_music.store_album_rows(
        "folder-a".into(),
        None,
        vec![album_row("al-a", "First Album")],
    );
    app.subsonic_music
        .store_roots("folder-b".into(), vec![index_group("group-b")]);
    app.subsonic_music.store_album_rows(
        "group-b".into(),
        Some("group-b".into()),
        vec![album_row("al-b", "Second Album")],
    );
    // An album no folder's loaded listing owns votes too, and is left out.
    app.subsonic_music.store_album_rows(
        "unowned-list".into(),
        None,
        vec![album_row("al-orphan", "Orphan Album")],
    );
    for (album_id, artist) in [
        ("al-a", "Folder A Artist"),
        ("al-b", "Folder B Artist"),
        ("al-orphan", "Orphan Artist"),
    ] {
        app.album_artist_cache
            .insert(music_key(ServiceKind::Subsonic, album_id), artist.into());
    }

    let folders = app.subsonic_search_folders();
    assert_eq!(folders[0].id, "folder-a");
    assert_eq!(folders[0].cached_artists, ["Folder A Artist"]);
    assert_eq!(folders[1].id, "folder-b");
    assert_eq!(folders[1].cached_artists, ["Folder B Artist"]);

    let hits = search_subsonic_folders("artist", &folders, |_folder_id| {
        Ok(SearchResult2 {
            artist: Vec::new(),
            album: Vec::new(),
            song: Vec::new(),
        })
    })
    .expect("both folders answered");

    let keys: Vec<&str> = hits.iter().map(|hit| hit.key.as_str()).collect();
    assert_eq!(
        keys,
        [
            "sub:artist:folder-a:folder a artist",
            "sub:artist:folder-b:folder b artist"
        ]
    );
}

/// Contract (design D3): one folder failing leaves the folders that answered in
/// the answer, so a single broken folder never empties the Service.
#[test]
fn subsonic_partial_failure_keeps_the_folders_that_answered() {
    let folders = vec![
        search_folder("broken", false),
        search_folder("working", false),
    ];
    let mut asked = Vec::new();

    let hits = search_subsonic_folders("so what", &folders, |folder_id| {
        asked.push(folder_id.to_owned());
        if folder_id == "working" {
            return Ok(SearchResult2 {
                artist: Vec::new(),
                album: Vec::new(),
                song: vec![search2_song("song-1", Some("album-1"), "So What", None)],
            });
        }
        Err(SubsonicError::Malformed {
            detail: "boom".into(),
        })
    })
    .expect("one folder answered");

    assert_eq!(asked, ["broken", "working"]);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].key, "sub:track:working:song-1");
}

/// Contract (design D3): an unreachable server ends the walk at once, so the
/// remaining folders never stack one request bound each behind it.
#[test]
fn subsonic_unreachable_aborts_the_remaining_folders() {
    let folders = vec![
        search_folder("first", false),
        search_folder("second", false),
    ];
    let mut asked = Vec::new();

    let result = search_subsonic_folders("so what", &folders, |folder_id| {
        asked.push(folder_id.to_owned());
        Err(SubsonicError::Unreachable)
    });

    assert_eq!(
        result,
        Err(SubsonicError::Unreachable.to_string()),
        "the first failure is the answer"
    );
    assert_eq!(asked, ["first"]);
}

/// Contract (design D3): a rejected credential ends the walk at once too.
#[test]
fn subsonic_credential_rejection_aborts_the_remaining_folders() {
    let folders = vec![
        search_folder("first", false),
        search_folder("second", false),
    ];
    let mut asked = 0_usize;

    let result = search_subsonic_folders("so what", &folders, |_folder_id| {
        asked += 1;
        Err(SubsonicError::CredentialRejected)
    });

    assert_eq!(
        result,
        Err(SubsonicError::CredentialRejected.to_string()),
        "a rejected credential is the answer"
    );
    assert_eq!(asked, 1);
}

/// Contract (design D3, PR 1165 review): a full cap in one folder never ends
/// the walk, so the folder behind it still answers. The merged list keeps the
/// kind order, so the later folder's album leads that folder's tracks.
#[test]
fn subsonic_a_full_first_folder_does_not_hide_the_next() {
    let folders = vec![
        search_folder("folder-full", false),
        search_folder("folder-later", false),
    ];
    let mut asked = Vec::new();

    let hits = search_subsonic_folders("the", &folders, |folder_id| {
        asked.push(folder_id.to_owned());
        if folder_id == "folder-later" {
            return Ok(SearchResult2 {
                artist: Vec::new(),
                album: vec![search2_album("album-1", Some("group-1"), "The Album", None)],
                song: Vec::new(),
            });
        }
        Ok(SearchResult2 {
            artist: Vec::new(),
            album: Vec::new(),
            song: (0..MAX_HITS_PER_SERVICE)
                .map(|index| search2_song(&format!("song-{index}"), None, "The Track", None))
                .collect(),
        })
    })
    .expect("both folders answered");

    assert_eq!(asked, ["folder-full", "folder-later"]);
    assert_eq!(hits.len(), MAX_HITS_PER_SERVICE);
    assert_eq!(hits[0].key, "sub:album:folder-later:album-1");
}
