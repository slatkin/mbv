// Subsonic setup persistence and the transactional setup+secret writes
// (change `add-subsonic-service`, task 4.3). The transaction, snapshot,
// rollback, and unlocked bodies come from
// [`service_lifecycle`](super::service_lifecycle); the Subsonic parts are its
// section name, the `username` it writes, and its revision read.

use super::{
    ConfigError, ServiceKind, SubsonicSetup, clear_service_secret_result, config_path,
    parse_config, save_service_secret_at,
    service_lifecycle::{
        clear_setup_keys_unlocked_at, next_revision, save_setup_unlocked_at, transaction_at,
    },
    service_secret_path,
};

/// The keys a committed Subsonic setup owns in `[subsonic]`. A removal and a
/// settings save without a setup drop exactly these, so `[subsonic.music]`,
/// which holds the user's own library settings, survives both.
pub(crate) const SUBSONIC_SETUP_KEYS: [&str; 3] = ["url", "username", "revision"];

/// The unlocked setup save the transaction in [`subsonic_transaction`] calls
/// while it holds the lock. Only the setup's own keys are written:
/// `[subsonic.music]` belongs to the settings save, and a repair must not
/// drop it.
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
    save_setup_unlocked_at(
        path,
        "subsonic",
        &setup.server_url,
        setup.revision,
        |section| {
            section.insert(
                "username".to_string(),
                toml::Value::String(setup.username.clone()),
            );
        },
    )
}

/// The unlocked setup removal, called under the same lock. Only the setup keys
/// go: `[subsonic.music]` holds the user's levels and aggregation, which the
/// next setup reads again. Dropping them made a re-setup fall back to the
/// album-only layout under `Unknown Artist`.
pub(super) fn clear_subsonic_setup_unlocked_at(path: &std::path::Path) -> Result<(), ConfigError> {
    clear_setup_keys_unlocked_at(path, "subsonic", &SUBSONIC_SETUP_KEYS)
}

pub(super) fn subsonic_transaction<F>(operation: F) -> Result<(), ConfigError>
where
    F: FnOnce(&std::path::Path, &std::path::Path) -> Result<(), ConfigError>,
{
    transaction_at(
        &config_path(),
        &service_secret_path(ServiceKind::Subsonic),
        operation,
    )
}

/// Compute the next persisted revision for a committed Subsonic setup from the
/// `config.toml` at `config`. Distinct from the in-memory `SetupGeneration`.
///
/// The caller holds the shared config lock ([`subsonic_transaction`]), so the
/// revision read and the save that supersedes it share one critical section:
/// two writers cannot commit the same revision. The read is the file at
/// `config`, not `load_config`, which the tests' injected paths cannot reach.
fn next_subsonic_revision_at(config: &std::path::Path) -> Result<u64, ConfigError> {
    next_revision("Subsonic", || match std::fs::read_to_string(config) {
        Ok(text) => Ok(parse_config(&text)?
            .subsonic_setup
            .map(|setup| setup.revision)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(ConfigError::lifecycle(format!(
            "read {}: {error}",
            config.display()
        ))),
    })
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
