//! The EPUB a reader shows (design D5 of `add-opds-ebook-reader`): the
//! archive's bytes, the package document read from them once, and the chapter
//! parse the reader asks for as it turns.
//!
//! Every chapter is the archive's own XHTML run through
//! [`parse_chapter_xhtml`], so what reaches the painter is the sanitized
//! [`EpubNode`] tree and never the document's markup. A reader holds one of
//! these for as long as its book is open, and the package document comes
//! parsed from the book host, so opening a book reads it once.

use std::sync::Arc;

use mbv_ebook::epub::EpubBook;
use mbv_ebook::{EbookError, EpubNode, EpubTocEntry};

/// An EPUB open for reading: its bytes and the package document parsed from
/// them.
#[derive(Debug)]
pub struct EpubDocument {
    /// The container's own bytes, which each chapter read parses again.
    bytes: Arc<Vec<u8>>,
    /// The package document: the manifest, the spine, and the metadata.
    book: Arc<EpubBook>,
    /// The resolved href of every spine item, in reading order, which a
    /// chapter's internal links resolve against.
    spine_hrefs: Vec<String>,
    /// The uncompressed length of every spine document, in reading order: the
    /// weight a chapter carries in the book's reading progress (design D8).
    spine_bytes: Vec<u64>,
    /// The contents the book declares, read once with the package document. A
    /// book that declares none answers none.
    toc: Vec<EpubTocEntry>,
    /// The spine index where an unread book opens: the first content chapter,
    /// skipping leading cover and front-matter pages.
    content_start: usize,
}

impl EpubDocument {
    /// The document of `bytes`, opened as the package document `book` the book
    /// host already read from them.
    #[must_use]
    pub fn open(bytes: Arc<Vec<u8>>, book: Arc<EpubBook>) -> Self {
        let spine_hrefs = book.spine_hrefs();
        let spine_bytes = book.spine_lengths(&bytes);
        // A contents document the archive cannot give leaves the book without
        // a table of contents, never unreadable (design D7).
        let toc = book.toc(&bytes).unwrap_or_default();
        let content_start = book.content_start(&bytes, &toc);
        Self {
            bytes,
            book,
            spine_hrefs,
            spine_bytes,
            toc,
            content_start,
        }
    }

    /// The spine index where an unread book starts reading: the first content
    /// chapter, keeping `Prev` and the table of contents able to visit earlier
    /// pages.
    #[must_use]
    pub fn content_start(&self) -> usize {
        self.content_start
    }

    /// The title the package document declares.
    #[must_use]
    pub fn title(&self) -> &str {
        &self.book.metadata.title
    }

    /// The authors the package document declares.
    #[must_use]
    pub fn authors(&self) -> &[String] {
        &self.book.metadata.authors
    }

    /// The archive path of the book's cover image, when the package declares one.
    #[must_use]
    pub fn cover_path(&self) -> Option<&str> {
        self.book.cover_path()
    }

    /// The number of documents in the reading order.
    #[must_use]
    pub fn spine_len(&self) -> usize {
        self.book.spine.len()
    }

    /// The uncompressed length of every spine document, in reading order
    /// (design D8): a chapter's share of the book is its share of these bytes.
    #[must_use]
    pub fn spine_bytes(&self) -> &[u64] {
        &self.spine_bytes
    }

    /// The contents the book declares, in reading order (design D7).
    #[must_use]
    pub fn toc(&self) -> &[EpubTocEntry] {
        &self.toc
    }

    /// How many entries the book's contents hold, nested ones included (design
    /// D7). A count names no entry, so it copies no title.
    #[must_use]
    pub fn toc_len(&self) -> usize {
        count_entries(&self.toc)
    }

    /// The nodes of the chapter at `spine_idx`.
    ///
    /// # Errors
    ///
    /// Returns [`EbookError::OutOfRange`] when the spine holds no such
    /// document, and whatever the read or the parse reports when the archive
    /// cannot answer for the document's path or the document is not
    /// well-formed XHTML.
    pub fn chapter(&self, spine_idx: usize) -> Result<Vec<EpubNode>, EbookError> {
        self.book
            .parse_chapter(&self.bytes, spine_idx, &self.spine_hrefs)
    }
}

impl PartialEq for EpubDocument {
    /// Two documents are one only when they are the same open archive: the
    /// reader that keeps the book it already holds re-paints the chapter it
    /// cached instead of reading it again.
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other)
    }
}

/// The number of entries in `entries`, and of every entry nested under them.
fn count_entries(entries: &[EpubTocEntry]) -> usize {
    entries
        .iter()
        .map(|entry| 1 + count_entries(&entry.children))
        .sum()
}
