//! The ebook error type: every failure an EPUB, CBZ, or PDF read can report.
//!
//! Written by hand like every other provider crate in the workspace: no
//! `anyhow`, no `thiserror`.

use std::{error::Error, fmt, io};

use image::ImageError;
use zip::result::ZipError;

/// Everything that can go wrong between mbv and an ebook container: a local
/// file failure, an archive that does not hold what its format promises, or a
/// document this build cannot decode.
#[derive(Debug)]
pub enum EbookError {
    /// A local file or stream operation failed.
    Io(io::Error),
    /// The ZIP container is unreadable, or the entry looked for is not in it.
    Zip(ZipError),
    /// The document is not XML, or an element the caller requires is missing.
    Xml { detail: String },
    /// The archive is not a readable EPUB.
    InvalidEpub { detail: String },
    /// The PDF is password protected, which this build cannot open.
    EncryptedPdf,
    /// The document is not a readable PDF.
    InvalidPdf { detail: String },
    /// The archive is not a readable comic.
    InvalidCbz { detail: String },
    /// A page or cover could not be encoded as an image.
    ImageEncode(ImageError),
    /// A page index is past the last page of the document.
    OutOfRange { index: usize, count: usize },
}

impl EbookError {
    /// A malformed or incomplete XML document.
    pub(crate) fn xml(detail: impl Into<String>) -> Self {
        Self::Xml {
            detail: detail.into(),
        }
    }

    /// An archive that is not a readable EPUB.
    pub(crate) fn invalid_epub(detail: impl Into<String>) -> Self {
        Self::InvalidEpub {
            detail: detail.into(),
        }
    }
}

impl fmt::Display for EbookError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(source) => write!(f, "ebook storage failed: {source}"),
            Self::Zip(source) => write!(f, "the ebook archive is unreadable: {source}"),
            Self::Xml { detail } => write!(f, "invalid ebook XML: {detail}"),
            Self::InvalidEpub { detail } => write!(f, "invalid EPUB: {detail}"),
            Self::EncryptedPdf => write!(f, "the PDF is password protected"),
            Self::InvalidPdf { detail } => write!(f, "invalid PDF: {detail}"),
            Self::InvalidCbz { detail } => write!(f, "invalid CBZ: {detail}"),
            Self::ImageEncode(source) => write!(f, "image encoding failed: {source}"),
            Self::OutOfRange { index, count } => {
                write!(f, "page {index} is past the last page ({count} pages)")
            }
        }
    }
}

impl Error for EbookError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io(source) => Some(source),
            Self::Zip(source) => Some(source),
            Self::ImageEncode(source) => Some(source),
            Self::Xml { .. }
            | Self::InvalidEpub { .. }
            | Self::EncryptedPdf
            | Self::InvalidPdf { .. }
            | Self::InvalidCbz { .. }
            | Self::OutOfRange { .. } => None,
        }
    }
}

impl From<io::Error> for EbookError {
    fn from(source: io::Error) -> Self {
        Self::Io(source)
    }
}

impl From<ZipError> for EbookError {
    fn from(source: ZipError) -> Self {
        Self::Zip(source)
    }
}
