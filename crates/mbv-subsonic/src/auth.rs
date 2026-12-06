//! The Subsonic token authentication (design D5): a fresh salt per request, the
//! token made from it, and the query pairs every request carries. The password
//! enters here and leaves nowhere: a URL, a `Debug` rendering, or a log line
//! holds the token and its salt instead.

use md5::{Digest, Md5};

/// The Subsonic API version mbv speaks.
pub const API_VERSION: &str = "1.16.1";

/// The client name every request reports.
pub const CLIENT_NAME: &str = "mbv";

/// The `f` value of a request that answers with the response envelope.
pub const JSON_FORMAT: &str = "json";

/// A new salt for one request: 16 lowercase hexadecimal characters taken from
/// one random `u64`. A fresh salt per request is what keeps a token from being
/// replayed.
#[must_use]
pub fn salt() -> String {
    format!("{:016x}", rand::random::<u64>())
}

/// The token of one request: MD5 of the password followed by the salt, as
/// lowercase hexadecimal. The server holds the password and recomputes the hash
/// from the salt it receives, so the password itself never travels.
#[must_use]
pub fn token(password: &str, salt: &str) -> String {
    let mut hasher = Md5::new();
    hasher.update(password.as_bytes());
    hasher.update(salt.as_bytes());
    hex(&hasher.finalize())
}

/// The pairs every request carries, with a fresh salt: the user `u`, the token
/// `t`, its salt `s`, the API version `v`, and the client name `c`. The byte
/// endpoints (`stream`, `getCoverArt`) carry these and no response format, so
/// this set is theirs.
#[must_use]
pub fn media_query_pairs(username: &str, password: &str) -> Vec<(&'static str, String)> {
    let salt = salt();
    vec![
        ("u", username.to_string()),
        ("t", token(password, &salt)),
        ("s", salt),
        ("v", API_VERSION.to_string()),
        ("c", CLIENT_NAME.to_string()),
    ]
}

/// The pairs a call that answers with the response envelope carries: those of
/// [`media_query_pairs`] plus `f=json`.
#[must_use]
pub fn common_query_pairs(username: &str, password: &str) -> Vec<(&'static str, String)> {
    let mut pairs = media_query_pairs(username, password);
    pairs.push(("f", JSON_FORMAT.to_string()));
    pairs
}

/// Lowercase hexadecimal, two characters per byte.
fn hex(bytes: &[u8]) -> String {
    // The hexadecimal digits, in nibble order.
    const DIGITS: [char; 16] = [
        '0', '1', '2', '3', '4', '5', '6', '7', '8', '9', 'a', 'b', 'c', 'd', 'e', 'f',
    ];
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(DIGITS[usize::from(byte >> 4)]);
        out.push(DIGITS[usize::from(byte & 0x0f)]);
    }
    out
}
