//! Ebook and comic containers: EPUB reading, CBZ pages, and PDF rasterization.

mod error;
mod format;

pub mod epub;

pub use epub::{
    EpubHref, EpubNode, EpubTableRow, EpubTocEntry, InlineKind, TextAlign, parse_chapter_xhtml,
    resolve_href,
};
pub use error::EbookError;
pub use format::BookFormat;
