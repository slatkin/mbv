use super::*;
use mbv_music_model::MusicLibraryRef;
use mbv_queue::ServiceKind;
use rstest::rstest;

/// One folder child of a listing, with the cover the server names on the folder
/// itself and no child count, as folder view reports an album folder.
fn folder(id: &str, title: &str) -> DirectoryChild {
    DirectoryChild {
        id: id.to_owned(),
        parent: None,
        is_dir: true,
        title: Some(title.to_owned()),
        artist: None,
        album: None,
        album_id: None,
        track: None,
        disc_number: None,
        duration: None,
        cover_art: Some(id.to_owned()),
        suffix: None,
        year: None,
    }
}

/// One audio child, tagged with the artist, disc, position, and extension a
/// stored file carries.
fn song(id: &str, artist: &str, disc: Option<u32>, number: Option<u32>) -> DirectoryChild {
    DirectoryChild {
        is_dir: false,
        artist: Some(artist.to_owned()),
        disc_number: disc,
        track: number,
        duration: Some(200),
        suffix: Some("flac".to_owned()),
        ..folder(id, id)
    }
}

/// One entry of the library's index list.
fn index_entry(id: &str, name: &str, album_count: Option<u32>) -> IndexChild {
    IndexChild {
        id: id.to_owned(),
        name: Some(name.to_owned()),
        cover_art: Some(id.to_owned()),
        album_count,
    }
}

/// The ids of the assembled tracks, in the order the album lists them.
fn track_ids(tracks: &[SubsonicTrack]) -> Vec<&str> {
    tracks.iter().map(|track| track.track.id.as_str()).collect()
}

/// A folder at the group level is a group only when it reports an album folder
/// under it, and it carries that count: `albumCount` 0 has no child folder, and
/// an entry that reports no count is kept.
#[rstest]
#[case::no_album_folder(Some(0), None)]
#[case::two_album_folders(Some(2), Some(2))]
#[case::no_count_reported(None, None)]
fn a_group_level_entry_is_a_group_only_when_it_holds_a_folder(
    #[case] album_count: Option<u32>,
    #[case] expected_child_count: Option<u32>,
) {
    let entry = index_entry("ar-1", "ABBA", album_count);
    assert_eq!(
        music_group(&entry).and_then(|group| group.child_count),
        expected_child_count
    );
}

/// An album-level folder is always listed, with its cover and no child count,
/// because folder view reports no count for a folder of tracks.
#[test]
fn an_album_folder_is_listed_with_its_cover_and_no_child_count() {
    let album = music_album_from_folder(&folder("al-1", "Arrival"));
    assert_eq!(album.id, "al-1");
    assert_eq!(album.name, "Arrival");
    assert_eq!(album.child_count, None);
    assert_eq!(album.cover_id.as_deref(), Some("al-1"));
}

/// In the album-only shape the library's index list is the album list, so an
/// index entry becomes an album row with the folder's cover.
#[test]
fn an_index_entry_in_the_album_only_shape_is_an_album() {
    let album = music_album_from_entry(&index_entry("al-1", "Arrival", Some(4)));
    assert_eq!(album.id, "al-1");
    assert_eq!(album.name, "Arrival");
    assert_eq!(album.child_count, None);
    assert_eq!(album.cover_id.as_deref(), Some("al-1"));
}

/// A flat album lists the audio children of its own folder in track order.
#[test]
fn a_flat_album_lists_its_tracks_in_track_order() {
    let folder = [
        song("tr-2", "ABBA", None, Some(2)),
        song("tr-1", "ABBA", None, Some(1)),
    ];
    let tracks = album_tracks("al-1", &folder, &[]);
    assert_eq!(track_ids(&tracks), ["tr-1", "tr-2"]);
}

/// A two-disc album lists its disc folders in the album folder's order, then
/// each folder's tracks in track order, because the stored files carry no disc
/// tag.
#[test]
fn a_two_disc_album_lists_the_disc_folders_in_order() {
    let folder = [folder("disc-1", "Disc 1"), folder("disc-2", "Disc 2")];
    let discs = [
        vec![
            song("d1-t2", "ABBA", None, Some(2)),
            song("d1-t1", "ABBA", None, Some(1)),
        ],
        vec![
            song("d2-t1", "ABBA", None, Some(1)),
            song("d2-t2", "ABBA", None, Some(2)),
        ],
    ];
    let tracks = album_tracks("al-1", &folder, &discs);
    assert_eq!(track_ids(&tracks), ["d1-t1", "d1-t2", "d2-t1", "d2-t2"]);
}

/// One mistagged track does not move the album: four of the first five tracks
/// name ABBA, so the album belongs to ABBA.
#[test]
fn a_vote_with_one_mistagged_track_goes_to_the_majority() {
    let artists = ["ABBA", "ABBA", "Benny", "ABBA", "ABBA"];
    let tracks: Vec<SubsonicTrack> = artists
        .into_iter()
        .map(|artist| music_track(&song("tr-1", artist, None, None), "al-1"))
        .collect();
    assert_eq!(vote_artist(&tracks).as_deref(), Some("ABBA"));
}

/// An album whose tracks name no artist votes for nobody, so the caller falls
/// back to the folder-name parse.
#[test]
fn an_album_with_no_tagged_artist_votes_for_nobody() {
    let tracks = [music_track(&song("tr-1", "", None, None), "al-1")];
    assert_eq!(vote_artist(&tracks), None);
}

/// The built queue fields hold the track's identity, its album, its cover, and
/// the child entry's suffix, so the Cast resolve can map the file's type.
#[test]
fn a_built_queue_item_carries_its_tracks_suffix() {
    let library = MusicLibraryRef {
        service: ServiceKind::Subsonic,
        library_id: "1".to_owned(),
    };
    let album = music_album_from_folder(&folder("al-1", "Arrival"));
    let track = music_track(&song("tr-1", "ABBA", Some(1), Some(2)), "al-1");
    let item = queue_item(&library, "", &album, &track);
    assert_eq!(item.library_id, "1");
    assert_eq!(item.group_id, "");
    assert_eq!(item.track_id, "tr-1");
    assert_eq!(item.album_id, "al-1");
    assert_eq!(item.album, "Arrival");
    assert_eq!(item.cover_id.as_deref(), Some("al-1"));
    assert_eq!(item.suffix.as_deref(), Some("flac"));
}
