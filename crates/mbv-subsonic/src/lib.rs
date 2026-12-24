//! `Subsonic` Service protocol: mbv's view of the Subsonic REST wire.
//!
//! Everything that knows the Subsonic protocol lives here and nowhere else:
//! the token authentication, the URL builders, the serde DTOs for the
//! `subsonic-response` envelope, the folder view, and an album's tags, the
//! bounded client, the mapping to the Service-neutral Music rows, and the
//! transport error type.
//! The crate has no dependency on `mbv-client-core`, a Client, or a UI crate.
//! Shared HTTP primitives live in `mbv-net`.

mod auth;
mod client;
mod content_type;
mod dto;
mod error;
mod music;
mod url;

pub use auth::{
    API_VERSION, CLIENT_NAME, JSON_FORMAT, SubsonicAuth, common_query_pairs, media_query_pairs,
    salt, token,
};
pub use client::{MINIMUM_API_VERSION, SubsonicClient};
pub use content_type::suffix_content_type;
pub use dto::{
    Album, Directory, DirectoryChild, IndexChild, IndexSection, Indexes, MusicFolder, MusicFolders,
    Response, ResponseError, Search2Album, Search2Artist, Search2Song, SearchResult2,
    SubsonicResponse, parse_response,
};
pub use error::SubsonicError;
pub use music::{
    SubsonicTrack, album_tracks, is_hidden_folder_name, music_album_from_entry,
    music_album_from_folder, music_group, music_track, queue_item, vote_artist,
};
pub use url::{cover_art_url, stream_url};
