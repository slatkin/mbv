use super::{
    ConfigError, EmbySetup, QueueState, ServiceKind, cache_dir, config_path,
    library_position_state_path, persist_emby_setup_and_secret, queue_state_path,
    save::read_config_doc_if_present, save_queue_state, service_secret_path, token_cache_path,
    write_config_text_at,
};

/// A restorable snapshot of the files owned by Emby setup administration.
///
/// The bytes are retained rather than decoded and reconstructed so a failed
/// replacement restores unrelated configuration and unknown future fields
/// exactly as they were.
#[derive(Clone, Debug, Default)]
pub struct EmbyOwnedStateSnapshot {
    queue: Option<Vec<u8>>,
    library_positions: Option<Vec<u8>>,
    config: Option<Vec<u8>>,
    legacy_token: Option<Vec<u8>>,
    secret: Option<Vec<u8>>,
    image_cache: Vec<(String, Vec<u8>)>,
}

fn snapshot_file(path: &std::path::Path) -> Result<Option<Vec<u8>>, ConfigError> {
    match std::fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(ConfigError::lifecycle(format!("read owner state: {error}"))),
    }
}

/// Capture Emby-owned local state before a different-server replacement.
pub fn snapshot_emby_owned_state() -> Result<EmbyOwnedStateSnapshot, ConfigError> {
    Ok(EmbyOwnedStateSnapshot {
        queue: snapshot_file(&queue_state_path())?,
        library_positions: snapshot_file(&library_position_state_path())?,
        config: snapshot_file(&config_path())?,
        legacy_token: snapshot_file(&token_cache_path())?,
        secret: snapshot_file(&service_secret_path(ServiceKind::Emby))?,
        image_cache: snapshot_emby_image_cache()?,
    })
}

fn restore_file(path: &std::path::Path, bytes: Option<&[u8]>) -> Result<(), ConfigError> {
    match bytes {
        Some(bytes) => {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).map_err(|error| {
                    ConfigError::lifecycle(format!("restore owner state: {error}"))
                })?;
            }
            let tmp = path.with_extension("restore.tmp");
            std::fs::write(&tmp, bytes)
                .map_err(|error| ConfigError::lifecycle(format!("restore owner state: {error}")))?;
            std::fs::rename(&tmp, path)
                .map_err(|error| ConfigError::lifecycle(format!("restore owner state: {error}")))
        }
        None => match std::fs::remove_file(path) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(ConfigError::lifecycle(format!(
                "restore owner state: {error}"
            ))),
        },
    }
}

/// Restore a snapshot after cleanup or persistence failed.
pub fn restore_emby_owned_state(snapshot: &EmbyOwnedStateSnapshot) -> Result<(), ConfigError> {
    restore_file(&queue_state_path(), snapshot.queue.as_deref())?;
    restore_file(
        &library_position_state_path(),
        snapshot.library_positions.as_deref(),
    )?;
    restore_file(&config_path(), snapshot.config.as_deref())?;
    restore_file(&token_cache_path(), snapshot.legacy_token.as_deref())?;
    restore_file(
        &service_secret_path(ServiceKind::Emby),
        snapshot.secret.as_deref(),
    )?;
    restore_emby_image_cache(&snapshot.image_cache)
}

/// Clear only state whose identity belongs to Emby. Feed and other Service
/// queue entries remain in the persisted queue snapshot.
pub fn clear_emby_owned_state() -> Result<(), ConfigError> {
    if let Some(bytes) = snapshot_file(&queue_state_path())? {
        let state: QueueState = serde_json::from_slice(&bytes)
            .map_err(|error| ConfigError::lifecycle(format!("parse Emby queue state: {error}")))?;
        save_queue_state(&state.without_emby())?;
    }

    for path in [token_cache_path(), library_position_state_path()] {
        match std::fs::remove_file(&path) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err(ConfigError::lifecycle(format!(
                    "remove Emby-owned state: {error}"
                )));
            }
        }
    }

    let config = config_path();
    // The lock is taken before the read and held across the write, so this
    // whole read-modify-write is one critical section, as every whole-doc
    // writer's is (`snapcast_setup`'s module doc): a concurrent `[snapcast]`
    // save commits before this removal reads or after it writes — never in
    // between, where this rename would put the document read here back over
    // that save (PR 1091 review, 2026-12-03).
    let _guard = crate::snapcast_setup::lock_config_at(&config)?;
    // A missing file stays a no-op: there is no `[library_routes]` to remove.
    if let Some(mut document) = read_config_doc_if_present(&config)? {
        let Some(table) = document.as_table_mut() else {
            return Err(ConfigError::lifecycle("owner configuration is not a table"));
        };
        table.remove("library_routes");
        let text = toml::to_string(&document).map_err(|error| {
            ConfigError::lifecycle(format!("serialize owner configuration: {error}"))
        })?;
        write_config_text_at(&config, &text)
            .map_err(|error| ConfigError::lifecycle(error.to_string()))?;
    }
    remove_emby_image_cache();
    Ok(())
}

fn remove_emby_image_cache() {
    let cache = image_cache_dir();
    let Ok(entries) = std::fs::read_dir(cache) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if is_emby_cache(&name) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

fn image_cache_dir() -> std::path::PathBuf {
    cache_dir().join("images")
}

fn is_emby_cache(name: &str) -> bool {
    !name.starts_with("audiobookshelf_")
}

fn snapshot_emby_image_cache() -> Result<Vec<(String, Vec<u8>)>, ConfigError> {
    let Ok(entries) = std::fs::read_dir(image_cache_dir()) else {
        return Ok(Vec::new());
    };
    entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            is_emby_cache(&name).then(|| {
                std::fs::read(entry.path())
                    .map(|bytes| (name, bytes))
                    .map_err(|error| {
                        ConfigError::lifecycle(format!("read Emby image cache: {error}"))
                    })
            })
        })
        .collect()
}

fn restore_emby_image_cache(snapshot: &[(String, Vec<u8>)]) -> Result<(), ConfigError> {
    let dir = image_cache_dir();
    std::fs::create_dir_all(&dir)
        .map_err(|error| ConfigError::lifecycle(format!("restore Emby image cache: {error}")))?;
    remove_emby_image_cache();
    for (name, bytes) in snapshot {
        std::fs::write(dir.join(name), bytes).map_err(|error| {
            ConfigError::lifecycle(format!("restore Emby image cache: {error}"))
        })?;
    }
    Ok(())
}

/// Commit a validated credential exchange over `existing`: the next revision,
/// with the previous server's owned state cleared when the server changes.
pub fn commit_emby_setup(
    existing: Option<&EmbySetup>,
    server_url: String,
    user_id: String,
    username: String,
    token: &str,
) -> Result<EmbySetup, ConfigError> {
    let mut setup = EmbySetup::new(server_url, user_id).with_username(username);
    setup.revision = match existing {
        None => 1,
        Some(old) => old
            .revision
            .checked_add(1)
            .ok_or_else(|| ConfigError::admin("the Emby setup revision is exhausted"))?,
    };
    if existing.is_none_or(|old| old.server_url == setup.server_url) {
        persist_emby_setup_and_secret(&setup, token)?;
    } else {
        replace_emby_setup_and_secret(&setup, token)?;
    }
    Ok(setup)
}

/// Clear Emby-owned state and then commit a validated setup. The existing
/// setup/secret transaction snapshots both durable halves; this outer seam
/// adds the owner-state snapshot and rollback required for replacement.
pub fn replace_emby_setup_and_secret(setup: &EmbySetup, token: &str) -> Result<(), ConfigError> {
    let snapshot = snapshot_emby_owned_state()?;
    if let Err(error) = clear_emby_owned_state() {
        return restore_after_failure(error, &snapshot);
    }
    match persist_emby_setup_and_secret(setup, token) {
        Ok(()) => Ok(()),
        Err(error) => restore_after_failure(error, &snapshot),
    }
}

fn restore_after_failure(
    error: ConfigError,
    snapshot: &EmbyOwnedStateSnapshot,
) -> Result<(), ConfigError> {
    match restore_emby_owned_state(snapshot) {
        Ok(()) => Err(error),
        Err(restore_error) => Err(ConfigError::lifecycle(format!(
            "{error}; owner-state rollback failed: {restore_error}"
        ))),
    }
}
