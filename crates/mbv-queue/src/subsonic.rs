//! Subsonic queue item: the identity, display, and playback facts of one track
//! of a Subsonic Music library, as design D10 lists them.
//!
//! The item keeps no playback state: a track plays from its beginning and has
//! no resume position. It carries no credential, no token, and no stream URL,
//! because the Player owner builds the stream request from its own setup when
//! the slot becomes active (design D11).

use super::items::{QueueItemContentId, duration_ticks_from_secs};

/// One queued Subsonic track.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
pub struct SubsonicQueueItem {
    /// The Music library folder the track was listed under.
    pub library_id: String,
    /// The folder the album sits in; empty in the album-only shape.
    pub group_id: String,
    /// The album folder of the track.
    pub album_id: String,
    /// The track's own id.
    pub track_id: String,
    /// The track's title, as its file tag reports it.
    pub title: String,
    /// The track's artist, as its file tag reports it.
    pub artist: String,
    /// The album folder's name.
    pub album: String,
    /// The track's length in whole seconds.
    pub duration_secs: u64,
    /// The album's cover id, absent when the album has no cover.
    pub cover_id: Option<String>,
    /// The extension the server reports for the stored file, with no dot. The
    /// Cast output maps it to a receiver content type.
    pub suffix: Option<String>,
}

impl SubsonicQueueItem {
    /// The track's length in ticks, the unit the shared queue presentation
    /// measures every item in. A length of zero means the server reported none.
    #[must_use]
    pub fn duration_ticks(&self) -> i64 {
        duration_ticks_from_secs(self.duration_secs)
    }

    #[must_use]
    pub fn duration(&self) -> Option<u64> {
        u64::try_from(self.duration_ticks())
            .ok()
            .filter(|ticks| *ticks > 0)
    }

    /// Typed Service-qualified identity: the Subsonic library and the track.
    #[must_use]
    pub fn content_id(&self) -> QueueItemContentId {
        QueueItemContentId::Subsonic {
            library_id: self.library_id.clone(),
            track_id: self.track_id.clone(),
        }
    }
}
