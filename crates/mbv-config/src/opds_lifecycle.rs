// OPDS setup persistence and the transactional setup+secret write (change
// `add-opds-ebook-reader`, task 4.1). The transaction, snapshot, rollback, and
// unlocked bodies come from [`service_lifecycle`](super::service_lifecycle);
// the OPDS parts are its section name, the `username` it writes, its revision
// read, and the secret file it names — the OPDS catalog has no
// `mbv_queue::ServiceKind`, so it cannot use the per-Service secret path.

use super::{
    Config, ConfigError, OpdsSecret, OpdsSetup, config_path,
    credentials::{clear_opds_secret_result_at, save_opds_secret_at},
    opds_secret_path, parse_config,
    service_lifecycle::{
        clear_setup_keys_unlocked_at, next_revision, save_setup_unlocked_at, transaction_at,
    },
};
use std::path::Path;

/// The keys a committed OPDS setup owns in `[opds]`.
pub(crate) const OPDS_SETUP_KEYS: [&str; 3] = ["url", "username", "revision"];

/// The unlocked setup save the transaction in [`save_opds_setup`] calls while
/// it holds the lock.
pub(super) fn save_opds_setup_unlocked_at(
    setup: &OpdsSetup,
    path: &Path,
) -> Result<(), ConfigError> {
    if setup.server_url.trim().is_empty() {
        return Err(ConfigError::lifecycle("OPDS setup requires a server URL"));
    }
    if setup.username.trim().is_empty() {
        return Err(ConfigError::lifecycle("OPDS setup requires a username"));
    }
    save_setup_unlocked_at(path, "opds", &setup.server_url, setup.revision, |section| {
        section.insert(
            "username".to_string(),
            toml::Value::String(setup.username.clone()),
        );
    })
}

/// The unlocked setup removal, called under the same lock. `[opds]` holds no
/// settings of its own — the reader preferences live in `[reader]`, which a
/// removal deliberately keeps — so only the setup keys go and an unknown key
/// someone hand-added stays.
pub(super) fn clear_opds_setup_unlocked_at(path: &Path) -> Result<(), ConfigError> {
    clear_setup_keys_unlocked_at(path, "opds", &OPDS_SETUP_KEYS)
}

/// Compute the next persisted revision for a committed OPDS setup from the
/// `config.toml` at `config`. Distinct from the in-memory `SetupGeneration`.
///
/// The caller holds the shared config lock, so the revision read and the save
/// that supersedes it share one critical section: two writers cannot commit the
/// same revision. The read is the file at `config`, not `load_config`, which
/// the tests' injected paths cannot reach.
fn next_opds_revision_at(config: &Path) -> Result<u64, ConfigError> {
    next_revision("OPDS", || match std::fs::read_to_string(config) {
        Ok(text) => Ok(parse_config(&text)?.opds_setup.map(|setup| setup.revision)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(ConfigError::lifecycle(format!(
            "read {}: {error}",
            config.display()
        ))),
    })
}

/// Commit a validated OPDS candidate: the setup into `[opds]` in `config.toml`
/// and the password into the mode-0600 OPDS secret file, never into the config
/// file. `config` receives the committed setup, `revision` included.
///
/// The candidate validator must run before this boundary; this function only
/// owns durable setup/secret IO.
pub fn save_opds_setup(
    config: &mut Config,
    setup: OpdsSetup,
    password: &str,
) -> Result<(), ConfigError> {
    save_opds_setup_at(config, setup, password, &config_path(), &opds_secret_path())
}

pub(crate) fn save_opds_setup_at(
    config: &mut Config,
    setup: OpdsSetup,
    password: &str,
    path: &Path,
    secret: &Path,
) -> Result<(), ConfigError> {
    if password.is_empty() {
        return Err(ConfigError::lifecycle("OPDS setup requires a password"));
    }
    let mut setup = setup;
    transaction_at(path, secret, |config, secret| {
        setup.revision = next_opds_revision_at(config)?;
        save_opds_setup_unlocked_at(&setup, config)?;
        save_opds_secret_at(
            &OpdsSecret {
                password: password.to_string(),
            },
            secret,
        )
    })?;
    config.opds_setup = Some(setup);
    Ok(())
}

/// Remove the OPDS setup: the setup keys out of `[opds]` and the secret file.
/// Nothing else is touched — `[reader]` names no server item and survives a
/// removal.
pub fn remove_opds_setup(config: &mut Config) -> Result<(), ConfigError> {
    remove_opds_setup_at(config, &config_path(), &opds_secret_path())
}

pub(crate) fn remove_opds_setup_at(
    config: &mut Config,
    path: &Path,
    secret: &Path,
) -> Result<(), ConfigError> {
    transaction_at(path, secret, |config, secret| {
        clear_opds_setup_unlocked_at(config)?;
        clear_opds_secret_result_at(secret)
    })?;
    config.opds_setup = None;
    Ok(())
}
