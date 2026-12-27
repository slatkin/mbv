//! The Books destination's book downloads (change `add-opds-ebook-reader`,
//! task 5.2, design D4): the acquisition link one book offers in the format the
//! reader asks for, streamed into the local book cache by a worker.
//!
//! The cache is the answer before the network is: a book already downloaded is
//! returned as it is, so re-opening a book costs no request, and only a book the
//! cache does not hold takes the acquisition link the feed advertised. Which of
//! the two it is, the worker decides (change `add-opds-ebook-reader`, review fix
//! for PR #1166, findings 6 and 7): this module builds the ask from the catalog
//! alone, so the core thread never opens the cache, scans its directory, or takes
//! its lock.

use crate::app::App;
use crate::app::dispatch::opds::worker::OpdsReadAsk;
use mbv_opds::{BookFormat, OpdsAcquisitionLink, OpdsBook};

impl App {
    /// The read request for `book_id` in `format` (change
    /// `add-opds-ebook-reader`, review fix for PR #1166, finding 5): the identity
    /// the file lives under, the acquisition link a cache miss downloads, and the
    /// cache handle the worker opens.
    ///
    /// The book's identity in the cache is `<book_id>::<format>`, the key its
    /// reading position is recorded under, so one book in two formats is two
    /// entries and each opens where it was left.
    pub(in crate::app) fn opds_read_ask(&self, book_id: &str, format: BookFormat) -> OpdsReadAsk {
        // A cached book needs no acquisition link, whatever the feed displays
        // today, and a cached book is the worker's to find: an ask that names no
        // link opens the cached file and reports the miss otherwise.
        let href = self.opds_acquisition_href(book_id, format);
        let title = self
            .opds_catalog
            .book(book_id)
            .map_or_else(|| book_id.to_owned(), |book| book.title.clone());
        OpdsReadAsk {
            book_id: book_id.to_owned(),
            title,
            format,
            key: opds_book_key(book_id, format),
            href,
            cache: self.opds_library.books.clone(),
            publish: std::sync::Arc::clone(&self.opds_library.publish),
        }
    }

    /// The acquisition link of `book_id` offering `format`, from the catalog:
    /// the file a cache miss downloads, and `None` when the catalog does not
    /// carry the book or offers no acquisition this build can open in
    /// `format`.
    fn opds_acquisition_href(&self, book_id: &str, format: BookFormat) -> Option<String> {
        let book = self.opds_catalog.book(book_id)?;
        acquisition_href(book, format).map(|link| link.href.clone())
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
