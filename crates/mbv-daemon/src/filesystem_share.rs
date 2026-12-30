//! The Owner's share registry: the Filesystem tracks this machine offers to a
//! remote Player owner or a Cast receiver, and the tokens that name them.
//!
//! Only the Local role holds a registry (`add-filesystem-service` design D7),
//! so packaged `mbvd` has no code path that can share. A token is a secret: it
//! is the key the share listener answers, the registry keeps it in memory only,
//! and no `Debug` form carries one.

mod listener;

use std::collections::HashMap;
use std::fmt;
use std::fs;
use std::io;
use std::net::{IpAddr, SocketAddr};
use std::path::{Path, PathBuf};

use listener::{ShareListener, Tokens};
use mbv_filesystem::is_audio;
use mbv_queue::FilesystemShare;
use rand::Rng;

/// One track a share request names: the added folder that holds it and its path
/// in that folder, as a Filesystem queue item carries them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShareTrack {
    /// The added folder that holds the track: an absolute path, as saved.
    pub library: String,
    /// The track's path relative to `library`, `/`-separated.
    pub path: String,
}

/// Why the Owner refused a track of a share request, and which track it was.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShareRefusal {
    /// The refused track's library folder, as the request named it.
    pub library: String,
    /// The refused track's path in that folder, as the request named it.
    pub path: String,
    /// The rule the track breaks.
    pub reason: ShareRefusalReason,
}

impl ShareRefusal {
    /// `track` refused for `reason`.
    fn of(track: &ShareTrack, reason: ShareRefusalReason) -> Self {
        Self {
            library: track.library.clone(),
            path: track.path.clone(),
            reason,
        }
    }
}

/// The rule a [`ShareRefusal`] breaks (design D7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShareRefusalReason {
    /// The Filesystem Service is disabled.
    ServiceDisabled,
    /// The track's library is not one of the Owner's current folders.
    LibraryNotAdded,
    /// The track's path resolves outside its library folder, or to no file.
    OutsideLibrary,
    /// The track is not a regular file that [`is_audio`] accepts.
    NotAudioFile,
    /// The track cannot be opened for reading.
    Unreadable,
}

/// Why a share request answered no share URL (design D7).
#[derive(Debug)]
pub enum ShareError {
    /// The first track the Owner refuses; no token of the request is kept.
    Refused(ShareRefusal),
    /// No listener could bind on the request's address, so no track of the
    /// request is served.
    ListenerUnavailable(io::Error),
}

impl From<ShareRefusal> for ShareError {
    fn from(refusal: ShareRefusal) -> Self {
        Self::Refused(refusal)
    }
}

/// One file the Owner serves, and the folder it was shared from.
///
/// The folder is the request's `library` as it named it, which is the folder
/// list's own entry, so a list that drops the folder ends its tokens
/// (design D7).
#[derive(Clone)]
struct SharedFile {
    /// The file's canonical path.
    path: PathBuf,
    /// The added folder that holds the file, as the share request named it.
    library: PathBuf,
}

/// What this machine may share: the tracks of its enabled Filesystem Service,
/// each named by a token that only this process holds.
///
/// The folder list and the enabled flag come from the config at Owner start,
/// and an applied Filesystem setup replaces them (design D7).
pub struct ShareRegistry {
    /// The Filesystem Service's folders, as the config saves them.
    folders: Vec<PathBuf>,
    /// Whether the Filesystem Service is enabled.
    enabled: bool,
    /// The token of each shared file, keyed by its canonical path, so a second
    /// share of one file reuses the token it already has.
    by_path: HashMap<PathBuf, String>,
    /// What every listener answers: each token's file and the folder it came
    /// from, so a dropped folder's tokens can end (design D7).
    tokens: Tokens,
    /// The listener of each address that has one, bound by the first share for
    /// that address and reused after it (design D7).
    listeners: HashMap<IpAddr, ShareListener>,
}

/// Prints the registry's sizes and never a token (design D7): a share token
/// reaches no log, and no `Debug` form carries one either. The tokens are left
/// out rather than counted twice, so the form is non-exhaustive.
impl fmt::Debug for ShareRegistry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ShareRegistry")
            .field("folders", &self.folders.len())
            .field("enabled", &self.enabled)
            .field("shares", &self.by_path.len())
            .field("listeners", &self.listeners.len())
            .finish_non_exhaustive()
    }
}

impl ShareRegistry {
    /// The registry a starting Owner fills: the Filesystem Service's `folders`
    /// and its `enabled` flag, with no share and no listener yet.
    #[must_use]
    pub fn new(folders: Vec<PathBuf>, enabled: bool) -> Self {
        Self {
            folders,
            enabled,
            by_path: HashMap::new(),
            tokens: Tokens::empty(),
            listeners: HashMap::new(),
        }
    }

    /// Share `tracks` on `addr`, all or none (design D7): each must sit inside a
    /// current folder of the enabled Service, be a regular file that [`is_audio`]
    /// accepts, and be readable. Every track is checked before the first token
    /// is minted, so one refused track answers the request and keeps no token.
    ///
    /// The first share for `addr` binds that address's listener at a port the
    /// system picks, and later shares reuse it. Each answer is the track's share
    /// URL there: `http://<addr>/fs/<token>`, with 16 random bytes in hex as the
    /// token, and the token a file already got when it was shared before.
    ///
    /// # Errors
    ///
    /// [`ShareError::Refused`] naming the first refused track and the rule it
    /// breaks, or [`ShareError::ListenerUnavailable`] when no listener can bind
    /// on `addr`.
    pub fn share(
        &mut self,
        tracks: &[ShareTrack],
        addr: IpAddr,
    ) -> Result<Vec<FilesystemShare>, ShareError> {
        let mut files = Vec::with_capacity(tracks.len());
        for track in tracks {
            files.push(self.resolve(track)?);
        }
        let serving = self.listen(addr)?;
        let shares: Vec<FilesystemShare> = files
            .into_iter()
            .map(|shared| {
                let token = self.token_of(shared);
                FilesystemShare {
                    url: format!("http://{serving}/fs/{token}"),
                }
            })
            .collect();
        // The count and the address only: a share URL carries its token, which
        // is the whole authorization for the file (design D7).
        tracing::info!(
            name: "filesystem.share.shared",
            target: "filesystem",
            shares = shares.len(),
            addr = %addr,
            "shared Filesystem tracks with a remote Player owner"
        );
        Ok(shares)
    }

    /// Replace the folders and the enabled flag, as the Owner's applied
    /// Filesystem setup does (design D7).
    ///
    /// Every token of a folder the new list drops ends, so a removed folder's
    /// tracks answer not found. When the new list is empty or the Service is
    /// disabled, every token ends and every listener closes. A close joins only
    /// a listener's receive thread: an answer thread may hold a paused player's
    /// write open with no end, and waiting for it would stop the daemon loop.
    pub fn apply(&mut self, folders: Vec<PathBuf>, enabled: bool) {
        self.folders = folders;
        self.enabled = enabled;
        if !self.enabled || self.folders.is_empty() {
            self.end_all();
        } else {
            self.end_dropped_folders();
        }
    }

    /// The folders local playback may read from, as they stand now: the added
    /// folders while the Service is enabled, and none while it is disabled
    /// (design D7). A local file plays only inside one of them.
    #[must_use]
    pub fn local_folders(&self) -> &[PathBuf] {
        if self.enabled { &self.folders } else { &[] }
    }

    /// End every token of a folder that the current list no longer holds, and
    /// keep the listeners: a remaining folder may still serve on them
    /// (design D7).
    fn end_dropped_folders(&mut self) {
        for (token, shared) in self.tokens.entries() {
            if self.folders.contains(&shared.library) {
                continue;
            }
            self.tokens.end(&token);
            self.by_path.remove(&shared.path);
        }
    }

    /// End every token and close every listener, for a Service with no folder
    /// left or one that is disabled (design D7). A listener closes when it is
    /// dropped.
    fn end_all(&mut self) {
        self.by_path.clear();
        self.tokens.clear();
        self.listeners.clear();
    }

    /// The address and port of the listener for `addr`, which this call binds
    /// when the registry has none there yet (design D7).
    fn listen(&mut self, addr: IpAddr) -> Result<SocketAddr, ShareError> {
        if let Some(listener) = self.listeners.get(&addr) {
            return Ok(listener.addr());
        }
        let listener = ShareListener::bind(addr, self.tokens.clone())
            .map_err(ShareError::ListenerUnavailable)?;
        let bound = listener.addr();
        self.listeners.insert(addr, listener);
        Ok(bound)
    }

    /// The file of `track`, with the folder it was shared from, once every rule
    /// of a share accepts it.
    fn resolve(&self, track: &ShareTrack) -> Result<SharedFile, ShareRefusal> {
        if !self.enabled {
            return Err(ShareRefusal::of(track, ShareRefusalReason::ServiceDisabled));
        }
        let folder = Path::new(&track.library);
        if !self.folders.iter().any(|added| added == folder) {
            return Err(ShareRefusal::of(track, ShareRefusalReason::LibraryNotAdded));
        }
        // Both sides are canonicalized, so `..` and a symlink out of the folder
        // resolve to the file they name and the containment check refuses it.
        let canonical_folder = fs::canonicalize(folder)
            .map_err(|_error| ShareRefusal::of(track, ShareRefusalReason::LibraryNotAdded))?;
        let file = fs::canonicalize(folder.join(&track.path))
            .map_err(|_error| ShareRefusal::of(track, ShareRefusalReason::OutsideLibrary))?;
        if !file.starts_with(&canonical_folder) {
            return Err(ShareRefusal::of(track, ShareRefusalReason::OutsideLibrary));
        }
        let is_regular_file = fs::metadata(&file).is_ok_and(|metadata| metadata.is_file());
        if !is_regular_file || !is_audio(&file) {
            return Err(ShareRefusal::of(track, ShareRefusalReason::NotAudioFile));
        }
        if fs::File::open(&file).is_err() {
            return Err(ShareRefusal::of(track, ShareRefusalReason::Unreadable));
        }
        Ok(SharedFile {
            path: file,
            library: folder.to_path_buf(),
        })
    }

    /// The token of `shared`, minting one when its file is not shared yet. A
    /// token is 16 random bytes in hex: 32 characters, and never one that
    /// already names another file.
    fn token_of(&mut self, shared: SharedFile) -> String {
        if let Some(token) = self.by_path.get(&shared.path) {
            return token.clone();
        }
        let token = loop {
            let mut bytes = [0_u8; 16];
            rand::rng().fill_bytes(&mut bytes);
            let token = hex(&bytes);
            if !self.by_path.values().any(|existing| existing == &token) {
                break token;
            }
        };
        self.by_path.insert(shared.path.clone(), token.clone());
        self.tokens.add(token.clone(), shared);
        token
    }
}

/// `bytes` as lower-case hex, two characters per byte.
fn hex(bytes: &[u8]) -> String {
    const DIGITS: [char; 16] = [
        '0', '1', '2', '3', '4', '5', '6', '7', '8', '9', 'a', 'b', 'c', 'd', 'e', 'f',
    ];
    let mut text = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        text.push(DIGITS[usize::from(byte >> 4)]);
        text.push(DIGITS[usize::from(byte & 0x0f)]);
    }
    text
}
