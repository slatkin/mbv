//! The share listener: the HTTP server of one local address that answers the
//! bytes of the Owner's shared tracks (design D7).
//!
//! A token is a secret: it is the only key a listener answers, so nothing here
//! prints one, and no message names a token, a share URL, or the path of a
//! request. A request never builds a path either: it names a token, and the
//! registry's map turns that into the file the Owner shared.

use std::collections::HashMap;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::net::{IpAddr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;

use mbv_filesystem::audio_content_type;
use tiny_http::{Header, Method, Request, Response, ResponseBox, Server, StatusCode};

/// The tokens the Owner minted, and the canonical file each one names.
///
/// The registry mints on the Owner's loop while every answer thread reads, so
/// the map sits behind one short lock. A clone is an `Arc` clone: that is how
/// each listener and each answer thread gets the map without owning it.
pub(super) struct Tokens {
    /// The file each token answers, keyed by the token itself.
    shared: Arc<Mutex<HashMap<String, PathBuf>>>,
}

impl Clone for Tokens {
    fn clone(&self) -> Self {
        Self {
            shared: Arc::clone(&self.shared),
        }
    }
}

impl Tokens {
    /// No token yet, so no file is served before the first share.
    pub(super) fn empty() -> Self {
        Self {
            shared: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    /// `token` answers the bytes of `path` from now on.
    pub(super) fn add(&self, token: String, path: PathBuf) {
        self.lock().insert(token, path);
    }

    /// The file `token` names, `None` for a token this registry never minted.
    pub(super) fn path_of(&self, token: &str) -> Option<PathBuf> {
        self.lock().get(token).cloned()
    }

    /// The map, with a guard held only across one entry. An answer thread that
    /// panicked leaves every entry intact, so a poisoned lock still serves them.
    fn lock(&self) -> MutexGuard<'_, HashMap<String, PathBuf>> {
        self.shared.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// One share listener: a `tiny_http` server bound on one local address at the
/// port the system picked, whose own thread only receives (design D7).
pub(super) struct ShareListener {
    /// The address and port that this listener's share URLs name.
    addr: SocketAddr,
}

impl ShareListener {
    /// Bind a listener on `addr` at a port the system picks, answering `tokens`
    /// from its own thread. Nothing is bound before this call.
    pub(super) fn bind(addr: IpAddr, tokens: Tokens) -> io::Result<Self> {
        let server = Arc::new(Server::http(SocketAddr::new(addr, 0)).map_err(io::Error::other)?);
        let bound = server
            .server_addr()
            .to_ip()
            .expect("a listener bound on an IP address should report an IP address");
        let receiving = Arc::clone(&server);
        thread::spawn(move || receive(&receiving, &tokens));
        Ok(Self { addr: bound })
    }

    /// The address and port that this listener's share URLs name.
    pub(super) fn addr(&self) -> SocketAddr {
        self.addr
    }
}

/// Receive requests and hand each one to its own detached thread. A body
/// written here would hold the listener while one player is paused or slow, and
/// `FFmpeg` opens the connection of a seek before it closes the old one, so such
/// a seek would hang (design D7).
fn receive(server: &Server, tokens: &Tokens) {
    while let Ok(request) = server.recv() {
        let tokens = tokens.clone();
        thread::spawn(move || answer(request, &tokens));
    }
}

/// Answer one request off the listener thread: a token's file for a `GET` or
/// `HEAD` of `/fs/<32 hex>`, and 404 for every other method and path
/// (design D7).
fn answer(request: Request, tokens: &Tokens) {
    let response = answer_of(&request, tokens);
    // A peer that closed its socket first leaves nothing to send, and no part of
    // the Owner waits on an answer thread, so the write's outcome ends here.
    drop(request.respond(response));
}

/// The response a request asks for: a shared file's bytes, or 404.
fn answer_of(request: &Request, tokens: &Tokens) -> ResponseBox {
    match served(request, tokens) {
        Some(served) => served.answer(),
        None => Response::empty(StatusCode(404)).boxed(),
    }
}

/// The shared file a request names, `None` when it names no token of this
/// registry, another method, or a file that no longer opens (design D7).
fn served(request: &Request, tokens: &Tokens) -> Option<Served> {
    if !matches!(request.method(), Method::Get | Method::Head) {
        return None;
    }
    let path = tokens.path_of(token_of(request.url())?)?;
    let file = File::open(&path).ok()?;
    let length = file.metadata().ok()?.len();
    let wanted = wanted(range_header(request), length);
    Some(Served {
        file,
        path,
        length,
        wanted,
    })
}

/// A request that names a shared file: the file, where it sits, how long it is,
/// and the bytes the request asks for.
struct Served {
    /// The file opened for this request, so a file removed after its share
    /// answers not found (design D7).
    file: File,
    /// The file's canonical path, the key its content type comes from.
    path: PathBuf,
    /// The file's length in bytes.
    length: u64,
    /// What the request asks for out of the file.
    wanted: Wanted,
}

impl Served {
    /// The file's bytes, the one range the request asks for, or 416 for a range
    /// that starts past its end (design D7).
    fn answer(mut self) -> ResponseBox {
        let content_type = header(
            "Content-Type",
            audio_content_type(&extension_of(&self.path)),
        );
        let accept_ranges = header("Accept-Ranges", "bytes");
        let (status, start, count) = match self.wanted {
            Wanted::Whole => (StatusCode(200), 0, self.length),
            Wanted::Range { first, last } => (StatusCode(206), first, last - first + 1),
            Wanted::Unsatisfiable => {
                let range = format!("bytes */{}", self.length);
                return Response::empty(StatusCode(416))
                    .with_header(header("Content-Range", &range))
                    .boxed();
            }
        };
        if self.file.seek(SeekFrom::Start(start)).is_err() {
            return Response::empty(StatusCode(404)).boxed();
        }
        let mut headers = vec![content_type, accept_ranges];
        if let Wanted::Range { first, last } = self.wanted {
            let range = format!("bytes {first}-{last}/{}", self.length);
            headers.push(header("Content-Range", &range));
        }
        Response::new(
            status,
            headers,
            self.file.take(count),
            content_length(count),
            None,
        )
        .with_chunked_threshold(usize::MAX)
        .boxed()
    }
}

/// What a request asks for out of a file (design D7).
#[derive(Debug, Clone, Copy)]
enum Wanted {
    /// The whole file: no `Range` header, one this listener does not read, or
    /// more than one range.
    Whole,
    /// The one range the header names, both ends inside the file.
    Range {
        /// The first byte the request wants.
        first: u64,
        /// The last byte the request wants.
        last: u64,
    },
    /// A range that starts at or past the end of the file.
    Unsatisfiable,
}

/// What a `Range` header asks for out of `length` bytes (design D7).
///
/// Only a single `bytes=` range is read. No header, one this listener does not
/// read, and more than one range all ask for the whole file.
fn wanted(range: Option<&str>, length: u64) -> Wanted {
    let Some(value) = range.and_then(|value| value.strip_prefix("bytes=")) else {
        return Wanted::Whole;
    };
    let Some((first, last)) = value.split_once('-') else {
        return Wanted::Whole;
    };
    if first.is_empty() {
        return suffix_wanted(last, length);
    }
    let Ok(first) = first.trim().parse::<u64>() else {
        return Wanted::Whole;
    };
    if first >= length {
        return Wanted::Unsatisfiable;
    }
    let last = match last.trim() {
        "" => length - 1,
        text => match text.parse::<u64>() {
            Ok(last) => last.min(length - 1),
            Err(_error) => return Wanted::Whole,
        },
    };
    if last < first {
        return Wanted::Whole;
    }
    Wanted::Range { first, last }
}

/// The last `count` bytes of a file, the `-count` form of a `Range` header.
fn suffix_wanted(count: &str, length: u64) -> Wanted {
    let Ok(count) = count.trim().parse::<u64>() else {
        return Wanted::Whole;
    };
    if count == 0 || length == 0 {
        return Wanted::Unsatisfiable;
    }
    let count = count.min(length);
    Wanted::Range {
        first: length - count,
        last: length - 1,
    }
}

/// The value of the request's `Range` header, when it has one.
fn range_header(request: &Request) -> Option<&str> {
    request
        .headers()
        .iter()
        .find(|header| header.field.equiv("Range"))
        .map(|header| header.value.as_str())
}

/// The token a request path names: `/fs/` and 32 hex characters, and no other
/// path (design D7).
fn token_of(url: &str) -> Option<&str> {
    let token = url.strip_prefix("/fs/")?;
    let is_token = token.len() == 32 && token.bytes().all(|byte| byte.is_ascii_hexdigit());
    is_token.then_some(token)
}

/// The lower-case extension of `path`, the key [`audio_content_type`] takes.
fn extension_of(path: &Path) -> String {
    path.extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default()
}

/// `count` as the byte count `tiny_http` writes a `Content-Length` from, which a
/// file within this target's address space always is; a larger one goes out
/// chunked instead.
fn content_length(count: u64) -> Option<usize> {
    usize::try_from(count).ok()
}

/// `name: value` as a response header. Every name and value this listener writes
/// is its own ASCII or a decimal count, so a refused header is a bug.
fn header(name: &str, value: &str) -> Header {
    Header::from_bytes(name.as_bytes(), value.as_bytes())
        .expect("a response header this listener writes should be plain ASCII")
}
