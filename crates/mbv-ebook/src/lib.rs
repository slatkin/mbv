//! Ebook and comic containers: EPUB reading, CBZ pages, and PDF rasterization.

mod error;
mod format;

pub mod epub;

pub use error::EbookError;
pub use format::BookFormat;
