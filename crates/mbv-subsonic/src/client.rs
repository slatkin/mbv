//! The bounded Subsonic client (design D5): one request per protocol call, over
//! `mbv-net`'s native-TLS agent, with the Service's time and body bounds.
//!
//! Every call is bounded twice. The agent carries a connect and a global
//! timeout, and [`mbv_net::bounded::run_with_hard_bound_or_error`] stops the
//! wait even when a callee hangs past its own knobs. Every body the client
//! reads is capped at [`SubsonicClient::MAX_BODY_BYTES`], so a huge or endless
//! response fails instead of growing the heap.
//!
//! The credential reaches the wire only as the token and its salt
//! ([`crate::auth`]); the [`fmt::Debug`] rendering redacts it.

use std::fmt;
use std::time::Duration;

use mbv_config::SubsonicSetup;

use crate::auth::SubsonicAuth;
use crate::dto::{
    DirectoryChild, IndexChild, MusicFolder, Response, SearchResult2, parse_response,
};

use crate::error::SubsonicError;
use crate::url::{call_url, cover_art_url};

/// The oldest Subsonic API version this build reads. `ping` refuses an older
/// one, so an unsupported server fails at validation and no later request
/// depends on a tag it may not send.
pub const MINIMUM_API_VERSION: &str = "1.13.0";

/// The arguments of one `search2`: the text to match, the Music folder to
/// search in, and the most hits of each kind to answer with.
struct Search2Request {
    /// The text every hit must match.
    query: String,
    /// The Music folder to search in, or none for the whole library.
    music_folder_id: Option<String>,
    /// The most artist folders to answer with.
    artist_count: u32,
    /// The most album folders to answer with.
    album_count: u32,
    /// The most tracks to answer with.
    song_count: u32,
}

/// The client of one Subsonic server, authenticated with one account.
#[derive(Clone)]
pub struct SubsonicClient {
    /// The base URL, with no trailing slash.
    server_url: String,
    /// The account every request names as `u`.
    username: String,
    /// The Service credential. It is never placed in a log line or a record:
    /// each request sends its token and salt ([`SubsonicAuth`]).
    auth: SubsonicAuth,
    agent: ureq::Agent,
}

impl fmt::Debug for SubsonicClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SubsonicClient")
            .field("server_url", &self.server_url)
            .field("username", &self.username)
            .field("auth", &self.auth)
            .finish_non_exhaustive()
    }
}

impl SubsonicClient {
    /// The bound of `ping`, `scrobble`, and setup validation: 5 seconds, as
    /// Audiobookshelf's requests have.
    pub const REQUEST_HARD_BOUND: Duration = Duration::from_secs(5);

    /// The bound of `getIndexes` and `getMusicDirectory`: 30 seconds, because a
    /// flat library root can list thousands of folders.
    pub const LISTING_HARD_BOUND: Duration = Duration::from_secs(30);

    /// The most a response body may hold: 32 MiB. A listing of a large library
    /// is well inside it, and a runaway response fails instead of filling the
    /// heap.
    pub const MAX_BODY_BYTES: u64 = 32 * 1024 * 1024;

    /// The client of `server_url`, authenticating as `username` with `auth`.
    ///
    /// An empty server URL, username, or credential is a caller failure, not a
    /// server one, so it is reported as [`SubsonicError::Malformed`]: no
    /// request is sent and no other variant would describe it.
    pub fn new(
        server_url: impl AsRef<str>,
        username: impl AsRef<str>,
        auth: &SubsonicAuth,
    ) -> Result<Self, SubsonicError> {
        let server_url = mbv_config::normalize_server_url(server_url.as_ref());
        let username = username.as_ref().trim().to_string();
        let auth = auth.clone();
        if server_url.is_empty() {
            return Err(blank("the Subsonic server URL"));
        }
        if username.is_empty() {
            return Err(blank("the Subsonic username"));
        }
        if auth.is_blank() {
            return Err(blank("the Subsonic credential"));
        }
        let agent = mbv_net::native_tls_agent(
            mbv_net::HttpService::Subsonic,
            Some(Self::REQUEST_HARD_BOUND),
            Some(Self::LISTING_HARD_BOUND),
        );
        Ok(Self {
            server_url,
            username,
            auth,
            agent,
        })
    }

    /// Install an in-memory mock transport (see `mbv_net::mock_http`).
    #[must_use]
    pub fn with_test_agent(mut self, agent: ureq::Agent) -> Self {
        self.agent = agent;
        self
    }

    /// The base URL this client sends to, with no trailing slash.
    #[must_use]
    pub fn server_url(&self) -> &str {
        &self.server_url
    }

    /// The account this client authenticates as.
    #[must_use]
    pub fn username(&self) -> &str {
        &self.username
    }

    /// A `ping` in 5 seconds: the API version the server reports, checked
    /// against [`MINIMUM_API_VERSION`]. An older or unreadable version is
    /// [`SubsonicError::UnsupportedVersion`].
    pub fn ping(&self) -> Result<String, SubsonicError> {
        self.bounded(Self::REQUEST_HARD_BOUND, (), Self::ping_raw)
    }

    /// A `ping` bounded by `hard_bound`, as the setup form's validation is: the
    /// setup this server and account would take, once the version floor passes.
    /// Nothing is stored here.
    pub fn validate_setup_bounded(
        &self,
        hard_bound: Duration,
    ) -> Result<SubsonicSetup, SubsonicError> {
        self.bounded(hard_bound, (), Self::ping_raw)?;
        Ok(SubsonicSetup::new(&self.server_url, &self.username))
    }

    /// `getMusicFolders`: the server's Music folders, one per library.
    pub fn music_folders(&self) -> Result<Vec<MusicFolder>, SubsonicError> {
        self.bounded(Self::LISTING_HARD_BOUND, (), Self::music_folders_raw)
    }

    /// `getIndexes` for one Music folder: the root folders, flattened over the
    /// index sections in the order the server sends them.
    pub fn root_children(&self, folder_id: &str) -> Result<Vec<IndexChild>, SubsonicError> {
        let folder_id = folder_id.to_string();
        self.bounded(Self::LISTING_HARD_BOUND, folder_id, Self::root_children_raw)
    }

    /// `getMusicDirectory` for one folder: its children, folders and tracks
    /// alike. The folder's own id is the one the caller asked for.
    pub fn directory(&self, id: &str) -> Result<Vec<DirectoryChild>, SubsonicError> {
        let id = id.to_string();
        self.bounded(Self::LISTING_HARD_BOUND, id, Self::directory_raw)
    }

    /// `getMusicDirectory` for one folder, read only for the folder that holds
    /// it, in 5 seconds: the parent a search hit walks up from.
    pub fn directory_parent(&self, id: &str) -> Result<Option<String>, SubsonicError> {
        let id = id.to_string();
        self.bounded(Self::REQUEST_HARD_BOUND, id, Self::directory_parent_raw)
    }

    /// `getAlbum` for one folder in 5 seconds: the album artist its tags name,
    /// as the full `displayArtist` credit when it names one and the `artist` tag
    /// otherwise, or none when neither names one (see
    /// [`crate::Album::album_artist`]).
    ///
    /// gonic files a folder and its tags under one id, so a folder id is the id
    /// this read takes. A server that does not know the id fails the call, which
    /// leaves the album to the caller's fallback.
    pub fn album_artist(&self, id: &str) -> Result<Option<String>, SubsonicError> {
        let id = id.to_string();
        self.bounded(Self::REQUEST_HARD_BOUND, id, Self::album_artist_raw)
    }

    /// `search2` in 5 seconds: the artist folders, album folders, and tracks one
    /// query matched, over the whole library or inside `music_folder_id`'s
    /// folder. The folder view answers with the ids [`Self::directory`] takes;
    /// `search3` would answer with the ID3 ids mbv does not list a directory by,
    /// so it is never called.
    pub fn search2(
        &self,
        query: &str,
        music_folder_id: Option<&str>,
        artist_count: u32,
        album_count: u32,
        song_count: u32,
    ) -> Result<SearchResult2, SubsonicError> {
        let request = Search2Request {
            query: query.to_string(),
            music_folder_id: music_folder_id.map(str::to_string),
            artist_count,
            album_count,
            song_count,
        };
        self.bounded(Self::REQUEST_HARD_BOUND, request, Self::search2_raw)
    }

    /// `getCoverArt` for one cover id, at `size` pixels: the image bytes.
    pub fn cover_art(&self, id: &str, size: u32) -> Result<Vec<u8>, SubsonicError> {
        self.bounded(
            Self::REQUEST_HARD_BOUND,
            (id.to_string(), size),
            Self::cover_art_raw,
        )
    }

    /// `scrobble` one track. `submission` false reports that the track started
    /// (now-playing); true reports that the user played it.
    pub fn scrobble(&self, id: &str, submission: bool) -> Result<(), SubsonicError> {
        self.bounded(
            Self::REQUEST_HARD_BOUND,
            (id.to_string(), submission),
            Self::scrobble_raw,
        )
    }

    fn ping_raw(&self, (): ()) -> Result<String, SubsonicError> {
        let response = self.call("ping", &[])?;
        let version = response
            .version
            .ok_or_else(|| missing("ping answered no version"))?;
        if version_at_least(&version, MINIMUM_API_VERSION) {
            Ok(version)
        } else {
            Err(SubsonicError::UnsupportedVersion { version })
        }
    }

    fn music_folders_raw(&self, (): ()) -> Result<Vec<MusicFolder>, SubsonicError> {
        let response = self.call("getMusicFolders", &[])?;
        let folders = response
            .music_folders
            .ok_or_else(|| missing("getMusicFolders answered no musicFolders"))?;
        Ok(folders.music_folder)
    }

    fn root_children_raw(&self, folder_id: String) -> Result<Vec<IndexChild>, SubsonicError> {
        let extra = [("musicFolderId", folder_id)];
        let response = self.call("getIndexes", &extra)?;
        let indexes = response
            .indexes
            .ok_or_else(|| missing("getIndexes answered no indexes"))?;
        Ok(indexes
            .index
            .into_iter()
            .flat_map(|section| section.artist)
            .filter(|entry| !crate::music::is_hidden_folder_name(entry.name.as_deref()))
            .collect())
    }

    fn directory_raw(&self, id: String) -> Result<Vec<DirectoryChild>, SubsonicError> {
        let extra = [("id", id)];
        let response = self.call("getMusicDirectory", &extra)?;
        let directory = response
            .directory
            .ok_or_else(|| missing("getMusicDirectory answered no directory"))?;
        Ok(directory.child)
    }

    fn directory_parent_raw(&self, id: String) -> Result<Option<String>, SubsonicError> {
        let extra = [("id", id)];
        let response = self.call("getMusicDirectory", &extra)?;
        let directory = response
            .directory
            .ok_or_else(|| missing("getMusicDirectory answered no directory"))?;
        Ok(directory.parent)
    }

    fn album_artist_raw(&self, id: String) -> Result<Option<String>, SubsonicError> {
        let extra = [("id", id)];
        let response = self.call("getAlbum", &extra)?;
        let album = response
            .album
            .ok_or_else(|| missing("getAlbum answered no album"))?;
        Ok(album.album_artist().map(str::to_owned))
    }

    fn search2_raw(&self, request: Search2Request) -> Result<SearchResult2, SubsonicError> {
        let mut extra = vec![
            ("query", request.query),
            ("artistCount", request.artist_count.to_string()),
            ("albumCount", request.album_count.to_string()),
            ("songCount", request.song_count.to_string()),
        ];
        if let Some(folder_id) = request.music_folder_id {
            extra.push(("musicFolderId", folder_id));
        }
        let response = self.call("search2", &extra)?;
        // A query that matched nothing sends no payload at all or an empty one;
        // both are no matches, not a malformed answer.
        Ok(response.search_result2.unwrap_or_default())
    }

    fn cover_art_raw(&self, (id, size): (String, u32)) -> Result<Vec<u8>, SubsonicError> {
        let url = cover_art_url(&self.server_url, &self.username, &self.auth, &id, size);
        self.get_bytes(&url)
    }

    fn scrobble_raw(&self, (id, submission): (String, bool)) -> Result<(), SubsonicError> {
        let extra = [("id", id), ("submission", submission.to_string())];
        self.call("scrobble", &extra).map(|_response| ())
    }

    /// One call of `method` that answers with the response envelope, with
    /// `extra` as its own query pairs.
    fn call(
        &self,
        method: &str,
        extra: &[(&'static str, String)],
    ) -> Result<Response, SubsonicError> {
        let url = call_url(&self.server_url, method, &self.username, &self.auth, extra);
        parse_response(&self.get_bytes(&url)?)
    }

    /// The body of one GET, read with the body cap. The URL holds the token and
    /// its salt, never the password.
    fn get_bytes(&self, url: &str) -> Result<Vec<u8>, SubsonicError> {
        let mut response = self.agent.get(url).call().map_err(|error| {
            // ureq's `BadUri` text is the whole request URI, query included, so a
            // path-only server URL would log the token and salt. The kind alone
            // is logged, as the mbv-net middleware does.
            if let ureq::Error::BadUri(_) = &error {
                tracing::debug!(
                    name: "subsonic.request.failed",
                    target: "subsonic",
                    error = "bad uri",
                    "request failed"
                );
            } else {
                tracing::debug!(
                    name: "subsonic.request.failed",
                    target: "subsonic",
                    error = %error,
                    "request failed"
                );
            }
            match &error {
                ureq::Error::StatusCode(401 | 403) => SubsonicError::CredentialRejected,
                _ => SubsonicError::Unreachable,
            }
        })?;
        response
            .body_mut()
            .with_config()
            .limit(Self::MAX_BODY_BYTES)
            .read_to_vec()
            .map_err(|error| {
                tracing::debug!(
                    name: "subsonic.response.unreadable",
                    target: "subsonic",
                    error = %error,
                    "response body unreadable"
                );
                match error {
                    ureq::Error::BodyExceedsLimit(limit) => SubsonicError::Malformed {
                        detail: format!("the response body is larger than {limit} bytes"),
                    },
                    _ => SubsonicError::Unreachable,
                }
            })
    }

    /// Runs `call` with the owned `argument` on a worker thread and stops
    /// waiting at `bound`. Over the bound the request fails
    /// [`SubsonicError::Unreachable`]; the worker is abandoned, because a
    /// thread cannot be stopped.
    fn bounded<T, A, F>(&self, bound: Duration, argument: A, call: F) -> Result<T, SubsonicError>
    where
        T: Send + 'static,
        A: Send + 'static,
        F: FnOnce(&Self, A) -> Result<T, SubsonicError> + Send + 'static,
    {
        let client = self.clone();
        mbv_net::bounded::run_with_hard_bound_or_error(
            move || call(&client, argument),
            || SubsonicError::Unreachable,
            bound,
        )
    }
}

/// The failure of a request that named no value to send.
fn blank(what: &str) -> SubsonicError {
    SubsonicError::Malformed {
        detail: format!("{what} is empty"),
    }
}

/// The failure of a response that leaves out the payload its call answers with.
fn missing(what: &str) -> SubsonicError {
    SubsonicError::Malformed {
        detail: what.to_string(),
    }
}

/// Whether `version` is `floor` or newer. A version this build cannot read
/// counts as too old: support cannot be confirmed.
fn version_at_least(version: &str, floor: &str) -> bool {
    match (parse_version(version), parse_version(floor)) {
        (Some(version), Some(floor)) => version >= floor,
        _ => false,
    }
}

/// `major.minor.patch` as numbers. A missing patch counts as 0, and a later
/// part is ignored.
fn parse_version(version: &str) -> Option<(u32, u32, u32)> {
    let mut parts = version.trim().split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = match parts.next() {
        Some(patch) => patch.parse().ok()?,
        None => 0,
    };
    Some((major, minor, patch))
}
