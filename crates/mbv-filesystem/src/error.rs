//! The crate's one error type, and the `io::ErrorKind` mapping into it.

use std::fmt::{self, Display, Formatter};
use std::io;

/// Why a disk read or mutation failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FilesystemError {
    /// The path does not exist.
    NotFound,
    /// The process may not read the path.
    PermissionDenied,
    /// The path is not a directory.
    NotADirectory,
    /// Any other failure, kept as the kind the operating system returned.
    Io(io::ErrorKind),
    /// The proposed name is empty, holds a separator or NUL, or is `.` / `..`.
    InvalidName,
    /// The rename destination already exists on disk.
    AlreadyExists,
    /// The target equals or contains a library root, or canonicalizes outside it.
    OutsideLibrary,
    /// The Trash backend refused the move; carries the backend's message.
    TrashFailed(String),
}

impl FilesystemError {
    /// The variant for an `io::ErrorKind`, naming the kinds callers handle.
    pub(crate) fn from_kind(kind: io::ErrorKind) -> Self {
        match kind {
            io::ErrorKind::NotFound => Self::NotFound,
            io::ErrorKind::PermissionDenied => Self::PermissionDenied,
            io::ErrorKind::NotADirectory => Self::NotADirectory,
            other => Self::Io(other),
        }
    }
}

impl From<io::Error> for FilesystemError {
    fn from(error: io::Error) -> Self {
        Self::from_kind(error.kind())
    }
}

impl Display for FilesystemError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound => f.write_str("path not found"),
            Self::PermissionDenied => f.write_str("permission denied"),
            Self::NotADirectory => f.write_str("path is not a directory"),
            Self::Io(kind) => write!(f, "disk read failed: {kind}"),
            Self::InvalidName => f.write_str("invalid name"),
            Self::AlreadyExists => f.write_str("destination already exists"),
            Self::OutsideLibrary => f.write_str("path is outside the library"),
            Self::TrashFailed(message) => write!(f, "move to trash failed: {message}"),
        }
    }
}

impl std::error::Error for FilesystemError {}
