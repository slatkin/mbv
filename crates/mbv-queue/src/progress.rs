use super::{AudiobookshelfItem, QueueItem};
use mbv_emby_model::{EmbyItem, TICKS_PER_SECOND};

const MEANINGFUL_TRACK_COMPLETED_PROGRESS_TICKS: i64 = 30 * TICKS_PER_SECOND;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProgressObservation {
    Completed { position_ticks: i64, played: bool },
    Stopped { position_ticks: i64, played: bool },
}

impl ProgressObservation {
    /// Resolves the playback position to store in the canonical queue for this
    /// observation. A played finish always records zero so the slot presents
    /// as played (matching Emby's reset after completion + `mark_played`,
    /// Feed's local completion reset, and Audiobookshelf's finished state).
    #[must_use]
    pub fn position_to_record(self, item: &QueueItem) -> i64 {
        match self {
            Self::Completed {
                position_ticks,
                played,
            } => {
                if played {
                    0
                } else if position_ticks >= MEANINGFUL_TRACK_COMPLETED_PROGRESS_TICKS
                    && !item.is_audio()
                {
                    position_ticks
                } else {
                    item.playback_position_ticks()
                }
            }
            Self::Stopped {
                position_ticks,
                played,
            } => {
                if played {
                    0
                } else if position_ticks > 0 && !item.is_audio() {
                    position_ticks
                } else {
                    item.playback_position_ticks()
                }
            }
        }
    }

    #[must_use]
    pub fn played(self) -> bool {
        match self {
            Self::Completed { played, .. } | Self::Stopped { played, .. } => played,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SlotProgress {
    pub position_ticks: i64,
    pub played: bool,
}

impl SlotProgress {
    #[must_use]
    pub fn from_item(item: &EmbyItem) -> Self {
        Self {
            position_ticks: item.playback_position_ticks,
            played: item.played,
        }
    }

    /// Progress from any item kind: the progress the item stores, or the
    /// defaults for a kind that keeps none.
    pub(crate) fn from_queue_item(item: &QueueItem) -> Self {
        item.stored_progress().unwrap_or_default()
    }
}

/// Writes a resolved position/played pair into whichever kind `item` is.
/// Called by queue progress mutations and refresh reconciliation.
pub(crate) fn apply_progress_to_queue_item(
    item: &mut QueueItem,
    position_ticks: i64,
    played: bool,
) {
    match item {
        QueueItem::Emby(emby) => {
            emby.playback_position_ticks = position_ticks;
            emby.played = played;
        }
        QueueItem::Feed(entry) => {
            entry.position_ticks = position_ticks;
            entry.played = played;
        }
        QueueItem::Audiobookshelf(AudiobookshelfItem::Episode(episode)) => {
            episode.position_ticks = position_ticks;
            episode.played = played;
            episode.is_finished = played;
        }
        QueueItem::Audiobookshelf(AudiobookshelfItem::Book(book)) => {
            book.position_ticks = position_ticks;
            book.played = played;
            book.is_finished = played;
        }
        // A Twitch item, a Subsonic track, and a Filesystem track keep no
        // playback state, so progress never writes them.
        QueueItem::Twitch(_) | QueueItem::Subsonic(_) | QueueItem::Filesystem(_) => {}
    }
}
