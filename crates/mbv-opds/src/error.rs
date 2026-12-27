//! The OPDS error type: every failure an OPDS request, parse, or store can
//! report.
//!
//! Written by hand like every other provider crate in the workspace: no
//! `anyhow`, no `thiserror`.

use std::{error::Error, fmt, io};

/// Everything that can go wrong between mbv and an OPDS server: a transport
/// failure, a rejected credential, an answered status, a body that is not
/// well-formed, or a URL this build cannot resolve.
#[derive(Debug)]
pub enum OpdsError {
    /// The request never reached the server, or failed below HTTP.
    Http { detail: String },
    /// The server rejected the credentials (HTTP 401).
    Unauthorized,
    /// The server refused this resource or catalog (HTTP 403).
    Forbidden,
    /// The server does not know this resource (HTTP 404).
    NotFound,
    /// The server is down or refusing work (HTTP 503).
    ServiceUnavailable,
    /// The body is not XML, or an element the caller requires is missing.
    Xml { detail: String },
    /// A local file operation failed.
    Io(io::Error),
    /// A URL, or a href relative to it, cannot be resolved.
    InvalidUrl { url: String },
    /// A JSON body was malformed.
    Json { detail: String },
    /// The worker running a request stopped without answering it: its job
    /// panicked, or no thread could be started for it.
    Worker { detail: String },
    /// The Service that asked for this work was replaced or removed while it
    /// ran, so its answer would land in a catalog, a cache, or a secret that no
    /// longer exists.
    Cancelled,
}

impl OpdsError {
    /// A malformed or incomplete XML document.
    pub(crate) fn xml(detail: impl Into<String>) -> Self {
        Self::Xml {
            detail: detail.into(),
        }
    }

    /// A URL that is not an absolute `http(s)` URL.
    pub(crate) fn invalid_url(url: &str) -> Self {
        Self::InvalidUrl {
            url: url.to_owned(),
        }
    }
}

impl fmt::Display for OpdsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Http { detail } => write!(f, "the OPDS request failed: {detail}"),
            Self::Unauthorized => write!(f, "the OPDS server rejected the credentials"),
            Self::Forbidden => write!(f, "the OPDS server denied access to the catalog"),
            Self::NotFound => write!(f, "the OPDS resource does not exist"),
            Self::ServiceUnavailable => write!(f, "the OPDS server is unavailable"),
            Self::Xml { detail } => write!(f, "invalid OPDS XML: {detail}"),
            Self::Io(source) => write!(f, "OPDS storage failed: {source}"),
            Self::InvalidUrl { url } => write!(f, "invalid OPDS URL: {url}"),
            Self::Json { detail } => write!(f, "invalid OPDS JSON: {detail}"),
            Self::Worker { detail } => {
                write!(f, "the OPDS worker stopped without answering: {detail}")
            }
            Self::Cancelled => write!(f, "the OPDS Service that asked for this is gone"),
        }
    }
}

impl Error for OpdsError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io(source) => Some(source),
            _ => None,
        }
    }
}

impl From<io::Error> for OpdsError {
    fn from(source: io::Error) -> Self {
        Self::Io(source)
    }
}
