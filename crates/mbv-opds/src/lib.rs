//! OPDS catalog client: feed acquisition, Atom parsing, pagination, downloads,
//! the local book cache, and reading-progress persistence.

mod atomic;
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
pub use feed::{
    BookFormat, OpdsAcquisitionLink, OpdsBook, OpdsFeed, OpdsNavEntry, OpenSearchTemplate,
    parse_feed, parse_opensearch_template,
};
pub use kosync::{KosyncProgress, KosyncStatus, koreader_partial_md5};
pub use progress::{LocalProgress, ReadingProgressStore, ReconcileResult};
