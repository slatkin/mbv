// The shape Audiobookshelf and Subsonic share for setup+secret persistence:
// the transaction (lock, snapshot, run the operation, roll back on failure),
// the unlocked save and clear bodies those transactions call, and the
// persisted-revision read. The two Services differ only in their section
// name, the keys only they write, and how they read the persisted revision.
//
// The transactional paths hold the shared config lock
// ([`snapcast_setup::lock_config_at`]) across snapshot, save, and rollback:
// a rollback restores the whole `config.toml` it snapshotted, so a snapshot
// taken before the lock could revert a concurrent `[snapcast]` or display
// save that committed in between (PR 1091 review, 2026-12-03). The saves
// these transactions call are the unlocked bodies below — a second
// `lock_config_at` on the same file from this process would deadlock.

use super::{
    ConfigError, save::read_config_doc_if_present, save::write_setup_url_and_revision,
    snapcast_setup::lock_config_at, write_config_text_at,
};

/// The unlocked body of a Service's transactional setup save. The caller
/// holds the shared config lock (a [`transaction_at`] caller), so the save
/// below is inside its critical section — and the transactions call this
/// directly, because a second `lock_config_at` on the same file from this
/// process would deadlock.
///
/// `section_name` names the Service's table, `server_url` and `revision` are
/// the keys both Services write, and `write_rest` writes the keys only that
/// Service has. A section that is not a table is an error, never a panic.
pub(super) fn save_setup_unlocked_at<F>(
    config: &std::path::Path,
    section_name: &str,
    server_url: &str,
    revision: u64,
    write_rest: F,
) -> Result<(), ConfigError>
where
    F: FnOnce(&mut toml::map::Map<String, toml::Value>),
{
    let mut doc = read_doc_for_save(config)?;
    let table = doc.as_table_mut().ok_or_else(|| {
        ConfigError::lifecycle(format!("update {}: root is not a table", config.display()))
    })?;
    let section = table
        .entry(section_name.to_string())
        .or_insert_with(|| toml::Value::Table(toml::map::Map::new()))
        .as_table_mut()
        .ok_or_else(|| {
            ConfigError::lifecycle(format!(
                "update {}: {section_name} is not a table",
                config.display()
            ))
        })?;
    write_setup_url_and_revision(section, server_url, revision);
    write_rest(section);
    write_doc_at(config, &doc)
}

/// The unlocked body of a Service's transactional setup removal. The caller
/// holds the shared config lock, as [`save_setup_unlocked_at`]'s caller does.
/// The whole `[<section_name>]` table goes, any key it carried with it. A
/// Service whose table holds settings of its own removes them through
/// [`clear_setup_keys_unlocked_at`] instead.
pub(super) fn clear_setup_unlocked_at(
    config: &std::path::Path,
    section_name: &str,
) -> Result<(), ConfigError> {
    let Some(mut doc) = read_config_doc_if_present(config)? else {
        // Nothing to remove: a missing file stays a no-op.
        return Ok(());
    };
    let table = doc.as_table_mut().ok_or_else(|| {
        ConfigError::lifecycle(format!("update {}: root is not a table", config.display()))
    })?;
    table.remove(section_name);
    write_doc_at(config, &doc)
}

/// The unlocked body of a Service's transactional setup removal for a Service
/// whose table also carries settings the user chose: only the named setup
/// `keys` go, every other key and sub-table stays, and the table itself goes
/// only when nothing is left in it. Subsonic's `[subsonic.music]` settings
/// outlive the setup they were entered with, so a removal keeps them.
pub(super) fn clear_setup_keys_unlocked_at(
    config: &std::path::Path,
    section_name: &str,
    keys: &[&str],
) -> Result<(), ConfigError> {
    let Some(mut doc) = read_config_doc_if_present(config)? else {
        // Nothing to remove: a missing file stays a no-op.
        return Ok(());
    };
    let table = doc.as_table_mut().ok_or_else(|| {
        ConfigError::lifecycle(format!("update {}: root is not a table", config.display()))
    })?;
    let Some(section) = table.remove(section_name) else {
        return Ok(());
    };
    if let toml::Value::Table(mut section) = section {
        for key in keys {
            section.remove(*key);
        }
        if !section.is_empty() {
            table.insert(section_name.to_string(), toml::Value::Table(section));
        }
    }
    write_doc_at(config, &doc)
}

/// Read a config document for the setup save, which reports every failure as a
/// lifecycle error and reads an absent file as an empty document. The removal
/// keeps [`read_config_doc_if_present`]'s `io` and `parse` kinds.
fn read_doc_for_save(config: &std::path::Path) -> Result<toml::Value, ConfigError> {
    match std::fs::read_to_string(config) {
        Ok(text) => toml::from_str(&text).map_err(|error| {
            ConfigError::lifecycle(format!("parse {}: {error}", config.display()))
        }),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            Ok(toml::Value::Table(toml::map::Map::new()))
        }
        Err(error) => Err(ConfigError::lifecycle(format!(
            "read {}: {error}",
            config.display()
        ))),
    }
}

fn write_doc_at(config: &std::path::Path, doc: &toml::Value) -> Result<(), ConfigError> {
    let text = toml::to_string(doc).map_err(|error| {
        ConfigError::lifecycle(format!("serialize {}: {error}", config.display()))
    })?;
    write_config_text_at(config, &text)
}

/// Snapshot one file's bytes for a rollback. Both transactions restore the
/// whole `config.toml` and the whole secret file they snapshotted, so one copy
/// of the bytes-and-permissions handling serves both.
fn snapshot_file(path: &std::path::Path) -> Result<Option<Vec<u8>>, ConfigError> {
    match std::fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(ConfigError::lifecycle(format!(
            "read {} for rollback: {error}",
            path.display()
        ))),
    }
}

fn restore_file(
    path: &std::path::Path,
    bytes: Option<&[u8]>,
    secret_path: &std::path::Path,
) -> Result<(), ConfigError> {
    match bytes {
        Some(bytes) => {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let tmp = path.with_extension("rollback.tmp");
            std::fs::write(&tmp, bytes)?;
            #[cfg(unix)]
            if path == secret_path {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600))?;
            }
            Ok(std::fs::rename(tmp, path)?)
        }
        None => match std::fs::remove_file(path) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(ConfigError::from(error)),
        },
    }
}

/// Restore both snapshot files, keeping the reason the operation failed.
fn rollback(
    config: &std::path::Path,
    old_config: Option<&[u8]>,
    secret: &std::path::Path,
    old_secret: Option<&[u8]>,
    reason: ConfigError,
) -> Result<(), ConfigError> {
    let config_result = restore_file(config, old_config, secret).map_err(|error| error.to_string());
    let secret_result = restore_file(secret, old_secret, secret).map_err(|error| error.to_string());
    match (config_result, secret_result) {
        (Ok(()), Ok(())) => Err(reason),
        (config, secret) => Err(ConfigError::lifecycle(format!(
            "{reason}; rollback failed (config={config:?}, secret={secret:?})"
        ))),
    }
}

/// The path-injected transaction, the tests' seam: the production entry
/// points fix the shared config path and the Service's secret path; a test
/// injects its scratch paths.
pub(super) fn transaction_at<F>(
    config: &std::path::Path,
    secret: &std::path::Path,
    operation: F,
) -> Result<(), ConfigError>
where
    F: FnOnce(&std::path::Path, &std::path::Path) -> Result<(), ConfigError>,
{
    // One lock across snapshot, operation, and rollback (PR 1091 review,
    // 2026-12-03): a rollback restores the whole `config.toml` it
    // snapshotted, so a snapshot taken before the lock would revert a
    // concurrent `[snapcast]` or display save that committed between the
    // snapshot and the write. The lock is taken once; the operation must call
    // the unlocked save bodies ([`save_setup_unlocked_at`],
    // [`clear_setup_unlocked_at`]), because a second `lock_config_at` on the
    // same file from this process would deadlock.
    let _guard = lock_config_at(config)?;
    let old_config = snapshot_file(config)?;
    let old_secret = snapshot_file(secret)?;
    if let Err(error) = operation(config, secret) {
        return rollback(
            config,
            old_config.as_deref(),
            secret,
            old_secret.as_deref(),
            error,
        );
    }
    Ok(())
}

/// Compute the next persisted revision for a committed setup: `1` for a first
/// setup, otherwise one more than the revision `read_persisted` reports.
/// Distinct from the in-memory `SetupGeneration`; `service` names the Service
/// in the exhaustion error.
///
/// ponytail: read-modify-write is not atomic across processes. Safe in practice
/// because mbvd serializes via `administration_lock("abs")` and the bare-mode
/// TUI writes a disjoint (non-system) config file; add a cross-process lock if
/// concurrent same-file writers ever appear.
pub(super) fn next_revision<F>(service: &str, read_persisted: F) -> Result<u64, ConfigError>
where
    F: FnOnce() -> Result<Option<u64>, ConfigError>,
{
    match read_persisted()? {
        None => Ok(1),
        Some(revision) => revision
            .checked_add(1)
            .ok_or_else(|| ConfigError::lifecycle(format!("{service} setup revision exhausted"))),
    }
}
