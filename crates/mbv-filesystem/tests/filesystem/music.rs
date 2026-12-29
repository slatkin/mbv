//! The folder view's mapping: the group rows, the album rows, and the track
//! rows with their disc folders and their order.

use std::fs;
use std::path::{Path, PathBuf};

use lofty::tag::Accessor;
use mbv_filesystem::{album_tracks, music_albums, music_groups};
use mbv_music_model::{MusicGroup, MusicTrack};

use crate::filesystem::{fixtures, scratch};

/// The default shape, `["group", "album"]`.
fn grouped_levels() -> Vec<String> {
    vec!["group".to_string(), "album".to_string()]
}

/// The album-only shape, `["album"]`.
fn album_only_levels() -> Vec<String> {
    vec!["album".to_string()]
}

/// Write one tagged audio file into `dir`, with a title and a track number.
fn numbered(dir: &Path, file_name: &str, title: &str, number: u32) {
    fixtures::tagged_wav(&track_path(dir, file_name), |tag| {
        tag.set_title(title.to_string());
        tag.set_track(number);
    });
}

/// Write one audio file into `dir` whose tags name no track number.
fn unnumbered(dir: &Path, file_name: &str) {
    fixtures::tagged_wav(&track_path(dir, file_name), |_tag| {});
}

/// The path of `file_name` inside `dir`, creating `dir`.
fn track_path(dir: &Path, file_name: &str) -> PathBuf {
    fs::create_dir_all(dir).expect("create the track's folder");
    dir.join(file_name)
}

/// The ids of the rows, in the order the read answers them.
fn ids(tracks: &[MusicTrack]) -> Vec<&str> {
    tracks.iter().map(|track| track.id.as_str()).collect()
}

/// The titles of the rows, in the order the read answers them.
fn titles(tracks: &[MusicTrack]) -> Vec<&str> {
    tracks.iter().map(|track| track.title.as_str()).collect()
}

/// In the album-only shape the library folder's own sub-folders are the albums,
/// and the group level answers no row: its one group is the library itself.
#[test]
fn the_album_only_shape_lists_the_librarys_folders_as_the_albums() {
    let root = scratch::dir("the_album_only_shape_lists_the_librarys_folders_as_the_albums");
    numbered(&root.join("Arrival"), "01 Arrival.wav", "Arrival", 1);
    numbered(
        &root.join("Super Trouper"),
        "01 Super Trouper.wav",
        "Super Trouper",
        1,
    );

    assert_eq!(music_groups(&root, &album_only_levels()), Ok(Vec::new()));
    let albums = music_albums(&root, &root).expect("list the albums");
    assert_eq!(
        albums
            .iter()
            .map(|album| album.id.as_str())
            .collect::<Vec<_>>(),
        ["Arrival", "Super Trouper"]
    );
}

/// At the group level a folder that holds a sub-folder is one group, and a
/// folder that holds none is not a group even when it holds audio files.
#[test]
fn the_group_shape_names_a_folder_with_a_sub_folder_as_a_group() {
    let root = scratch::dir("the_group_shape_names_a_folder_with_a_sub_folder_as_a_group");
    numbered(&root.join("ABBA").join("Arrival"), "01.wav", "Arrival", 1);
    numbered(
        &root.join("ABBA").join("Super Trouper"),
        "01.wav",
        "Super Trouper",
        1,
    );
    numbered(&root.join("Loose"), "01.wav", "Loose", 1);

    assert_eq!(
        music_groups(&root, &grouped_levels()),
        Ok(vec![MusicGroup {
            id: String::from("ABBA"),
            name: String::from("ABBA"),
            child_count: Some(2),
        }])
    );
}

/// A group's sub-folders are its albums, whose ids are their paths relative to
/// the library root and whose rows carry no artist, no year, and no cover id.
#[test]
fn a_groups_sub_folders_are_its_albums_under_their_relative_path() {
    let root = scratch::dir("a_groups_sub_folders_are_its_albums_under_their_relative_path");
    let group = root.join("ABBA");
    numbered(&group.join("Arrival"), "01.wav", "Arrival", 1);
    numbered(&group.join("Super Trouper"), "01.wav", "Super Trouper", 1);

    let albums = music_albums(&root, &group).expect("list the group's albums");
    assert_eq!(
        albums
            .iter()
            .map(|album| album.id.as_str())
            .collect::<Vec<_>>(),
        ["ABBA/Arrival", "ABBA/Super Trouper"]
    );
    let first = albums.first().expect("the group lists two albums");
    assert_eq!(first.name, "Arrival");
    assert_eq!(first.artist, "");
    assert_eq!(first.year, 0);
    assert_eq!(first.cover_id, None);
}

/// An album folder's immediate sub-folders are its discs: the album lists the
/// tracks of every disc folder, each disc taking the position of its folder
/// because the stored files carry no disc tag.
#[test]
fn a_multi_disc_album_lists_every_disc_folder_in_order() {
    let root = scratch::dir("a_multi_disc_album_lists_every_disc_folder_in_order");
    let album = root.join("Arrival");
    numbered(&album.join("CD1"), "02 Waterloo.wav", "Waterloo", 2);
    numbered(&album.join("CD1"), "01 Arrival.wav", "Arrival", 1);
    numbered(&album.join("CD2"), "01 Fernando.wav", "Fernando", 1);
    numbered(
        &album.join("CD2"),
        "02 Dancing Queen.wav",
        "Dancing Queen",
        2,
    );

    let tracks = album_tracks(&root, &album).expect("list the album's tracks");
    assert_eq!(
        ids(&tracks),
        [
            "Arrival/CD1/01 Arrival.wav",
            "Arrival/CD1/02 Waterloo.wav",
            "Arrival/CD2/01 Fernando.wav",
            "Arrival/CD2/02 Dancing Queen.wav",
        ]
    );
    assert_eq!(
        tracks.iter().map(|track| track.disc).collect::<Vec<_>>(),
        [1, 1, 2, 2]
    );
    assert_eq!(
        titles(&tracks),
        ["Arrival", "Waterloo", "Fernando", "Dancing Queen"]
    );
}

/// A track's tag number decides the order of its disc, and a track with no
/// number follows the numbered tracks in file name order.
#[test]
fn unnumbered_tracks_follow_the_numbered_tracks_in_file_name_order() {
    let root = scratch::dir("unnumbered_tracks_follow_the_numbered_tracks_in_file_name_order");
    let album = root.join("Arrival");
    numbered(&album, "aa Second.wav", "Second", 2);
    numbered(&album, "zz First.wav", "First", 1);
    unnumbered(&album, "A Untagged.wav");
    unnumbered(&album, "B Untagged.wav");

    let tracks = album_tracks(&root, &album).expect("list the album's tracks");
    assert_eq!(
        titles(&tracks),
        ["First", "Second", "A Untagged", "B Untagged"]
    );
    assert_eq!(
        tracks.iter().map(|track| track.number).collect::<Vec<_>>(),
        [1, 2, 0, 0]
    );
}
