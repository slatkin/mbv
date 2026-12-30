//! The XDG desktop portal folder picker (change `add-filesystem-service`,
//! design D9): `FileChooser.OpenFile` with `directory`, `modal`, and a handle
//! token, then the `Response` signal on the request object path the token
//! derives, which is subscribed before the call.
//!
//! The response mapping, the `file://` decode, and the request path the token
//! derives are plain values, so they are unit-tested with no bus. The bus side
//! in [`pick`] is compiled out of test builds, as the MPRIS publisher and the
//! `BlueZ` watcher are: no test opens a session-bus connection to a portal.

use std::fmt::{self, Display, Formatter};
use std::path::PathBuf;

use percent_encoding::percent_decode_str;

/// Why the folder picker answered no folder (design D9). The Client shows it
/// as the failure toast, so every variant carries what the user can be told.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PortalError {
    /// No portal answered on the session bus, or its answer could not be read.
    Unavailable(String),
    /// The portal answered a response other than picked (0) or cancelled (1):
    /// that is the portal's own failure report.
    Refused(u32),
    /// A picked response named no folder.
    NoUri,
    /// The answer named a URI that is not an absolute `file://` path.
    NotAFileUri(String),
}

impl Display for PortalError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unavailable(reason) => {
                write!(f, "the desktop portal did not answer: {reason}")
            }
            Self::Refused(response) => write!(f, "the folder picker answered {response}"),
            Self::NoUri => f.write_str("the folder picker answered no folder"),
            Self::NotAFileUri(uri) => {
                write!(
                    f,
                    "the folder picker answered {uri}, which is not a local path"
                )
            }
        }
    }
}

impl std::error::Error for PortalError {}

/// The folder a `Response` names (design D9): response 0 answers the first URI,
/// decoded, response 1 is the user's cancel, and any other response is the
/// portal's own failure.
fn picked_folder(response: u32, uris: &[String]) -> Result<Option<PathBuf>, PortalError> {
    match response {
        0 => uris
            .first()
            .ok_or(PortalError::NoUri)
            .and_then(|uri| decode_file_uri(uri))
            .map(Some),
        1 => Ok(None),
        other => Err(PortalError::Refused(other)),
    }
}

/// The absolute path a `file://` URI names (design D9): the scheme goes and the
/// rest is percent-decoded, so a pick of `/home/x/My Music` arrives as the path
/// the file system holds.
fn decode_file_uri(uri: &str) -> Result<PathBuf, PortalError> {
    let path = uri
        .strip_prefix("file://")
        .ok_or_else(|| PortalError::NotAFileUri(uri.to_owned()))?;
    let decoded = percent_decode_str(path)
        .decode_utf8()
        .map_err(|_error| PortalError::NotAFileUri(uri.to_owned()))?;
    let path = PathBuf::from(decoded.as_ref());
    if !path.is_absolute() {
        return Err(PortalError::NotAFileUri(uri.to_owned()));
    }
    Ok(path)
}

/// The object path a pick's `Response` arrives on (design D9), by the portal's
/// own Request convention: the caller's unique bus name without its leading
/// `:`, and every `.` in it as `_`, then the handle token the call carries. So
/// the caller knows the path before it calls and subscribes there first, and an
/// answer that beats the call's reply is still on the stream.
fn request_path(sender: &str, handle_token: &str) -> String {
    let sender = sender.trim_start_matches(':').replace('.', "_");
    format!("/org/freedesktop/portal/desktop/request/{sender}/{handle_token}")
}

#[cfg(not(test))]
mod pick;
#[cfg(not(test))]
#[doc(inline)]
pub use pick::pick_folder;
#[cfg(test)]
mod tests;
