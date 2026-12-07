// Subsonic setup persistence and the transactional setup+secret writes
// (change `add-subsonic-service`, task 4.3). The shape is
// [`audiobookshelf_lifecycle`](super::audiobookshelf_lifecycle)'s.
//
// The transactional paths hold the shared config lock
// ([`snapcast_setup::lock_config_at`]) across snapshot, save, and rollback:
// a rollback restores the whole `config.toml` it snapshotted, so a snapshot
// taken before the lock could revert a concurrent `[snapcast]` or display
// save that committed in between (PR 1091 review, 2026-12-03). The saves
// these transactions call are the unlocked bodies below — a second
// `lock_config_at` on the same file from this process would deadlock. The
// snapshot, restore, and rollback helpers are the Audiobookshelf pair's:
// they take paths and bytes, and one copy of the 0600 restore keeps the
// secret handling in one place.

use super::{
    ConfigError, ServiceKind, SubsonicSetup, audiobookshelf_lifecycle::rollback,
    audiobookshelf_lifecycle::snapshot_file, clear_service_secret_result, config_path,
    parse_config, save::read_config_doc_if_present, save_service_secret_at, service_secret_path,
    snapcast_setup::lock_config_at, write_config_text_at,
};

/// The unlocked body of the transactional Subsonic setup save. The caller
/// holds the shared config lock (the transaction in
/// [`subsonic_transaction_at`]), so the save below is inside its critical
/// section — and the transactions call this directly, because a second
/// `lock_config_at` on the same file from this process would deadlock.
///
/// Only the setup's own keys are written: `[subsonic.music]` belongs to the
/// settings save, and a repair must not drop it.
pub(super) fn save_subsonic_setup_unlocked_at(
    setup: &SubsonicSetup,
    path: &std::path::Path,
) -> Result<(), ConfigError> {
    if setup.server_url.trim().is_empty() {
        return Err(ConfigError::lifecycle(
            "Subsonic setup requires a server URL",
        ));
    }
    if setup.username.trim().is_empty() {
        return Err(ConfigError::lifecycle("Subsonic setup requires a username"));
    }
    let mut doc: toml::Value = match std::fs::read_to_string(path) {
        Ok(text) => toml::from_str(&text).map_err(|error| {
            ConfigError::lifecycle(format!("parse {}: {error}", path.display()))
        })?,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            toml::Value::Table(toml::map::Map::new())
        }
        Err(error) => {
            return Err(ConfigError::lifecycle(format!(
                "read {}: {error}",
                path.display()
            )));
        }
    };
    let table = doc.as_table_mut().ok_or_else(|| {
        ConfigError::lifecycle(format!("update {}: root is not a table", path.display()))
    })?;
    let section = table
        .entry("subsonic")
        .or_insert_with(|| toml::Value::Table(toml::map::Map::new()))
        .as_table_mut()
        .ok_or_else(|| {
            ConfigError::lifecycle(format!(
                "update {}: subsonic is not a table",
                path.display()
            ))
        })?;
    section.insert("url".into(), toml::Value::String(setup.server_url.clone()));
    section.insert(
        "username".into(),
        toml::Value::String(setup.username.clone()),
    );
    section.insert(
        "revision".into(),
        toml::Value::Integer(i64::try_from(setup.revision).unwrap_or(i64::MAX)),
    );
    let text = toml::to_string(&doc).map_err(|error| {
        ConfigError::lifecycle(format!("serialize {}: {error}", path.display()))
    })?;
    write_config_text_at(path, &text)
}

/// The unlocked body of the transactional Subsonic setup removal. The caller
/// holds the shared config lock, as
/// [`save_subsonic_setup_unlocked_at`]'s caller does. The whole `[subsonic]`
/// table goes, `[subsonic.music]` with it: those settings describe a library
/// that no stored setup can reach.
pub(super) fn clear_subsonic_setup_unlocked_at(path: &std::path::Path) -> Result<(), ConfigError> {
    let Some(mut doc) = read_config_doc_if_present(path)? else {
        // Nothing to remove: a missing file stays a no-op.
        return Ok(());
    };
    let table = doc.as_table_mut().ok_or_else(|| {
        ConfigError::lifecycle(format!("update {}: root is not a table", path.display()))
    })?;
    table.remove("subsonic");
    let text = toml::to_string(&doc).map_err(|error| {
        ConfigError::lifecycle(format!("serialize {}: {error}", path.display()))
    })?;
    write_config_text_at(path, &text)
}

pub(super) fn subsonic_transaction<F>(operation: F) -> Result<(), ConfigError>
where
    F: FnOnce(&std::path::Path, &std::path::Path) -> Result<(), ConfigError>,
{
    let config = config_path();
    let secret = service_secret_path(ServiceKind::Subsonic);
    subsonic_transaction_at(&config, &secret, operation)
}

/// The path-injected transaction, the tests' seam: the production entry
/// points fix the shared config path and the Subsonic secret path; a test
/// injects its scratch paths. The shared shape of the Subsonic lifecycle
/// entry points.
pub(super) fn subsonic_transaction_at<F>(
    config: &std::path::Path,
    secret: &std::path::Path,
    operation: F,
) -> Result<(), ConfigError>
where
    F: FnOnce(&std::path::Path, &std::path::Path) -> Result<(), ConfigError>,
{
    // One lock across snapshot, operation, and rollback: a rollback restores
    // the whole `config.toml` it snapshotted, so a snapshot taken before the
    // lock would revert a concurrent `[snapcast]` or display save that
    // committed between the snapshot and the write. The operation must call
    // the unlocked save bodies ([`save_subsonic_setup_unlocked_at`],
    // [`clear_subsonic_setup_unlocked_at`]), because a second
    // `lock_config_at` on the same file from this process would deadlock.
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

/// Compute the next persisted revision for a committed Subsonic setup from the
/// `config.toml` at `config`: `1` for a first setup, otherwise one more than
/// the persisted revision. Distinct from the in-memory `SetupGeneration`.
///
/// The caller holds the shared config lock ([`subsonic_transaction_at`]), so
/// the revision read and the save that supersedes it share one critical
/// section: two writers cannot commit the same revision. The read is the
/// file at `config`, not `load_config`, which the tests' injected paths
/// cannot reach.
fn next_subsonic_revision_at(config: &std::path::Path) -> Result<u64, ConfigError> {
    let revision = match std::fs::read_to_string(config) {
        Ok(text) => parse_config(&text)?
            .subsonic_setup
            .map(|setup| setup.revision),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => {
            return Err(ConfigError::lifecycle(format!(
                "read {}: {error}",
                config.display()
            )));
        }
    };
    match revision {
        None => Ok(1),
        Some(revision) => revision
            .checked_add(1)
            .ok_or_else(|| ConfigError::lifecycle("Subsonic setup revision exhausted")),
    }
}

/// Commit a validated Subsonic candidate. The candidate validator must run
/// before this boundary; this function only owns durable setup/secret IO.
/// Returns the committed revision so callers can reconcile a running owner.
pub fn persist_subsonic_setup_and_secret(
    setup: &SubsonicSetup,
    password: &str,
) -> Result<u64, ConfigError> {
    if password.is_empty() {
        return Err(ConfigError::lifecycle("Subsonic setup requires a password"));
    }
    let mut setup = setup.clone();
    subsonic_transaction(|config, secret| {
        setup.revision = next_subsonic_revision_at(config)?;
        save_subsonic_setup_unlocked_at(&setup, config)?;
        save_service_secret_at(password, secret)
    })?;
    Ok(setup.revision)
}

/// Remove Subsonic files without touching Emby, Feeds, or control state.
pub fn remove_subsonic_setup_and_secret() -> Result<(), ConfigError> {
    remove_subsonic_setup_and_secret_with_owned_state(
        || -> Result<(), ConfigError> { Ok(()) },
        || {},
    )
}

pub fn remove_subsonic_setup_and_secret_with_owned_state<C, R, E>(
    clear_owned_state: C,
    restore_owned_state: R,
) -> Result<(), ConfigError>
where
    C: FnOnce() -> Result<(), E>,
    E: std::fmt::Display,
    R: FnOnce(),
{
    let result = subsonic_transaction(|config, _secret| {
        clear_subsonic_setup_unlocked_at(config)?;
        clear_service_secret_result(ServiceKind::Subsonic)
            .map_err(|error| ConfigError::lifecycle(format!("remove Subsonic secret: {error}")))?;
        clear_owned_state().map_err(|error| ConfigError::lifecycle(error.to_string()))
    });
    if result.is_err() {
        restore_owned_state();
    }
    result
}

/// Replacement/removal seam for Subsonic-owned local state. Cleanup is
/// deliberately between clearing the old durable setup and committing a new
/// one, and its rollback callback restores the owned state if persistence
/// fails.
pub fn replace_subsonic_setup_and_secret<C, R, E>(
    setup: &SubsonicSetup,
    password: &str,
    clear_owned_state: C,
    restore_owned_state: R,
) -> Result<u64, ConfigError>
where
    C: FnOnce() -> Result<(), E>,
    E: std::fmt::Display,
    R: FnOnce(),
{
    if password.is_empty() {
        return Err(ConfigError::lifecycle("Subsonic setup requires a password"));
    }
    let mut setup = setup.clone();
    let result = subsonic_transaction(|config, secret| {
        setup.revision = next_subsonic_revision_at(config)?;
        clear_subsonic_setup_unlocked_at(config)?;
        clear_service_secret_result(ServiceKind::Subsonic)
            .map_err(|error| ConfigError::lifecycle(format!("remove Subsonic secret: {error}")))?;
        clear_owned_state().map_err(|error| ConfigError::lifecycle(error.to_string()))?;
        save_subsonic_setup_unlocked_at(&setup, config)?;
        save_service_secret_at(password, secret)
    });
    if result.is_err() {
        restore_owned_state();
    }
    result.map(|()| setup.revision)
}
