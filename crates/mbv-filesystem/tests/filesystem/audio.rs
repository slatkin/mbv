//! `is_audio` judges the extension alone, with no file content read.

use std::path::Path;

use mbv_filesystem::is_audio;

#[test]
fn a_flac_file_is_audio() {
    assert!(is_audio(Path::new("track.flac")));
}

#[test]
fn a_cue_sheet_and_a_cover_are_not_audio() {
    assert!(!is_audio(Path::new("album.cue")));
    assert!(!is_audio(Path::new("cover.jpg")));
}
