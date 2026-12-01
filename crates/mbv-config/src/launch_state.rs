// Shared file I/O for the launch-location snapshot: the error type, the atomic
// versioned write, and the versioned read. The GUI's launch location
// (`gui_launch_state.rs`) writes and reads through these items, so the replace
// rule and the version gate live in one place. Included into `config`'s module
// scope (see `lib.rs`), so callers reach these items as `crate::…`.

use super::atomic_replace::{AtomicReplaceStep, write_bytes_atomically};
use std::path::Path;

/// Domain error for launch-state writes. Reads are infallible by design
/// (missing/malformed → `None`, never a startup failure), so only the
/// writer surfaces errors.
#[derive(Debug)]
pub struct LaunchStateError {
    kind: LaunchStateErrorKind,
    backtrace: std::backtrace::Backtrace,
}

#[derive(Debug)]
enum LaunchStateErrorKind {
    CreateDirectory(String),
    Serialize(String),
    Write(String),
    Replace(String),
    Remove(String),
}

impl LaunchStateError {
    fn new(kind: LaunchStateErrorKind) -> Self {
        Self {
            kind,
            backtrace: std::backtrace::Backtrace::capture(),
        }
    }

    /// A failed removal (the GUI launch-state clear).
    pub(super) fn remove(detail: String) -> Self {
        Self::new(LaunchStateErrorKind::Remove(detail))
    }

    /// Backtrace captured when this error was created.
    #[must_use]
    pub fn backtrace(&self) -> &std::backtrace::Backtrace {
        &self.backtrace
    }

    /// Stable name of the failed launch-state operation.
    #[must_use]
    pub fn kind_name(&self) -> &'static str {
        match &self.kind {
            LaunchStateErrorKind::CreateDirectory(_) => "config.launch_state.create_directory",
            LaunchStateErrorKind::Serialize(_) => "config.launch_state.serialize",
            LaunchStateErrorKind::Write(_) => "config.launch_state.write",
            LaunchStateErrorKind::Replace(_) => "config.launch_state.replace",
            LaunchStateErrorKind::Remove(_) => "config.launch_state.remove",
        }
    }
}

impl std::fmt::Display for LaunchStateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.kind {
            LaunchStateErrorKind::CreateDirectory(detail) => {
                write!(f, "create directory: {detail}")
            }
            LaunchStateErrorKind::Serialize(detail) => {
                write!(f, "serialize launch state: {detail}")
            }
            LaunchStateErrorKind::Write(detail) => write!(f, "write launch state: {detail}"),
            LaunchStateErrorKind::Replace(detail) => write!(f, "replace launch state: {detail}"),
            LaunchStateErrorKind::Remove(detail) => write!(f, "remove launch state: {detail}"),
        }
    }
}

impl std::error::Error for LaunchStateError {}

/// Serialize one launch-location snapshot and write it through the shared
/// atomic replace ([`super::atomic_replace::write_bytes_atomically`]). The
/// write is process-safe: a temporary file in the state directory is renamed
/// over the launch-state file, so a killed or crashed Client leaves the
/// previous completed snapshot intact, and the next launch observes only a
/// finished rename.
pub(super) fn write_state_at<T: serde::Serialize>(
    path: &Path,
    state: &T,
) -> Result<(), LaunchStateError> {
    let json = serde_json::to_string(state)
        .map_err(|e| LaunchStateError::new(LaunchStateErrorKind::Serialize(e.to_string())))?;
    write_bytes_atomically(path, json.as_bytes()).map_err(|error| {
        LaunchStateError::new(match error.step {
            AtomicReplaceStep::CreateDirectory { dir } => LaunchStateErrorKind::CreateDirectory(
                format!("{}: {}", dir.display(), error.source),
            ),
            AtomicReplaceStep::Write { tmp } => {
                LaunchStateErrorKind::Write(format!("{}: {}", tmp.display(), error.source))
            }
            AtomicReplaceStep::Replace { tmp } => LaunchStateErrorKind::Replace(format!(
                "{} to {}: {}",
                tmp.display(),
                path.display(),
                error.source
            )),
        })
    })
}

/// Accept a snapshot whose `version` field is absent (the snapshot type's
/// serde default fills the current version, so the file reads at the expected
/// one), malformed (the structured re-read below reports it), or equal to
/// `expected_version`; reject only a well-typed mismatch, with a warning.
fn version_field_is_supported(value: &serde_json::Value, expected_version: u32) -> bool {
    match value
        .get("version")
        .map(<u32 as serde::Deserialize>::deserialize)
    {
        None | Some(Err(_)) => true,
        Some(Ok(found)) if found == expected_version => true,
        Some(Ok(found)) => {
            tracing::warn!(
                name: "launch_state.restore.unsupported_version",
                target: "launch_state",
                version = found,
                "launch state not restored"
            );
            false
        }
    }
}

/// Read one launch-location snapshot, accepting only a file whose `version`
/// matches `expected_version`: a newer file never mis-resolves into stale
/// identities, and a start without a location falls back to first-valid-choice
/// rules. A file without a `version` field loses nothing — the snapshot types
/// default the field to the current version — so an absent field counts as the
/// expected one; a present-but-wrong-typed field is reported by the structured
/// re-read as malformed, not as a version mismatch. Missing, unreadable,
/// malformed, or version-mismatched files all yield `None` — a start is never
/// prevented by launch-state data.
pub(super) fn load_state_at<T: serde::de::DeserializeOwned>(
    path: &Path,
    expected_version: u32,
) -> Option<T> {
    let text = std::fs::read_to_string(path).ok()?;
    let value: serde_json::Value = match serde_json::from_str(&text) {
        Ok(value) => value,
        Err(e) => {
            tracing::warn!(
                name: "launch_state.restore.failed",
                target: "launch_state",
                error = %e,
                "launch state not restored"
            );
            return None;
        }
    };
    if !version_field_is_supported(&value, expected_version) {
        return None;
    }
    match serde_json::from_value::<T>(value) {
        Ok(state) => Some(state),
        Err(e) => {
            tracing::warn!(
                name: "launch_state.restore.failed",
                target: "launch_state",
                error = %e,
                "launch state not restored"
            );
            None
        }
    }
}
