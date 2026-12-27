//! OPDS catalog client: feed acquisition, Atom parsing, pagination, downloads,
//! the local book cache, and reading-progress persistence.

mod atomic;
pub mod books_feed;
mod cache;
mod client;
mod error;
mod feed;
mod hex;
mod kosync;
mod progress;

pub use cache::{BookCache, DEFAULT_BOOK_CACHE_BYTES};
pub use client::OpdsClient;
pub use error::OpdsError;
pub use feed::{BookFormat, OpdsAcquisitionLink, OpdsBook, OpdsFeed, OpdsNavEntry, parse_feed};
pub use kosync::{KosyncPlace, KosyncProgress, KosyncStatus, koreader_partial_md5, kosync_place};
pub use progress::{LocalProgress, ReadingProgressStore, ReconcileResult};
