//! The crate's one error type, and the `io::ErrorKind` mapping into it.

use std::fmt::{self, Display, Formatter};
use std::io;

/// Why a disk read failed.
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
        }
    }
}

impl std::error::Error for FilesystemError {}
