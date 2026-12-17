//! Audiobookshelf browse tabs: the one-shot browse-kind dispatch plus the
//! podcast and book browse states, which live in sibling files by tab.

pub mod books;
mod podcast;

#[doc(inline)]
pub use books::{AudiobookshelfBookBrowseState, BookRow, book_rows};
#[doc(inline)]
pub use podcast::{
    AudiobookshelfBrowseState, AudiobookshelfEpisodeFilter, PillSelection, PodcastDetailScope,
    PodcastDisplayRow, podcast_display_rows,
};

/// The resolved browse kind for an Audiobookshelf library tab, derived once
/// from the library's `media_type` at the browse-dispatch seam. Downstream
/// renderers/input handlers branch on this value and never re-read
/// `media_type` per action (service-browse-dispatch capability).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudiobookshelfBrowseKind {
    Podcast,
    Book,
}

impl AudiobookshelfBrowseKind {
    /// `media_type` values other than `"book"` resolve to Podcast, matching
    /// the pre-book behavior for the only two media types ABS exposes.
    #[must_use]
    pub fn from_media_type(media_type: &str) -> Self {
        if media_type == "book" {
            Self::Book
        } else {
            Self::Podcast
        }
    }
}
#[cfg(test)]
mod tests;
