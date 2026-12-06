//! The Subsonic response DTOs (design D5): the `subsonic-response` envelope,
//! the music folder list, the index entries, the directory child, and the
//! classification of one response body.
//!
//! Every field the server may leave out is an `Option`, and a field this module
//! does not name is ignored, so a server release that adds a tag changes nothing
//! here. An id arrives as text, or as the number `getMusicFolders` sends;
//! [`parse_response`] turns each into the text mbv keys by and puts in a query.

use serde::{Deserialize, Deserializer};

use crate::error::SubsonicError;

/// The `status` of a response that carries no error object.
const STATUS_OK: &str = "ok";

/// The Subsonic error code the server sends for a wrong username or password.
const WRONG_CREDENTIALS: i64 = 40;

/// One response body: the `subsonic-response` object every call answers with.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct SubsonicResponse {
    /// The response object, under the protocol's hyphenated tag.
    #[serde(rename = "subsonic-response")]
    pub response: Response,
}

/// The response object: its status, its API version, its error object, and the
/// payload of the call that produced it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Response {
    /// `ok` when the call succeeded, `failed` when it carries an error.
    pub status: String,
    /// The Subsonic API version the server speaks.
    pub version: Option<String>,
    /// The error object of a failed call.
    pub error: Option<ResponseError>,
    /// The payload of `getMusicFolders`.
    pub music_folders: Option<MusicFolders>,
    /// The payload of `getIndexes`.
    pub indexes: Option<Indexes>,
    /// The payload of `getMusicDirectory`.
    pub directory: Option<Directory>,
}

/// The error object of a failed call: the Subsonic error code and its message.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ResponseError {
    /// The Subsonic error code; 40 is a wrong username or password.
    pub code: i64,
    /// The server's message for the code.
    pub message: String,
}

impl ResponseError {
    /// The failure this object reports: a credential rejection for code 40, and
    /// a server error that keeps the code and the message for every other code.
    fn classify(&self) -> SubsonicError {
        if self.code == WRONG_CREDENTIALS {
            SubsonicError::CredentialRejected
        } else {
            SubsonicError::ServerError {
                code: self.code,
                message: self.message.clone(),
            }
        }
    }
}

/// The `getMusicFolders` payload: the server's Music folders, one per library.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MusicFolders {
    /// The folders, under the protocol's `musicFolder` tag.
    #[serde(default)]
    pub music_folder: Vec<MusicFolder>,
}

/// One Music folder: its id is the library id and its name the label.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct MusicFolder {
    /// The server's folder id, which gonic sends as a number.
    #[serde(deserialize_with = "id")]
    pub id: String,
    /// The folder's label.
    pub name: Option<String>,
}

/// The `getIndexes` payload: the index sections of one Music folder.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Indexes {
    /// The sections, under the protocol's `index` tag.
    #[serde(default)]
    pub index: Vec<IndexSection>,
}

/// One index section: its label and the artist folders filed under it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct IndexSection {
    /// The section's label, a letter or a range such as `A-B`.
    pub name: Option<String>,
    /// The folders filed under the section.
    #[serde(default)]
    pub artist: Vec<IndexChild>,
}

/// One folder of an index section: the id to list, its label, its cover, and the
/// number of album folders it holds.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexChild {
    /// The folder id to pass to `getMusicDirectory`.
    #[serde(deserialize_with = "id")]
    pub id: String,
    /// The folder's label.
    pub name: Option<String>,
    /// The id of the folder's cover image.
    pub cover_art: Option<String>,
    /// How many album folders the folder holds; 0 means a folder of tracks.
    pub album_count: Option<u32>,
}

/// The `getMusicDirectory` payload: one folder and its children.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Directory {
    /// The folder's id.
    #[serde(deserialize_with = "id")]
    pub id: String,
    /// The children, under the protocol's `child` tag.
    #[serde(default)]
    pub child: Vec<DirectoryChild>,
}

/// One child of a directory: a folder when `isDir` is set, a track otherwise.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DirectoryChild {
    /// The child's id: the folder's, or the track's.
    #[serde(deserialize_with = "id")]
    pub id: String,
    /// The parent folder's id.
    pub parent: Option<String>,
    /// Whether the child is a folder. A server that leaves the tag out sends a
    /// track, so the default is false.
    #[serde(default)]
    pub is_dir: bool,
    /// The folder's name, or the track's title.
    pub title: Option<String>,
    /// The track's artist, as the file's tag reports it.
    pub artist: Option<String>,
    /// The track's album, as the file's tag reports it.
    pub album: Option<String>,
    /// The id of the album folder the track belongs to.
    pub album_id: Option<String>,
    /// The track's position on its disc.
    pub track: Option<u32>,
    /// The track's disc number.
    pub disc_number: Option<u32>,
    /// The track's length in whole seconds.
    pub duration: Option<u32>,
    /// The id of the child's cover image.
    pub cover_art: Option<String>,
    /// The stored file's extension, with no dot.
    pub suffix: Option<String>,
    /// The track's release year.
    pub year: Option<u32>,
}

/// Parses one response body and classifies its outcome.
///
/// A body that is not the response envelope is [`SubsonicError::Malformed`], as
/// is a status that is neither `ok` nor accompanied by an error object. A body
/// that carries an error object fails with that object's classification, even
/// when its status says `ok`: the error object is the server's own account of
/// the failure.
pub fn parse_response(body: &[u8]) -> Result<Response, SubsonicError> {
    let SubsonicResponse { response } = serde_json::from_slice(body)?;
    if let Some(error) = &response.error {
        return Err(error.classify());
    }
    if response.status == STATUS_OK {
        return Ok(response);
    }
    Err(SubsonicError::Malformed {
        detail: format!("status {:?} with no error object", response.status),
    })
}

/// An id as the wire carries it: text, or the number gonic sends for a Music
/// folder id.
#[derive(Deserialize)]
#[serde(untagged)]
enum IdValue {
    Text(String),
    Number(i64),
}

/// Reads an id as text from either a JSON string or a JSON number.
fn id<'de, D: Deserializer<'de>>(deserializer: D) -> Result<String, D::Error> {
    match IdValue::deserialize(deserializer)? {
        IdValue::Text(text) => Ok(text),
        IdValue::Number(number) => Ok(number.to_string()),
    }
}
