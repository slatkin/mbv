//! The receiver content type of a stored file's suffix (add-subsonic-service
//! design D11). The Cast output labels a track's stream with it, because
//! `CastMediaItem` requires a content type and a receiver's LOAD can refuse a
//! mislabelled file.

/// The content type a Cast receiver is given for a file with `suffix`, the
/// extension the server reports for the stored file.
///
/// An `mp3` file, an unknown suffix, and a file whose suffix the server does
/// not report all answer `audio/mpeg` — the label an MP3 stream takes and the
/// same fallback the Feed Cast arm uses. The other labels are the ones design
/// D11 lists. The suffix is compared without case, because a stored filename's
/// extension may be upper case.
#[must_use]
pub fn suffix_content_type(suffix: Option<&str>) -> &'static str {
    match suffix.map(str::to_ascii_lowercase).as_deref() {
        Some("flac") => "audio/flac",
        Some("ogg" | "opus") => "audio/ogg",
        Some("m4a" | "mp4") => "audio/mp4",
        Some("aac") => "audio/aac",
        Some("wav") => "audio/wav",
        _ => "audio/mpeg",
    }
}
