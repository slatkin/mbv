//! The synchronous OPDS HTTP client: root-feed validation, feed fetching,
//! search, cover bytes, and streaming book download.
//!
//! Every request carries the configured username and password as RFC 7617 HTTP
//! Basic authentication. The password travels only in that header: it is never
//! part of a URL and never logged.

use std::fmt;
use std::fs::File;
use std::io;
use std::path::Path;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;

use crate::{OpdsError, OpdsFeed, OpenSearchTemplate, parse_feed, parse_opensearch_template};

/// The path an OPDS server answers its root catalog feed at.
const ROOT_FEED_PATH: &str = "/opds";

/// The query parameter an OPDS search URI template carries.
const SEARCH_TERMS: &str = "{searchTerms}";

/// The largest cover body this client reads.
const MAX_COVER_BYTES: u64 = 8 * 1024 * 1024;

/// One OPDS server, reached with one set of credentials.
///
/// Cloning shares the HTTP agent's connection pool and TLS connector, so a
/// cover, download, or progress worker took its own handle instead of building
/// a second client for the server the runtime already reached.
#[derive(Clone)]
pub struct OpdsClient {
    /// The server URL as configured, without a trailing slash.
    server_url: String,
    /// The scheme and authority `server_url` names: where `KOSync` hangs off.
    origin: String,
    username: String,
    password: String,
    agent: ureq::Agent,
}

impl OpdsClient {
    /// A client for one OPDS server. No request is sent until a method is
    /// called.
    #[must_use]
    pub fn new(server_url: &str, username: &str, password: &str) -> Self {
        let server_url = server_url.trim().trim_end_matches('/').to_owned();
        Self {
            origin: origin_of(&server_url),
            server_url,
            username: username.to_owned(),
            password: password.to_owned(),
            agent: mbv_net::native_tls_agent(mbv_net::HttpService::Opds, None, None),
        }
    }

    /// Replaces the HTTP agent, so a test drives the client over an in-memory
    /// transport.
    #[must_use]
    pub fn with_test_agent(mut self, agent: ureq::Agent) -> Self {
        self.agent = agent;
        self
    }

    /// The root catalog feed: `/opds` under the configured server URL, or the
    /// configured URL itself when it already names `/opds`.
    ///
    /// This is the request a setup validates against: a feed that parses proves
    /// both the credentials and the catalog.
    ///
    /// # Errors
    ///
    /// Returns the classified transport, authentication, or parse failure.
    pub fn fetch_root_feed(&self) -> Result<OpdsFeed, OpdsError> {
        let url = if self.server_url.ends_with(ROOT_FEED_PATH) {
            self.server_url.clone()
        } else {
            format!("{}{ROOT_FEED_PATH}", self.server_url)
        };
        self.fetch_feed(&url)
    }

    /// One catalog feed at `url`, with every href it carries resolved against
    /// that URL.
    ///
    /// # Errors
    ///
    /// Returns the classified transport, authentication, or parse failure.
    pub fn fetch_feed(&self, url: &str) -> Result<OpdsFeed, OpdsError> {
        let body = self.get_text(url)?;
        parse_feed(&body, url)
    }

    /// One search feed: `template_url` with its `{searchTerms}` replaced by the
    /// percent-encoded `query`.
    ///
    /// # Errors
    ///
    /// Returns the classified transport, authentication, or parse failure.
    pub fn search(&self, template_url: &str, query: &str) -> Result<OpdsFeed, OpdsError> {
        let encoded = mbv_net::encode_path_segment(query).to_string();
        self.fetch_feed(&template_url.replace(SEARCH_TERMS, &encoded))
    }

    /// The search URI template one `OpenSearch` description advertises: `url`
    /// fetched and parsed. A root feed names its search endpoint with either
    /// such a description or the template itself, so this is the call a caller
    /// makes for the description shape.
    ///
    /// # Errors
    ///
    /// Returns the classified transport or authentication failure, and
    /// [`OpdsError::Xml`] when the description declares no Atom `Url` template.
    pub fn fetch_search_template(&self, url: &str) -> Result<OpenSearchTemplate, OpdsError> {
        let description = self.get_text(url)?;
        parse_opensearch_template(&description)
    }

    /// The bytes of one cover image.
    ///
    /// # Errors
    ///
    /// Returns the classified transport or authentication failure, and
    /// [`OpdsError::Http`] when the body cannot be read.
    pub fn fetch_cover(&self, url: &str) -> Result<Vec<u8>, OpdsError> {
        self.get(url)?
            .body_mut()
            .with_config()
            .limit(MAX_COVER_BYTES)
            .read_to_vec()
            .map_err(|error| OpdsError::Http {
                detail: format!("the cover body could not be read: {error}"),
            })
    }

    /// Streams one book file to `dest`, without holding it in memory.
    ///
    /// # Errors
    ///
    /// Returns the classified transport or authentication failure, and
    /// [`OpdsError::Io`] when `dest` cannot be written.
    pub fn download_book(&self, url: &str, dest: &Path) -> Result<(), OpdsError> {
        let mut response = self.get(url)?;
        let mut reader = response.body_mut().as_reader();
        let mut file = File::create(dest)?;
        io::copy(&mut reader, &mut file)?;
        Ok(())
    }

    /// The body of one GET, as text.
    pub(crate) fn get_text(&self, url: &str) -> Result<String, OpdsError> {
        self.get(url)?
            .body_mut()
            .read_to_string()
            .map_err(|error| OpdsError::Http {
                detail: format!("the response body could not be read: {error}"),
            })
    }

    /// The scheme and authority of the configured server URL: the origin
    /// `KOSync`'s endpoints hang off.
    pub(crate) fn origin(&self) -> &str {
        &self.origin
    }

    /// One GET carrying this client's credentials.
    pub(crate) fn get(&self, url: &str) -> Result<ureq::http::Response<ureq::Body>, OpdsError> {
        self.agent
            .get(url)
            .header("Authorization", &self.authorization())
            .call()
            .map_err(|error| transfer_error(&error))
    }

    /// One PUT carrying this client's credentials and the JSON `body`. The
    /// answered body is of no use to the caller.
    pub(crate) fn put_json(&self, url: &str, body: &str) -> Result<(), OpdsError> {
        let _response = self
            .agent
            .put(url)
            .header("Authorization", &self.authorization())
            .header("Content-Type", "application/json")
            .send(body)
            .map_err(|error| transfer_error(&error))?;
        Ok(())
    }

    /// The `Authorization` header value of every request: RFC 7617 Basic, the
    /// credentials base64-encoded.
    fn authorization(&self) -> String {
        let credentials = format!("{}:{}", self.username, self.password);
        format!("Basic {}", STANDARD.encode(credentials))
    }
}

/// The credentials never reach a [`fmt::Debug`] output: only the server and the
/// user name do.
impl fmt::Debug for OpdsClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OpdsClient")
            .field("server_url", &self.server_url)
            .field("username", &self.username)
            .finish_non_exhaustive()
    }
}

/// The scheme and authority of `server_url`: the origin `KOSync`'s endpoints
/// hang off, without any catalog path.
fn origin_of(server_url: &str) -> String {
    let Some((scheme, rest)) = server_url.split_once("://") else {
        return server_url.to_owned();
    };
    let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    format!(
        "{}://{}",
        scheme.to_ascii_lowercase(),
        &rest[..authority_end]
    )
}

/// The [`OpdsError`] a ureq failure reports: the answered status when the
/// server replied, the request failure otherwise.
fn transfer_error(error: &ureq::Error) -> OpdsError {
    match error {
        ureq::Error::StatusCode(401) => OpdsError::Unauthorized,
        ureq::Error::StatusCode(403) => OpdsError::Forbidden,
        ureq::Error::StatusCode(404) => OpdsError::NotFound,
        ureq::Error::StatusCode(503) => OpdsError::ServiceUnavailable,
        ureq::Error::StatusCode(status) => OpdsError::Http {
            detail: format!("the server answered HTTP {status}"),
        },
        // ureq's `BadUri` text is the whole request URI, so the kind alone is
        // reported: a feed URL carries server-issued tokens in its query.
        ureq::Error::BadUri(_) => OpdsError::Http {
            detail: "the request URL is not valid".to_owned(),
        },
        other => OpdsError::Http {
            detail: other.to_string(),
        },
    }
}
