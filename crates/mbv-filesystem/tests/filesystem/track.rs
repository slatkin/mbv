//! `read_track` reads the file's tags, and answers with the path when it cannot.

use std::fs;
use std::time::Duration;

use lofty::tag::Accessor;
use mbv_filesystem::{TrackFacts, read_track};

use crate::filesystem::{fixtures, scratch};

#[test]
fn a_tagged_track_takes_its_facts_from_the_tags() {
    let root = scratch::dir("a_tagged_track_takes_its_facts_from_the_tags");
    let path = root.join("03 - Second Track.wav");
    fixtures::tagged_wav(&path, |tag| {
        tag.set_title(String::from("Second Track"));
        tag.set_artist(String::from("The Artist"));
        tag.set_album(String::from("The Album"));
        tag.set_disk(2);
        tag.set_track(3);
    });

    assert_eq!(
        read_track(&path),
        TrackFacts {
            title: String::from("Second Track"),
            artist: Some(String::from("The Artist")),
            album: Some(String::from("The Album")),
            disc: Some(2),
            track: Some(3),
            duration: Some(Duration::from_secs(1)),
        }
    );
}

#[test]
fn a_file_with_no_readable_tags_takes_its_file_stem_as_title() {
    let root = scratch::dir("a_file_with_no_readable_tags_takes_its_file_stem_as_title");
    let path = root.join("11 Untagged Track.flac");
    fs::write(&path, b"").expect("write the file with no tags");

    assert_eq!(
        read_track(&path),
        TrackFacts {
            title: String::from("11 Untagged Track"),
            artist: None,
            album: None,
            disc: None,
            track: None,
            duration: None,
        }
    );
}
