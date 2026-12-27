//! The synchronous OPDS HTTP client: root-feed validation, feed fetching,
//! cover bytes, and streaming book download.
//!
//! Every request to the configured server's origin carries the configured
//! username and password as RFC 7617 HTTP Basic authentication. The password
//! travels only in that header: it is never part of a URL and never logged.
//! A href that names another origin is still fetched, without the credentials:
//! a catalog decides where its links point, and the password belongs to the
//! server the user configured.
//!
//! A redirect is followed here, not by ureq: ureq drops that header on every
//! redirect it follows, and keeps it across a port change when told to keep it
//! on the same host. Each hop is sent again from here, and
//! [`OpdsClient::authorization_for`] decides again whether it carries the
//! credential, so a server behind a reverse proxy that answers `/opds` with a
//! redirect to `/opds/` keeps the login, while a hop off the configured
//! origin, to another port, or down from `https` to `http` is followed without
//! it.

use std::fmt;
use std::fs::File;
use std::io;
use std::path::Path;
use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;

use crate::feed::HrefBase;
use crate::{OpdsError, OpdsFeed, parse_feed};

#[cfg(test)]
mod tests;

/// The path an OPDS server answers its root catalog feed at.
const ROOT_FEED_PATH: &str = "/opds";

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
    /// The origin the credentials may travel to, or `None` when `server_url`
    /// names none: no request then carries them.
    credentials_origin: Option<Origin>,
    username: String,
    password: String,
    agent: ureq::Agent,
}

impl OpdsClient {
    /// The most a connect may take: 5 seconds, the bound every other Service
    /// in this workspace sets.
    pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);

    /// The most one feed, cover, or `KOSync` request may take end to end, body
    /// included: 30 seconds, Subsonic's listing bound. It is the request's
    /// whole budget, its redirects included, not a limit each hop takes again
    /// ([`OpdsClient::follow`]). A book download sets no such total; see
    /// [`OpdsClient::download_book`].
    pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

    /// The most redirects one request follows before it fails: enough for a
    /// proxy that moves a catalog path once or twice, and no loop.
    pub const MAX_REDIRECTS: usize = 5;

    /// A client for one OPDS server. No request is sent until a method is
    /// called.
    #[must_use]
    pub fn new(server_url: &str, username: &str, password: &str) -> Self {
        let server_url = server_url.trim().trim_end_matches('/').to_owned();
        Self {
            credentials_origin: Origin::parse(&server_url),
            origin: origin_of(&server_url),
            server_url,
            username: username.to_owned(),
            password: password.to_owned(),
            agent: mbv_net::native_tls_agent(
                mbv_net::HttpService::Opds,
                Some(Self::CONNECT_TIMEOUT),
                Some(Self::REQUEST_TIMEOUT),
            ),
        }
    }

    /// Replaces the HTTP agent, so a test drives the client over an in-memory
    /// transport.
    #[must_use]
    pub fn with_test_agent(mut self, agent: ureq::Agent) -> Self {
        self.agent = agent;
        self
    }

    /// The absolute URL of the root catalog feed [`Self::fetch_root_feed`] asks.
    ///
    /// It is the configured server URL followed by `/opds`, or the configured
    /// URL itself when it already ends with `/opds`.
    #[must_use]
    pub fn root_url(&self) -> String {
        if self.server_url.ends_with(ROOT_FEED_PATH) {
            self.server_url.clone()
        } else {
            format!("{}{ROOT_FEED_PATH}", self.server_url)
        }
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
        self.fetch_feed(&self.root_url())
    }

    /// One catalog feed at `url`, with every href it carries resolved against
    /// that URL, or the one a redirect moved it to.
    ///
    /// # Errors
    ///
    /// Returns the classified transport, authentication, or parse failure.
    pub fn fetch_feed(&self, url: &str) -> Result<OpdsFeed, OpdsError> {
        let (body, url) = self.get_text(url)?;
        parse_feed(&body, &url)
    }

    /// The bytes of one cover image.
    ///
    /// # Errors
    ///
    /// Returns the classified transport or authentication failure, and
    /// [`OpdsError::Http`] when the body cannot be read.
    pub fn fetch_cover(&self, url: &str) -> Result<Vec<u8>, OpdsError> {
        let (mut response, _answered) = self.get(url)?;
        response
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
    /// This request carries no total time budget, unlike every other one: a
    /// book may be hundreds of megabytes over a slow link, and a total limit
    /// would cut it off mid-download. What bounds it instead is the agent's
    /// connect timeout, a bounded wait for the response headers, and a bounded
    /// gap between reads of the body, so a server that accepts a connection and
    /// then goes quiet still fails the download.
    ///
    /// # Errors
    ///
    /// Returns the classified transport or authentication failure, and
    /// [`OpdsError::Io`] when `dest` cannot be written.
    pub fn download_book(&self, url: &str, dest: &Path) -> Result<(), OpdsError> {
        let (mut response, _answered) =
            Self::follow(url, RedirectPolicy::Read, None, |url, left| {
                self.get_request(url)
                    .config()
                    .timeout_global(left)
                    .timeout_per_call(None)
                    .timeout_recv_body(None)
                    .timeout_recv_response(Some(Self::REQUEST_TIMEOUT))
                    .timeout_per_read(Some(Self::REQUEST_TIMEOUT))
                    .max_redirects(0)
                    .build()
                    .call()
                    .map_err(|error| transfer_error(&error))
            })?;
        let mut reader = response.body_mut().as_reader();
        let mut file = File::create(dest)?;
        io::copy(&mut reader, &mut file)?;
        Ok(())
    }

    /// The body of one GET, as text, and the URL that answered it.
    pub(crate) fn get_text(&self, url: &str) -> Result<(String, String), OpdsError> {
        let (mut response, answered) = self.get(url)?;
        let body = response
            .body_mut()
            .read_to_string()
            .map_err(|error| OpdsError::Http {
                detail: format!("the response body could not be read: {error}"),
            })?;
        Ok((body, answered))
    }

    /// The scheme and authority of the configured server URL: the origin
    /// `KOSync`'s endpoints hang off.
    pub(crate) fn origin(&self) -> &str {
        &self.origin
    }

    /// One GET to `url`, carrying this client's credentials when `url` is on
    /// the configured server's origin, and the URL that answered it.
    pub(crate) fn get(
        &self,
        url: &str,
    ) -> Result<(ureq::http::Response<ureq::Body>, String), OpdsError> {
        Self::follow(
            url,
            RedirectPolicy::Read,
            Some(Self::REQUEST_TIMEOUT),
            |url, left| {
                self.get_request(url)
                    .config()
                    .timeout_global(left)
                    .max_redirects(0)
                    .build()
                    .call()
                    .map_err(|error| transfer_error(&error))
            },
        )
    }

    /// The GET request `get` sends: `url`, with this client's credentials
    /// whenever they may travel there.
    fn get_request(&self, url: &str) -> ureq::RequestBuilder<ureq::typestate::WithoutBody> {
        let request = self.agent.get(url);
        match self.authorization_for(url) {
            Some(credentials) => request.header("Authorization", &credentials),
            None => request,
        }
    }

    /// One PUT carrying this client's credentials and the JSON `body`. The
    /// answered body is of no use to the caller, and a redirect is followed
    /// only when it keeps the method and the body.
    pub(crate) fn put_json(&self, url: &str, body: &str) -> Result<(), OpdsError> {
        Self::follow(
            url,
            RedirectPolicy::Write,
            Some(Self::REQUEST_TIMEOUT),
            |url, left| {
                let request = self.agent.put(url);
                let request = match self.authorization_for(url) {
                    Some(credentials) => request.header("Authorization", &credentials),
                    None => request,
                };
                request
                    .header("Content-Type", "application/json")
                    .config()
                    .timeout_global(left)
                    .max_redirects(0)
                    .build()
                    .send(body)
                    .map_err(|error| transfer_error(&error))
            },
        )?;
        Ok(())
    }

    /// One request to `url`, following its redirects here rather than in ureq,
    /// and the URL that answered it: a feed's hrefs resolve against the URL it
    /// came from, which a redirect may have moved.
    ///
    /// ureq drops the `Authorization` header on every redirect it follows, and
    /// its same-host rule ignores the port and allows a scheme downgrade.
    /// Sending each hop from here lets [`OpdsClient::authorization_for`] answer
    /// the same question per hop for a feed, a cover, a download, and a
    /// `KOSync` call alike.
    ///
    /// `budget` is the one time the whole request may take, its hops included:
    /// each hop is dispatched with the time that is left, so a chain of
    /// redirects cannot spend the limit again per hop. A download passes
    /// `None`, which is the one request with no total limit.
    fn follow(
        url: &str,
        policy: RedirectPolicy,
        budget: Option<Duration>,
        hop: impl Fn(&str, Option<Duration>) -> Result<ureq::http::Response<ureq::Body>, OpdsError>,
    ) -> Result<(ureq::http::Response<ureq::Body>, String), OpdsError> {
        let deadline = budget.map(|budget| Instant::now() + budget);
        let mut url = url.to_owned();
        for _ in 0..=Self::MAX_REDIRECTS {
            let response = hop(&url, time_left(deadline, budget)?)?;
            match redirect_of(response.status()) {
                // A redirect this client cannot follow — 300, 304, 305, and the
                // rest — answered the request with a body of its own, which is
                // a page, not the feed or the book that was asked for: the
                // request failed instead of publishing it.
                None if response.status().is_redirection() => {
                    return Err(OpdsError::Http {
                        detail: format!(
                            "the server answered with HTTP {} instead of the requested resource",
                            response.status().as_u16()
                        ),
                    });
                }
                None => return Ok((response, url)),
                Some(Redirect::Kept) => url = location_url(&response, &url)?,
                Some(Redirect::Dropped) if policy == RedirectPolicy::Read => {
                    url = location_url(&response, &url)?;
                }
                // A write answered this way would arrive as a GET, without its
                // body: the write is reported as failed instead of dropped.
                Some(Redirect::Dropped) => {
                    return Err(OpdsError::Http {
                        detail: "the server answered the write with a redirect that drops it"
                            .to_owned(),
                    });
                }
            }
        }
        Err(OpdsError::Http {
            detail: format!(
                "the server redirected more than {} times",
                Self::MAX_REDIRECTS
            ),
        })
    }

    /// The `Authorization` header value a request to `url` carries, or `None`
    /// when `url` is not on the configured server's origin.
    ///
    /// A feed href may name any host, and the price of trusting one is the
    /// user's password, so the credentials follow the configured URL's scheme,
    /// host, and effective port and nothing else. A redirect carries them no
    /// further: [`OpdsClient::follow`] asks this again for every hop it sends.
    fn authorization_for(&self, url: &str) -> Option<String> {
        let origin = self.credentials_origin.as_ref()?;
        origin.matches(url).then(|| self.authorization())
    }

    /// The `Authorization` header value of a request on the configured origin:
    /// RFC 7617 Basic, the credentials base64-encoded.
    fn authorization(&self) -> String {
        let credentials = format!("{}:{}", self.username, self.password);
        format!("Basic {}", STANDARD.encode(credentials))
    }
}

/// What a redirect asks of the request that got it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Redirect {
    /// 307 and 308: the method and its body are sent again as they were.
    Kept,
    /// 301, 302, and 303: the method is dropped, and the client asks again as
    /// a GET, without a body.
    Dropped,
}

/// How one request treats the redirects it meets.
#[derive(Clone, Copy, PartialEq, Eq)]
enum RedirectPolicy {
    /// A read stays a GET, so every redirect is followed.
    Read,
    /// A write keeps its method and its body, so only a 307 or 308 is followed.
    Write,
}

/// The redirect `status` asks for, or `None` when it answers the request.
fn redirect_of(status: ureq::http::StatusCode) -> Option<Redirect> {
    match status.as_u16() {
        301..=303 => Some(Redirect::Dropped),
        307 | 308 => Some(Redirect::Kept),
        _ => None,
    }
}

/// The time `deadline` leaves, or `None` while the request has no total limit:
/// the value each hop of one request is bounded by. A request whose budget is
/// spent fails here, so the hop after it is never sent.
fn time_left(
    deadline: Option<Instant>,
    budget: Option<Duration>,
) -> Result<Option<Duration>, OpdsError> {
    let Some(deadline) = deadline else {
        return Ok(None);
    };
    let left = deadline.saturating_duration_since(Instant::now());
    if left.is_zero() {
        return Err(OpdsError::Http {
            detail: format!(
                "the request took longer than {} s",
                budget.unwrap_or_default().as_secs()
            ),
        });
    }
    Ok(Some(left))
}

/// The URL a response's `Location` names, resolved against the URL that
/// answered it the way RFC 3986 resolves a reference: absolute, `//host`, or a
/// path alike.
fn location_url(
    response: &ureq::http::Response<ureq::Body>,
    answered: &str,
) -> Result<String, OpdsError> {
    let location = response
        .headers()
        .get(ureq::http::header::LOCATION)
        .and_then(|value| value.to_str().ok())
        .ok_or_else(|| OpdsError::Http {
            detail: "the server redirected without a location".to_owned(),
        })?;
    Ok(HrefBase::parse(answered)?.resolve(location))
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

/// The scheme, host, and effective port a URL names: the one origin a Basic
/// credential may travel to.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Origin {
    scheme: String,
    host: String,
    port: u16,
}

impl Origin {
    /// The origin `url` names, or `None` when it is not an absolute `http` or
    /// `https` URL.
    ///
    /// The scheme and the host compare without case, an explicit default port
    /// is no port, and any userinfo is ignored: `https://catalog@evil.example/`
    /// is `evil.example`, not `catalog`.
    fn parse(url: &str) -> Option<Self> {
        let uri: ureq::http::Uri = url.trim().parse().ok()?;
        let scheme = uri.scheme_str()?.to_ascii_lowercase();
        let default_port = match scheme.as_str() {
            "http" => 80,
            "https" => 443,
            _ => return None,
        };
        Some(Self {
            host: uri.host()?.to_ascii_lowercase(),
            port: uri.port_u16().unwrap_or(default_port),
            scheme,
        })
    }

    /// Whether `url` names this origin.
    fn matches(&self, url: &str) -> bool {
        Self::parse(url).is_some_and(|resolved| resolved == *self)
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
