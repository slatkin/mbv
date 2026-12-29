//! A per-test directory under Cargo's target scratch path, the files a share
//! case names, and the request that names them.
//!
//! The listener cases speak HTTP to the loopback listener their share bound, on
//! `127.0.0.1` only, with a socket timeout as the guard that ends a case which
//! would otherwise hang instead of failing.

use std::env;
use std::fs;
use std::io::{ErrorKind, Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream};
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::time::Duration;

use mbv_daemon::{ShareRegistry, ShareTrack};

/// The audio track a case may share, relative to its library.
pub const TRACK_PATH: &str = "Artist/Album/01 - Track.flac";

/// The file beside the library folder that the climbing, symlink, and
/// replacement cases aim at.
pub const OUTSIDE_FILE: &str = "outside.flac";

/// The symlink inside the library that resolves to [`OUTSIDE_FILE`].
pub const ESCAPING_LINK: &str = "escape.flac";

/// The album's artwork inside the library, which is not an audio file.
pub const ARTWORK_FILE: &str = "Artist/Album/cover.jpg";

/// The only address the tests share on: every listener a case binds is here.
pub const LOOPBACK: IpAddr = IpAddr::V4(Ipv4Addr::LOCALHOST);

/// The bound of every socket wait a case does. A case that would hang fails on
/// it instead.
const GUARD: Duration = Duration::from_secs(10);

/// An empty directory named `name`, under the crate's target scratch path.
pub fn dir(name: &str) -> PathBuf {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    clear(&path);
    fs::create_dir_all(&path).expect("create the test directory");
    path
}

/// The library folder of a case: a track of `track_len` bytes, the artwork, the
/// symlink out of it, and the file beside it that the climbing cases aim at.
/// Answers the library.
pub fn files(root: &Path, track_len: usize) -> PathBuf {
    let library = root.join("library");
    fs::create_dir_all(&library).expect("create the library folder");
    write(&library, TRACK_PATH, &ramp(track_len));
    write(&library, ARTWORK_FILE, b"");
    let outside = write(root, OUTSIDE_FILE, b"");
    symlink(outside, library.join(ESCAPING_LINK)).expect("link out of the library");
    library
}

/// Replace the case's shared track with a symlink to an audio file beside the
/// library, so serving its token would send bytes from outside every saved
/// folder.
pub fn replace_track_with_link(root: &Path, library: &Path) {
    let outside = write(root, OUTSIDE_FILE, &ramp(1024));
    let track = library.join(TRACK_PATH);
    fs::remove_file(&track).expect("remove the shared track");
    symlink(outside, &track).expect("link the track out of the library");
}

/// Another library folder named `name` beside the case's library, holding one
/// audio track, so a case can apply a folder list that drops the folder it
/// shared from.
pub fn folder(root: &Path, name: &str) -> PathBuf {
    let library = root.join(name);
    write(&library, TRACK_PATH, b"");
    library
}

/// The share request for `path`, read in `library`.
pub fn track(library: &Path, path: &str) -> ShareTrack {
    ShareTrack {
        library: library.to_string_lossy().into_owned(),
        path: String::from(path),
    }
}

/// `len` bytes of a repeating ramp: the track content a byte-range case serves
/// and checks its answers against.
pub fn ramp(len: usize) -> Vec<u8> {
    (0..len)
        .map(|at| u8::try_from(at % 0x100).expect("a byte of the ramp should be below 256"))
        .collect()
}

/// Share the case's track on the loopback listener `registry` binds there, and
/// answer that listener.
pub fn listen(registry: &mut ShareRegistry, library: &Path) -> Listener {
    let share = registry
        .share(&[track(library, TRACK_PATH)], LOOPBACK)
        .expect("the case's track should share on loopback");
    let url = share
        .first()
        .expect("one track answers one share")
        .url
        .clone();
    Listener::of(&url)
}

/// The listener of one case, and the request path its shared track answers.
pub struct Listener {
    /// The address and port the share URL named.
    addr: SocketAddr,
    /// The path the track's token answers: `/fs/<token>`.
    path: String,
}

impl Listener {
    /// The listener a share URL names.
    fn of(url: &str) -> Self {
        let (addr, path) = url
            .strip_prefix("http://")
            .and_then(|rest| rest.split_once('/'))
            .expect("a share URL names the listener and the token's path");
        Self {
            addr: addr.parse().expect("a share URL names an IP address"),
            path: format!("/{path}"),
        }
    }

    /// The request path of the case's shared track.
    pub fn path(&self) -> &str {
        &self.path
    }

    /// Ask for `path` on this listener and read the whole answer.
    pub fn get(&self, path: &str) -> Answer {
        self.ask(path, None)
    }

    /// Ask for `path` naming `Range`, and read the whole answer.
    pub fn get_range(&self, path: &str, range: &str) -> Answer {
        self.ask(path, Some(range))
    }

    /// Ask for `path` and read only the answer's status and headers, leaving the
    /// body unread as a paused player does.
    pub fn open(&self, path: &str) -> Unread {
        let mut stream = self.connect();
        self.send(&mut stream, path, None);
        let head = read_head(&mut stream);
        Unread {
            status: status_of(&head),
            stream,
        }
    }

    /// One request and its whole answer.
    fn ask(&self, path: &str, range: Option<&str>) -> Answer {
        let mut stream = self.connect();
        self.send(&mut stream, path, range);
        let mut answer = Vec::new();
        stream
            .read_to_end(&mut answer)
            .expect("read the whole answer within the socket guard");
        parse(&answer)
    }

    /// The connection every request of a case starts from.
    fn connect(&self) -> TcpStream {
        let stream = TcpStream::connect_timeout(&self.addr, GUARD)
            .expect("connect to the case's loopback listener");
        stream
            .set_read_timeout(Some(GUARD))
            .expect("bound the read of an answer");
        stream
            .set_write_timeout(Some(GUARD))
            .expect("bound the write of a request");
        stream
    }

    /// Write the `GET` for `path`, naming `range` when the case does. The
    /// request closes its connection, so the answer ends with it.
    fn send(&self, stream: &mut TcpStream, path: &str, range: Option<&str>) {
        let mut request = format!("GET {path} HTTP/1.1\r\nHost: {}\r\n", self.addr);
        request.push_str("Connection: close\r\n");
        if let Some(range) = range {
            request.push_str("Range: ");
            request.push_str(range);
            request.push_str("\r\n");
        }
        request.push_str("\r\n");
        stream
            .write_all(request.as_bytes())
            .expect("send the request within the socket guard");
    }
}

/// An answer read off a listener: its status code, its headers, and its body.
pub struct Answer {
    /// The status code of the answer.
    pub status: u16,
    /// The headers, in the order the listener wrote them.
    pub headers: Vec<(String, String)>,
    /// The body bytes.
    pub body: Vec<u8>,
}

impl Answer {
    /// The value of the header named `name`, matched without case.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(field, _value)| field.eq_ignore_ascii_case(name))
            .map(|(_field, value)| value.as_str())
    }
}

/// An answer a case only started to read: the connection stays open for the
/// answer thread to keep writing into, as a paused player leaves it.
pub struct Unread {
    /// The open connection.
    stream: TcpStream,
    /// The status code of the answer that arrived.
    status: u16,
}

impl Unread {
    /// The status code of the answer.
    pub fn status(&self) -> u16 {
        self.status
    }
}

impl Drop for Unread {
    /// Close the connection, so the answer thread's remaining write ends the way
    /// a paused player that quits ends it.
    fn drop(&mut self) {
        drop(self.stream.shutdown(std::net::Shutdown::Both));
    }
}

/// The status line and headers of an answer, read one byte at a time so the
/// body behind them stays in the socket.
fn read_head(stream: &mut TcpStream) -> Vec<u8> {
    let mut head = Vec::new();
    let mut byte = [0_u8; 1];
    while !head.ends_with(b"\r\n\r\n") {
        stream
            .read_exact(&mut byte)
            .expect("read the answer's head within the socket guard");
        head.push(byte[0]);
    }
    head
}

/// The answer in `bytes`: its status code, its headers, and its body.
fn parse(bytes: &[u8]) -> Answer {
    let end = bytes
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .expect("an answer should hold its headers and the empty line that ends them");
    let text = String::from_utf8_lossy(&bytes[..end]);
    let mut lines = text.lines();
    let status = lines.next().expect("an answer should hold a status line");
    Answer {
        status: status_of(status.as_bytes()),
        headers: lines.filter_map(header_of).collect(),
        body: bytes.get(end + 4..).unwrap_or_default().to_vec(),
    }
}

/// The status code of an answer's head: `HTTP/1.1 206 Partial Content`.
fn status_of(head: &[u8]) -> u16 {
    String::from_utf8_lossy(head)
        .lines()
        .next()
        .and_then(|line| line.split(' ').nth(1).map(str::to_owned))
        .and_then(|code| code.parse::<u16>().ok())
        .expect("an answer's status line should name its code")
}

/// The `name` and `value` of one header line, `None` for a line without one.
fn header_of(line: &str) -> Option<(String, String)> {
    let (name, value) = line.split_once(':')?;
    Some((name.to_owned(), value.trim().to_owned()))
}

/// Whether `registry` holds no share listener, which its debug form prints as
/// `listeners: 0`. A listener belongs to the registry alone and holds no public
/// view of its own, so the form is the one place a case can read the count
/// (design D7).
pub fn holds_no_listener(registry: &ShareRegistry) -> bool {
    format!("{registry:?}").contains("listeners: 0")
}

/// Write `bytes` at `relative` under `folder`, answering its path.
fn write(folder: &Path, relative: &str, bytes: &[u8]) -> PathBuf {
    let path = folder.join(relative);
    fs::create_dir_all(path.parent().expect("the file sits in a folder"))
        .expect("create the file's folder");
    fs::write(&path, bytes).expect("write the file");
    path
}

/// Remove `path`, which a first run has not created yet.
fn clear(path: &Path) {
    if let Err(error) = fs::remove_dir_all(path) {
        assert_eq!(
            error.kind(),
            ErrorKind::NotFound,
            "clear the test directory"
        );
    }
}
