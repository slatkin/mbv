//! OPDS catalog client: feed acquisition, Atom parsing, pagination, and downloads.

mod error;
mod feed;

pub use error::OpdsError;
pub use feed::{
    BookFormat, OpdsAcquisitionLink, OpdsBook, OpdsFeed, OpdsNavEntry, OpenSearchTemplate,
    parse_feed, parse_opensearch_template,
};
