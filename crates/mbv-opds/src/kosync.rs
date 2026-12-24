//! `KOSync` reading-progress sync, and the `KOReader` partial-MD5 book identity it
//! keys progress by.
//!
//! `KOSync` lives beside an OPDS server on the same origin. It is optional: a
//! server that does not answer the probe keeps reading progress local, and no
//! `KOSync` failure ever fails the catalog.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use md5::{Digest, Md5};
use serde::{Deserialize, Serialize};

use crate::{OpdsClient, OpdsError};

/// The bytes read at each sampled offset.
const SAMPLE_BYTES: usize = 1024;
/// How many offsets beyond the first the algorithm samples.
const SAMPLE_STEPS: u32 = 11;

/// Whether an OPDS server answers the `KOSync` probe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KosyncStatus {
    /// The server answers `KOSync` requests: reading progress syncs two ways.
    Available,
    /// The server has no `KOSync` endpoint, or refuses it: progress stays local.
    Unavailable,
}

/// One book's reading-progress record, in `KOSync`'s wire shape.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KosyncProgress {
    /// The book's `KOReader` partial MD5: the document `KOSync` keys progress by.
    pub document: String,
    /// The reader's own position token, such as `mbv:epub:5:3500`.
    pub progress: String,
    /// How far through the book the position is, `0.0` to `1.0`.
    pub percentage: f64,
    /// The reader that wrote the record, such as `mbv`.
    pub device: String,
    /// The stable identity of that reader.
    pub device_id: String,
    /// When the reader wrote the record, in Unix seconds.
    pub timestamp: i64,
}

impl OpdsClient {
    /// Whether this server answers `KOSync` requests.
    ///
    /// A probe answers a status, never an error: a server without `KOSync` is a
    /// server without progress sync, not a failed catalog.
    #[must_use]
    pub fn probe_kosync(&self) -> KosyncStatus {
        let url = format!("{}/kosync/users/auth", self.origin());
        match self.get(&url) {
            Ok(_) => KosyncStatus::Available,
            // A refused or missing endpoint is a server without progress sync,
            // not an error the catalog caller has to handle.
            Err(_) => KosyncStatus::Unavailable,
        }
    }

    /// The stored progress record of one book, or `None` when `KOSync` holds
    /// none.
    ///
    /// # Errors
    ///
    /// Returns the classified transport or authentication failure, and
    /// [`OpdsError::Json`] when an answered record is malformed.
    pub fn get_progress(&self, partial_md5: &str) -> Result<Option<KosyncProgress>, OpdsError> {
        let url = format!(
            "{}/kosync/syncs/progress/{}",
            self.origin(),
            mbv_net::encode_path_segment(partial_md5)
        );
        match self.get_text(&url) {
            Ok(body) => serde_json::from_str(&body)
                .map(Some)
                .map_err(|error| OpdsError::Json {
                    detail: error.to_string(),
                }),
            Err(OpdsError::NotFound) => Ok(None),
            Err(error) => Err(error),
        }
    }

    /// Stores one book's progress record, replacing any the server holds.
    ///
    /// # Errors
    ///
    /// Returns the classified transport or authentication failure, and
    /// [`OpdsError::Json`] when `progress` cannot be serialized.
    pub fn put_progress(&self, progress: &KosyncProgress) -> Result<(), OpdsError> {
        let url = format!("{}/kosync/syncs/progress", self.origin());
        let body = serde_json::to_string(progress).map_err(|error| OpdsError::Json {
            detail: error.to_string(),
        })?;
        self.put_json(&url, &body)
    }
}

/// The `KOReader` partial MD5 of the file at `path`: 32 lowercase hexadecimal
/// characters over 1024-byte samples at offset `0` and then at
/// `1024 << (2 * i)` for `i` in `0..=10`, one sample per offset.
///
/// A sample that starts past the end of the file contributes nothing, so a file
/// smaller than the next offset samples the offsets it has. This is the
/// checksum `KOSync` keys reading progress by, so the same file on a device
/// running `KOReader` resolves to the same progress record.
///
/// # Errors
///
/// Returns [`OpdsError::Io`] when the file cannot be read.
pub fn koreader_partial_md5(path: &Path) -> Result<String, OpdsError> {
    let mut file = File::open(path)?;
    let length = file.metadata()?.len();
    let mut hasher = Md5::new();
    let mut buffer = [0_u8; SAMPLE_BYTES];
    for offset in sample_offsets() {
        if offset >= length {
            break;
        }
        let take = sample_len(length - offset);
        file.seek(SeekFrom::Start(offset))?;
        file.read_exact(&mut buffer[..take])?;
        hasher.update(&buffer[..take]);
    }
    Ok(hex(&hasher.finalize()))
}

/// How many bytes one sample contributes: the sample length, or what is left
/// of a file shorter than one sample.
fn sample_len(remaining: u64) -> usize {
    usize::try_from(remaining).map_or(SAMPLE_BYTES, |rest| rest.min(SAMPLE_BYTES))
}

/// The offsets one partial MD5 samples, in file order.
fn sample_offsets() -> impl Iterator<Item = u64> {
    let sample = SAMPLE_BYTES as u64;
    std::iter::once(0).chain((0..=SAMPLE_STEPS).map(move |step| sample << (2 * step)))
}

/// `bytes` as lowercase hexadecimal.
fn hex(bytes: &[u8]) -> String {
    /// The hexadecimal digits, in nibble order.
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
