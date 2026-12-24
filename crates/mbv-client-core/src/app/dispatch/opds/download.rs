//! The Books destination's book downloads (change `add-opds-ebook-reader`,
//! task 5.2, design D4): the acquisition link one book offers in the format the
//! reader asks for, streamed into the local book cache.
//!
//! The cache is the answer before the network is: a book already downloaded is
//! returned as it is, so re-opening a book costs no request, and only a book the
//! cache does not hold takes the acquisition link the feed advertised.

use crate::app::App;
use mbv_opds::{BookFormat, OpdsAcquisitionLink, OpdsBook, OpdsError};
use std::path::PathBuf;

impl App {
    /// The local file holding `book_id` in `format`, downloading it when the
    /// cache does not hold it yet.
    ///
    /// The book's identity in the cache is `<book_id>::<format>`, the key its
    /// reading position is recorded under, so one book in two formats is two
    /// entries and each opens where it was left.
    ///
    /// The download streams into a temporary file beside the cache and is
    /// published by [`mbv_opds::BookCache::put_file`], which moves it into
    /// place: a download that fails or is cut short leaves the cache unchanged,
    /// and a book of any size never passes through memory.
    ///
    /// # Errors
    ///
    /// On a cache miss alone, returns [`OpdsError::NotFound`] when the Service
    /// is not connected, when the feed on display does not carry the book, when
    /// the book offers no acquisition in `format`, or when the cache directory
    /// cannot be opened; and the classified transport or storage failure of a
    /// download. A book the cache already holds is the answer whatever the
    /// Service's state and whatever the feed displays.
    pub fn download_opds_book(
        &mut self,
        book_id: &str,
        format: BookFormat,
    ) -> Result<PathBuf, OpdsError> {
        self.opds_library.ensure_books();
        let Some(cache) = self.opds_library.books.as_ref() else {
            return Err(OpdsError::NotFound);
        };
        let key = opds_book_key(book_id, format);
        if let Some(cached) = cache.get(&key, format) {
            return Ok(cached);
        }
        let href = self.opds_acquisition_href(book_id, format)?;
        let client = self
            .opds_runtime
            .gate
            .committed
            .clone()
            .ok_or(OpdsError::NotFound)?;
        let temporary = cache.root().join(format!(
            "download-{:016x}.{}.tmp",
            fnv(book_id),
            format.slug()
        ));
        let downloaded = client
            .download_book(&href, &temporary)
            .and_then(|()| cache.put_file(&key, format, &temporary));
        // The file is inside the cache now, whether the move landed or not; the
        // temporary file is never the cache's answer.
        let _ = std::fs::remove_file(&temporary);
        downloaded
    }

    /// The acquisition link of `book_id` offering `format`, from the feed on
    /// display: the file the download streams.
    ///
    /// # Errors
    ///
    /// Returns [`OpdsError::NotFound`] when the feed does not carry the book or
    /// the book offers no acquisition this build can open in `format`.
    fn opds_acquisition_href(
        &self,
        book_id: &str,
        format: BookFormat,
    ) -> Result<String, OpdsError> {
        let book = self
            .opds_browse
            .current_feed
            .as_ref()
            .and_then(|feed| feed.books.iter().find(|book| book.id == book_id))
            .ok_or(OpdsError::NotFound)?;
        acquisition_href(book, format)
            .map(|link| link.href.clone())
            .ok_or(OpdsError::NotFound)
    }
}

/// The acquisition link of `book` that offers `format`: the first whose
/// declared media type names it, in the feed's own order.
#[must_use]
fn acquisition_href(book: &OpdsBook, format: BookFormat) -> Option<&OpdsAcquisitionLink> {
    book.acquisitions
        .iter()
        .find(|link| BookFormat::from_mime(&link.mime_type) == Some(format))
}

/// The book cache's key for one book in one format: the identity its reading
/// position is recorded under (`add-opds-ebook-reader`, design D8).
#[must_use]
pub(in crate::app) fn opds_book_key(book_id: &str, format: BookFormat) -> String {
    format!("{book_id}::{}", format.slug())
}

/// A short, path-safe identity for a book id: FNV-1a over its bytes, so the
/// temporary download file names the book without carrying its id's own
/// separators into a file name.
fn fnv(value: &str) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in value.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}
