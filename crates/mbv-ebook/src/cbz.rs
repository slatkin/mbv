//! Comic archives: the image entries of a CBZ, in the order a reader turns
//! them.
//!
//! A CBZ is a ZIP of page scans plus whatever else the tool that made it left
//! behind, so the reader keeps only the entries it can display and sorts what
//! survives the way a person numbers pages: `page2` before `page10`.

use std::io::{Cursor, Read};

use zip::ZipArchive;

use crate::error::EbookError;

/// The directory macOS puts `AppleDouble` resource forks in: every entry under
/// it is noise rather than a page.
const MACOSX: &str = "__MACOSX";

/// One page of a comic archive: where its image sits in the ZIP, and what kind
/// of image it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CbzPage {
    /// The page image's ZIP-internal path, from the archive root.
    pub path: String,
    /// The media type of the page image, such as `image/jpeg`.
    pub media_type: String,
}

/// A comic archive: its image pages, in the order a reader turns them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CbzBook {
    /// The pages, in natural path order.
    pub pages: Vec<CbzPage>,
}

impl CbzBook {
    /// Opens the CBZ held in `zip_bytes`.
    ///
    /// An archive holding no displayable image opens as a book with no pages:
    /// an empty comic is empty, not broken.
    ///
    /// # Errors
    ///
    /// Returns [`EbookError::Zip`] when `zip_bytes` is not a readable ZIP.
    pub fn open(zip_bytes: &[u8]) -> Result<Self, EbookError> {
        let archive = ZipArchive::new(Cursor::new(zip_bytes))?;
        let mut pages = Vec::new();
        for name in archive.file_names() {
            let path = name?.into_owned();
            if let Some(media_type) = page_media_type(&path) {
                pages.push(CbzPage {
                    path,
                    media_type: media_type.to_owned(),
                });
            }
        }
        pages.sort_by_cached_key(|page| natural_sort_key(&page.path));
        Ok(Self { pages })
    }

    /// Extracts the image of the page at `page_idx` from the archive
    /// `zip_bytes`.
    ///
    /// # Errors
    ///
    /// Returns [`EbookError::OutOfRange`] when `page_idx` is past the last page,
    /// [`EbookError::Zip`] when the archive is unreadable or no longer holds the
    /// entry the page names, and [`EbookError::Io`] when decompressing it fails.
    pub fn read_page(&self, zip_bytes: &[u8], page_idx: usize) -> Result<Vec<u8>, EbookError> {
        let page = self.pages.get(page_idx).ok_or(EbookError::OutOfRange {
            index: page_idx,
            count: self.pages.len(),
        })?;
        let mut archive = ZipArchive::new(Cursor::new(zip_bytes))?;
        let mut bytes = Vec::new();
        archive.by_name(&page.path)?.read_to_end(&mut bytes)?;
        Ok(bytes)
    }

    /// The number of pages the comic holds.
    #[must_use]
    pub fn page_count(&self) -> usize {
        self.pages.len()
    }
}

/// The media type of the page image `path` names, or `None` when the entry is
/// not a page: a directory, a dotfile, something under `__MACOSX`, or a file
/// this build cannot display.
fn page_media_type(path: &str) -> Option<&'static str> {
    if path.ends_with('/') {
        return None;
    }
    let mut parts = path.split('/');
    let file_name = parts.next_back()?;
    // A leading dot covers both a dotfile and a name that is all extension,
    // such as `.jpg`.
    if file_name.starts_with('.') || parts.any(|part| part == MACOSX) {
        return None;
    }
    match file_name.rsplit_once('.')?.1.to_ascii_lowercase().as_str() {
        "jpg" | "jpeg" => Some("image/jpeg"),
        "png" => Some("image/png"),
        "webp" => Some("image/webp"),
        "gif" => Some("image/gif"),
        _ => None,
    }
}

/// One run of a path: the characters between two numbers, or the digits of one
/// number.
///
/// Comparing two keys segment by segment orders `page2` before `page10`, which
/// plain string order cannot.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Segment {
    /// A run of characters holding no digits, compared as text.
    Text(String),
    /// A run of digits, compared as a number.
    Number(u64),
}

/// The sort key that orders `path` naturally: its text and its numbers as
/// alternating segments.
#[must_use]
pub fn natural_sort_key(path: &str) -> Vec<Segment> {
    let mut segments = Vec::new();
    let mut run = String::new();
    let mut run_is_number = false;
    for character in path.chars() {
        let is_number = character.is_ascii_digit();
        if !run.is_empty() && is_number != run_is_number {
            segments.push(segment(std::mem::take(&mut run), run_is_number));
        }
        run_is_number = is_number;
        run.push(character);
    }
    if !run.is_empty() {
        segments.push(segment(run, run_is_number));
    }
    segments
}

/// `run` as the segment it spells: a number when `is_number`, text otherwise.
fn segment(run: String, is_number: bool) -> Segment {
    if !is_number {
        return Segment::Text(run);
    }
    // A run too long for a `u64` is an absurd page number, not an error: sort it
    // after every one that fits.
    Segment::Number(run.parse().unwrap_or(u64::MAX))
}
