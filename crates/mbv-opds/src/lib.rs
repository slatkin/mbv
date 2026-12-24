//! OPDS catalog client: feed acquisition, Atom parsing, pagination, and downloads.

mod client;
mod error;
mod feed;
mod kosync;

pub use client::OpdsClient;
pub use error::OpdsError;
pub use feed::{
    BookFormat, OpdsAcquisitionLink, OpdsBook, OpdsFeed, OpdsNavEntry, OpenSearchTemplate,
    parse_feed, parse_opensearch_template,
};
pub use kosync::{KosyncProgress, KosyncStatus, koreader_partial_md5};
