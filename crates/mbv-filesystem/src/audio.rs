//! Extension-only audio classification, and the content type for an extension.

use std::path::Path;

use lofty::file::FileType;

/// Whether `path` names an audio file, judged by its extension alone.
///
/// No file content is read, so a folder listing stays cheap: a `.cue` sheet, a
/// `.jpg` cover, and any other non-audio extension are not audio.
#[must_use]
pub fn is_audio(path: &Path) -> bool {
    FileType::from_path(path).is_some()
}

/// The HTTP content type for an audio file extension (case-insensitive).
///
/// This is the table the Subsonic Cast arm uses. `mp3` and any extension
/// outside it keep `audio/mpeg`, so a player always receives a type.
#[must_use]
pub fn audio_content_type(extension: &str) -> &'static str {
    if extension.eq_ignore_ascii_case("flac") {
        "audio/flac"
    } else if extension.eq_ignore_ascii_case("ogg") || extension.eq_ignore_ascii_case("opus") {
        "audio/ogg"
    } else if extension.eq_ignore_ascii_case("m4a") || extension.eq_ignore_ascii_case("mp4") {
        "audio/mp4"
    } else if extension.eq_ignore_ascii_case("aac") {
        "audio/aac"
    } else if extension.eq_ignore_ascii_case("wav") {
        "audio/wav"
    } else {
        "audio/mpeg"
    }
}
