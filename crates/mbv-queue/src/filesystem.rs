//! Filesystem queue item: the identity, display, and playback facts of one
//! track of a Filesystem Music library, as design D5 lists them.
//!
//! The item keeps no playback state: a track plays from its beginning and has
//! no resume position. It carries the origin machine's identity, the library
//! folder, and the track's path relative to it, never a Service credential. A
//! track another machine holds carries that machine's share URL, whose token is
//! redacted from `Debug`, so a logged queue item never shows one.

use std::fmt;

use super::items::{QueueItemContentId, duration_ticks_from_secs};

/// One queued Filesystem track.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
pub struct FilesystemQueueItem {
    /// `this_machine()` of the machine that holds the file.
    pub origin: String,
    /// The added folder that holds the track: an absolute path, as saved.
    pub library: String,
    /// The track's path relative to `library`, `/`-separated.
    pub path: String,
    /// The track's title, as its file tag reports it.
    pub title: String,
    /// The track's artist, as its file tag reports it.
    pub artist: String,
    /// The track's album, as its file tag reports it.
    pub album: String,
    /// The track's length in whole seconds; absent when the file reports none.
    pub duration_secs: Option<u64>,
    /// The lower-case file extension the content type is derived from.
    pub extension: String,
    /// The share of a track another machine holds; absent when the item's own
    /// origin plays it from disk.
    pub share: Option<FilesystemShare>,
}

impl FilesystemQueueItem {
    /// The track's length in ticks, the unit the shared queue presentation
    /// measures every item in. A track with no reported length is zero.
    #[must_use]
    pub fn duration_ticks(&self) -> i64 {
        self.duration_secs.map_or(0, duration_ticks_from_secs)
    }

    /// The track's reported length in whole seconds, `None` when the file
    /// reports none.
    #[must_use]
    pub fn duration(&self) -> Option<u64> {
        self.duration_secs
    }

    /// Typed Service-qualified identity: the machine that holds the file, its
    /// library folder, and the track's path in that folder.
    #[must_use]
    pub fn content_id(&self) -> QueueItemContentId {
        QueueItemContentId::Filesystem {
            origin: self.origin.clone(),
            library: self.library.clone(),
            path: self.path.clone(),
        }
    }
}

/// The share URL the Owner that holds a file mints for a peer:
/// `http://<ip>:<port>/fs/<token>`. The token is the only key its listener
/// answers to, so it is never printed.
#[derive(Clone, PartialEq, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
pub struct FilesystemShare {
    pub url: String,
}

/// Prints the share's address and redacts its token, so a logged queue item
/// shows where a track is served and never the key that serves it (design D5).
impl fmt::Debug for FilesystemShare {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FilesystemShare")
            .field("url", &self.redacted_url())
            .finish()
    }
}

impl FilesystemShare {
    /// The share URL with everything after its last `/` replaced: the address a
    /// log line may show, and never the token.
    fn redacted_url(&self) -> String {
        match self.url.rsplit_once('/') {
            Some((address, _token)) => format!("{address}/<redacted>"),
            None => String::from("<redacted>"),
        }
    }
}
