//! The Subsonic authentication (design D5, D6): the password beside a fresh
//! salt, or one fixed token and salt pair. Both forms give the query pairs every
//! request carries. A password leaves here nowhere: a URL, a `Debug` rendering,
//! or a log line holds a token and its salt instead.

use std::fmt;

use md5::{Digest, Md5};

/// The credential one Subsonic request authenticates with (design D6).
///
/// `Password` holds the Service password in this process, and each request
/// sends a token that hashes it beside a fresh salt. `Token` holds one pair
/// that a Client made from its password, so this process holds no password.
/// The Subsonic API accepts a replayed pair.
///
/// The `Debug` form is redacted, so no log line and no error text can hold a
/// password, a token, or a salt.
#[derive(Clone, PartialEq, Eq)]
pub enum SubsonicAuth {
    /// The Service password. Each request hashes it beside a fresh salt.
    Password(String),
    /// One fixed token and salt pair, derived from a password elsewhere.
    Token { token: String, salt: String },
}

impl SubsonicAuth {
    /// Whether a request can use this credential: the password, or both the
    /// token and its salt, holds text that is not blank.
    #[must_use]
    pub fn is_blank(&self) -> bool {
        match self {
            Self::Password(password) => password.trim().is_empty(),
            Self::Token { token, salt } => salt.trim().is_empty() || token.trim().is_empty(),
        }
    }

    /// The token and its salt one request sends as `t` and `s`. `Password` makes
    /// a fresh salt for this request. `Token` sends the pair it holds.
    fn request_pair(&self) -> (String, String) {
        match self {
            Self::Password(password) => {
                let fresh_salt = salt();
                let request_token = token(password, &fresh_salt);
                (request_token, fresh_salt)
            }
            Self::Token { token, salt } => (token.clone(), salt.clone()),
        }
    }
}

impl fmt::Debug for SubsonicAuth {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Password(_) => f.write_str("Password(<redacted>)"),
            Self::Token { .. } => f.write_str("Token { token: <redacted>, salt: <redacted> }"),
        }
    }
}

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

/// The pairs every request carries, with a fresh salt for a password: the user
/// `u`, the token `t`, its salt `s`, the API version `v`, and the client name
/// `c`. The byte endpoints (`stream`, `getCoverArt`) carry these and no response
/// format, so this set is theirs.
#[must_use]
pub fn media_query_pairs(username: &str, auth: &SubsonicAuth) -> Vec<(&'static str, String)> {
    let (token, salt) = auth.request_pair();
    vec![
        ("u", username.to_string()),
        ("t", token),
        ("s", salt),
        ("v", API_VERSION.to_string()),
        ("c", CLIENT_NAME.to_string()),
    ]
}

/// The pairs a call that answers with the response envelope carries: those of
/// [`media_query_pairs`] plus `f=json`.
#[must_use]
pub fn common_query_pairs(username: &str, auth: &SubsonicAuth) -> Vec<(&'static str, String)> {
    let mut pairs = media_query_pairs(username, auth);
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
