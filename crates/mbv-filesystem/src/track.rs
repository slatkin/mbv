//! Track facts from a file's tags and audio properties, with the path's own
//! facts when the read fails.

use std::borrow::Cow;
use std::path::Path;
use std::time::Duration;

use lofty::config::ParseOptions;
use lofty::file::{AudioFile, TaggedFile, TaggedFileExt};
use lofty::probe::Probe;
use lofty::tag::Accessor;

/// What a Music row needs from one audio file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackFacts {
    /// The title tag, or the file stem when the tags carry no title.
    pub title: String,
    /// The artist tag.
    pub artist: Option<String>,
    /// The album tag.
    pub album: Option<String>,
    /// The disc number.
    pub disc: Option<u32>,
    /// The track number.
    pub track: Option<u32>,
    /// The audio properties' duration.
    pub duration: Option<Duration>,
}

/// The facts of one audio file: its tags and audio properties, or its path.
///
/// The primary tag answers first, then the first tag. Cover art is skipped so
/// track-row reads never allocate or copy picture bytes they discard. A failed
/// read is logged once and answered with the path's facts, so one unreadable
/// file never fails the listing that read it.
#[must_use]
pub fn read_track(path: &Path) -> TrackFacts {
    let options = ParseOptions::new().read_cover_art(false);
    let read = Probe::open(path).and_then(|probe| probe.options(options).read());
    match read {
        Ok(tagged) => tagged_facts(&tagged, path),
        Err(error) => {
            tracing::warn!(
                name: "filesystem.track.read_failed",
                target: "filesystem",
                path = %path.display(),
                error = %error,
                "reading a track's tags failed; using the file name"
            );
            path_facts(path)
        }
    }
}

/// The facts the file's tag and audio properties carry.
fn tagged_facts(tagged: &TaggedFile, path: &Path) -> TrackFacts {
    let tag = tagged.primary_tag().or_else(|| tagged.first_tag());
    let title = tag
        .and_then(Accessor::title)
        .map(Cow::into_owned)
        .filter(|title| !title.is_empty())
        .unwrap_or_else(|| file_stem(path));
    TrackFacts {
        title,
        artist: tag.and_then(Accessor::artist).map(Cow::into_owned),
        album: tag.and_then(Accessor::album).map(Cow::into_owned),
        disc: tag.and_then(Accessor::disk),
        track: tag.and_then(Accessor::track),
        duration: Some(tagged.properties().duration()),
    }
}

/// The facts of the path alone: the file stem as the title and no numbers.
fn path_facts(path: &Path) -> TrackFacts {
    TrackFacts {
        title: file_stem(path),
        artist: None,
        album: None,
        disc: None,
        track: None,
        duration: None,
    }
}

/// The file name without its extension.
fn file_stem(path: &Path) -> String {
    path.file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default()
}
