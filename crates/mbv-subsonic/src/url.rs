//! The Subsonic request URLs of the folder view (design D5): the raw stream and
//! the cover art. Every query value is percent-encoded, and no URL holds the
//! password.

use std::fmt::Write as _;

use crate::auth::{SubsonicAuth, common_query_pairs, media_query_pairs};

/// The stream's own format value: the file as the server stores it, never a
/// transcoded form and never the response envelope.
const STREAM_FORMAT: &str = "raw";

/// The URL that streams one track as the server stores it, with the credential's
/// token and salt. `format=raw` asks for the stored file.
#[must_use]
pub fn stream_url(server_url: &str, username: &str, auth: &SubsonicAuth, track_id: &str) -> String {
    let mut pairs = media_query_pairs(username, auth);
    pairs.push(("id", track_id.to_string()));
    pairs.push(("format", STREAM_FORMAT.to_string()));
    request_url(server_url, "stream", &pairs)
}

/// The URL of one cover image, with the credential's token and salt, at `size`
/// pixels.
#[must_use]
pub fn cover_art_url(
    server_url: &str,
    username: &str,
    auth: &SubsonicAuth,
    cover_id: &str,
    size: u32,
) -> String {
    let mut pairs = media_query_pairs(username, auth);
    pairs.push(("id", cover_id.to_string()));
    pairs.push(("size", size.to_string()));
    request_url(server_url, "getCoverArt", &pairs)
}

/// The URL of one call that answers with the response envelope: the common
/// pairs plus `extra`, which names what the call asks for (a folder id, a track
/// id, a submission flag).
pub(crate) fn call_url(
    server_url: &str,
    method: &str,
    username: &str,
    auth: &SubsonicAuth,
    extra: &[(&'static str, String)],
) -> String {
    let mut pairs = common_query_pairs(username, auth);
    pairs.extend(extra.iter().cloned());
    request_url(server_url, method, &pairs)
}

/// `<server>/rest/<method>.view?<query>`. A trailing slash on the server URL is
/// removed, so the path never doubles it.
fn request_url(server_url: &str, method: &str, pairs: &[(&'static str, String)]) -> String {
    let server_url = server_url.trim_end_matches('/');
    format!("{server_url}/rest/{method}.view?{}", query(pairs))
}

/// The pairs as a query string in one buffer, each value percent-encoded with
/// the RFC 3986 unreserved set that `mbv-net` already owns.
fn query(pairs: &[(&'static str, String)]) -> String {
    let mut query = String::new();
    for (name, value) in pairs {
        if !query.is_empty() {
            query.push('&');
        }
        write!(&mut query, "{name}={}", mbv_net::encode_path_segment(value))
            .expect("writing to a String cannot fail");
    }
    query
}
