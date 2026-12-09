// Audiobookshelf setup persistence and the transactional setup+secret writes.
// The transaction, snapshot, rollback, and unlocked bodies come from
// [`service_lifecycle`](super::service_lifecycle); the Audiobookshelf parts
// are its section name, the keys it drops, and its revision read.

use super::{
    AudiobookshelfSetup, ConfigError, ServiceKind, clear_service_secret_result, config_path,
    load_config, save_service_secret_at,
    service_lifecycle::{
        clear_setup_unlocked_at, next_revision, save_setup_unlocked_at, transaction_at,
    },
    service_secret_path,
};

/// The unlocked setup save the transaction in [`audiobookshelf_transaction`]
/// calls while it holds the lock.
pub(super) fn save_audiobookshelf_setup_unlocked_at(
    setup: &AudiobookshelfSetup,
    path: &std::path::Path,
) -> Result<(), ConfigError> {
    if setup.server_url.trim().is_empty() {
        return Err(ConfigError::lifecycle(
            "Audiobookshelf setup requires a server URL",
        ));
    }
    save_setup_unlocked_at(
        path,
        "audiobookshelf",
        &setup.server_url,
        setup.revision,
        |section| {
            // The API key and the user id live in the secret file and the
            // Emby-shaped store, never here: a setup save drops any copy an
            // older config carried.
            section.remove("api_key");
            section.remove("user_id");
        },
    )
}

/// The unlocked setup removal, called under the same lock.
pub(super) fn clear_audiobookshelf_setup_unlocked_at(
    path: &std::path::Path,
) -> Result<(), ConfigError> {
    clear_setup_unlocked_at(path, "audiobookshelf")
}

pub(super) fn audiobookshelf_transaction<F>(operation: F) -> Result<(), ConfigError>
where
    F: FnOnce(&std::path::Path, &std::path::Path) -> Result<(), ConfigError>,
{
    transaction_at(
        &config_path(),
        &service_secret_path(ServiceKind::Audiobookshelf),
        operation,
    )
}

/// Compute the next persisted revision for a committed Audiobookshelf setup:
/// `1` for a first setup, otherwise one more than the currently persisted
/// revision. Distinct from the in-memory `SetupGeneration`. Read from the
/// loaded config, as it always has been.
fn next_audiobookshelf_revision() -> Result<u64, ConfigError> {
    next_revision("Audiobookshelf", || {
        Ok(load_config()
            .ok()
            .and_then(|config| config.audiobookshelf_setup)
            .map(|setup| setup.revision))
    })
}

/// Commit a validated Audiobookshelf candidate. The candidate validator must
/// run before this boundary; this function only owns durable setup/secret IO.
/// Returns the committed revision so callers can reconcile a running owner.
pub fn persist_audiobookshelf_setup_and_secret(
    setup: &AudiobookshelfSetup,
    api_key: &str,
) -> Result<u64, ConfigError> {
    if api_key.trim().is_empty() {
        return Err(ConfigError::lifecycle(
            "Audiobookshelf setup requires an API key",
        ));
    }
    let revision = next_audiobookshelf_revision()?;
    let mut setup = setup.clone();
    setup.revision = revision;
    audiobookshelf_transaction(|config, secret| {
        save_audiobookshelf_setup_unlocked_at(&setup, config)?;
        save_service_secret_at(api_key, secret)
    })?;
    Ok(revision)
}

/// Remove Audiobookshelf files without touching Emby, Feeds, or control state.
pub fn remove_audiobookshelf_setup_and_secret() -> Result<(), ConfigError> {
    remove_audiobookshelf_setup_and_secret_with_owned_state(
        || -> Result<(), ConfigError> { Ok(()) },
        || {},
    )
}

pub fn remove_audiobookshelf_setup_and_secret_with_owned_state<C, R, E>(
    clear_owned_state: C,
    restore_owned_state: R,
) -> Result<(), ConfigError>
where
    C: FnOnce() -> Result<(), E>,
    E: std::fmt::Display,
    R: FnOnce(),
{
    let result = audiobookshelf_transaction(|config, _secret| {
        clear_audiobookshelf_setup_unlocked_at(config)?;
        clear_service_secret_result(ServiceKind::Audiobookshelf).map_err(|error| {
            ConfigError::lifecycle(format!("remove Audiobookshelf secret: {error}"))
        })?;
        clear_owned_state().map_err(|error| ConfigError::lifecycle(error.to_string()))
    });
    if result.is_err() {
        restore_owned_state();
    }
    result
}

/// Replacement/removal seam for Audiobookshelf-owned local state. Cleanup is
/// deliberately between clearing the old durable setup and committing a new
/// one, and its rollback callback restores the owned state if persistence fails.
pub fn replace_audiobookshelf_setup_and_secret<C, R, E>(
    setup: &AudiobookshelfSetup,
    api_key: &str,
    clear_owned_state: C,
    restore_owned_state: R,
) -> Result<u64, ConfigError>
where
    C: FnOnce() -> Result<(), E>,
    E: std::fmt::Display,
    R: FnOnce(),
{
    let revision = next_audiobookshelf_revision()?;
    let mut setup = setup.clone();
    setup.revision = revision;
    let result = audiobookshelf_transaction(|config, secret| {
        clear_audiobookshelf_setup_unlocked_at(config)?;
        clear_service_secret_result(ServiceKind::Audiobookshelf).map_err(|error| {
            ConfigError::lifecycle(format!("remove Audiobookshelf secret: {error}"))
        })?;
        clear_owned_state().map_err(|error| ConfigError::lifecycle(error.to_string()))?;
        save_audiobookshelf_setup_unlocked_at(&setup, config)?;
        save_service_secret_at(api_key, secret)
    });
    if result.is_err() {
        restore_owned_state();
    }
    result.map(|()| revision)
}
