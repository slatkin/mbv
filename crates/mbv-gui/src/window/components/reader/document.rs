//! The EPUB a reader shows (design D5 of `add-opds-ebook-reader`): the
//! archive's bytes, the package document read from them once, and the chapter
//! parse the reader asks for as it turns.
//!
//! Every chapter is the archive's own XHTML run through
//! [`parse_chapter_xhtml`], so what reaches the painter is the sanitized
//! [`EpubNode`] tree and never the document's markup. A reader holds one of
//! these for as long as its book is open.

use mbv_ebook::epub::EpubBook;
use mbv_ebook::{EbookError, EpubNode, EpubTocEntry, parse_chapter_xhtml};

/// An EPUB open for reading: its bytes and the structure read from them.
#[derive(Debug)]
pub struct EpubDocument {
    /// The container's own bytes, which each chapter read parses again.
    bytes: Vec<u8>,
    /// The package document: the manifest, the spine, and the metadata.
    book: EpubBook,
    /// The resolved href of every spine item, in reading order, which a
    /// chapter's internal links resolve against.
    spine_hrefs: Vec<String>,
    /// The uncompressed length of every spine document, in reading order: the
    /// weight a chapter carries in the book's reading progress (design D8).
    spine_bytes: Vec<u64>,
    /// The contents the book declares, read once with the package document. A
    /// book that declares none answers none.
    toc: Vec<EpubTocEntry>,
}

impl EpubDocument {
    /// Opens `bytes` as an EPUB.
    ///
    /// # Errors
    ///
    /// Returns [`EbookError`] as [`EpubBook::open`] does: a `Zip` error when
    /// the bytes are not a readable archive, an `InvalidEpub` one when the
    /// archive holds no container or package document at the path the
    /// container names, and an `Xml` one when either document is not
    /// well-formed.
    pub fn open(bytes: Vec<u8>) -> Result<Self, EbookError> {
        let book = EpubBook::open(&bytes)?;
        let spine_hrefs = book.spine_hrefs();
        let spine_bytes = spine_lengths(&book, &bytes);
        // A contents document the archive cannot give leaves the book without
        // a table of contents, never unreadable (design D7).
        let toc = book.toc(&bytes).unwrap_or_default();
        Ok(Self {
            bytes,
            book,
            spine_hrefs,
            spine_bytes,
            toc,
        })
    }

    /// The title the package document declares.
    #[must_use]
    pub fn title(&self) -> &str {
        &self.book.metadata.title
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

    /// The nodes of the chapter at `spine_idx`.
    ///
    /// # Errors
    ///
    /// Returns [`EbookError::OutOfRange`] when the spine holds no such
    /// document, and whatever the read or the parse reports when the archive
    /// cannot answer for the document's path or the document is not
    /// well-formed XHTML.
    pub fn chapter(&self, spine_idx: usize) -> Result<Vec<EpubNode>, EbookError> {
        let href = self
            .book
            .spine
            .get(spine_idx)
            .map(|item| item.href.clone())
            .ok_or(EbookError::OutOfRange {
                index: spine_idx,
                count: self.book.spine.len(),
            })?;
        let bytes = self.book.read_resource(&self.bytes, &href)?;
        let xhtml = String::from_utf8(bytes).map_err(|error| EbookError::InvalidEpub {
            detail: format!("{href} is not UTF-8: {error}"),
        })?;
        parse_chapter_xhtml(&xhtml, parent_dir(&href), spine_idx, &self.spine_hrefs)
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

/// The directory `path` lives in inside the archive, empty at its root.
fn parent_dir(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(dir, _)| dir)
}

/// The uncompressed length of every spine document, in reading order (design
/// D8): the weight each chapter carries in the book's reading progress. A
/// document the archive cannot give weighs nothing, so it neither claims a
/// share of the book nor divides by it.
fn spine_lengths(book: &EpubBook, bytes: &[u8]) -> Vec<u64> {
    book.spine
        .iter()
        .map(|item| {
            book.read_resource(bytes, &item.href)
                .map_or(0, |resource| u64::try_from(resource.len()).unwrap_or(0))
        })
        .collect()
}
