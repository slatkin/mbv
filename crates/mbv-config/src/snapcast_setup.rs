// Snapcast setup persistence: save and removal of the `[snapcast]` table.
// There is no secret file — the Snapcast API is unauthenticated — so a save
// is one atomic config rewrite and needs no multi-file rollback.
//
// Two processes write the table — the GUI Client (preferences save) and the
// Owner daemon (play-here toggle) — so every read-modify-write here runs
// under an advisory `flock` on a lock file beside the config. Every other
// whole-doc `config.toml` writer takes the same lock — the settings, section,
// and display saves (`save`), and the Emby and Audiobookshelf setup saves,
// removals, and owner-state clear (`emby_admin`, `emby_lifecycle`,
// `audiobookshelf_lifecycle`) — so a whole-doc save never puts a
// `[snapcast]` table it read before one of these writes back over it (PR
// 1091 review, 2026-12-03). The Emby setup+secret transactions
// (`persist_emby_setup_and_secret_at`, `remove_emby_setup_and_secret`) hold
// the same lock across their snapshot and rollback too: a rollback restores
// the whole document it snapshotted, so a `[snapcast]` save committed
// between that snapshot and the write would otherwise be reverted with the
// rest (PR 1091 review, 2026-12-03). The lock file is a sidecar, not the config
// itself, because the config write is an atomic rename that replaces the
// file's inode mid-save; a lock held on that inode would not survive it.

use super::{
    ConfigError, Service, SnapcastSetup, config_path, parse::parse_services_section,
    parse::parse_snapcast_section, save::read_config_doc, write_config_text_at,
};
use nix::fcntl::{Flock, FlockArg};

/// The lock file beside the config: `config.toml.lock` in the same
/// directory.
fn lock_path(path: &std::path::Path) -> std::path::PathBuf {
    path.with_extension("toml.lock")
}

/// The advisory exclusive lock around one whole-doc `config.toml`
/// read-modify-write. Every writer shares this one lock file — the
/// `[snapcast]` paths here, the settings and section saves in `save`, and
/// the Emby, Audiobookshelf, and Subsonic setup writers (`emby_admin`,
/// `emby_lifecycle`, `audiobookshelf_lifecycle`, `subsonic_lifecycle`) — so a
/// whole-doc save
/// that read the file before a `[snapcast]` write commits waits instead of
/// putting the stale table back; the lock releases when the guard drops.
/// The lock file's directory is created, as the save itself would, so a
/// first-ever save works.
pub(crate) fn lock_config_at(path: &std::path::Path) -> Result<Flock<std::fs::File>, ConfigError> {
    let lock_path = lock_path(path);
    let file = open_lock_file(path)?;
    Flock::lock(file, FlockArg::LockExclusive)
        .map_err(|(_, error)| ConfigError::save(format!("lock {}: {error}", lock_path.display())))
}

/// [`lock_config_at`] without waiting: when another process holds the
/// shared config lock, the acquire fails at once with a `Save` error that
/// names the lock and its holder, instead of blocking the caller for as
/// long as that holder stays. The Owner's event loop uses it — a save held
/// open by a slow or hung process must never block the loop.
pub(crate) fn try_lock_config_at(
    path: &std::path::Path,
) -> Result<Flock<std::fs::File>, ConfigError> {
    let file = open_lock_file(path)?;
    Flock::lock(file, FlockArg::LockExclusiveNonblock).map_err(|(_, error)| {
        ConfigError::save(format!(
            "lock {}: {error} — another save holds the shared config lock",
            lock_path(path).display()
        ))
    })
}

/// Open (or create) the lock file beside `path`, as both lock acquires
/// share.
fn open_lock_file(path: &std::path::Path) -> Result<std::fs::File, ConfigError> {
    let lock_path = lock_path(path);
    if let Some(parent) = lock_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| {
            ConfigError::save(format!("create directory {}: {e}", parent.display()))
        })?;
    }
    std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&lock_path)
        .map_err(|e| ConfigError::save(format!("open {}: {e}", lock_path.display())))
}

/// Serialize and write a document one save or removal read and changed.
fn write_doc(doc: &toml::Value, path: &std::path::Path) -> Result<(), ConfigError> {
    let text = toml::to_string(doc)
        .map_err(|e| ConfigError::lifecycle(format!("serialize {}: {e}", path.display())))?;
    write_config_text_at(path, &text)
}

/// Write the `[snapcast]` table for `setup` into `table`, or remove it when
/// the setup is `None` or its host is empty. Keys inside the table the
/// config does not own are kept; the owned `snapclient_host`,
/// `snapclient_port`, `snapclient_player`, `snapclient_mixer`,
/// `snapclient_soundcard`, and `snapclient_latency_ms` keys are removed when
/// absent from the setup. The player is always written: it is the effective
/// value, so a record that names no player and one that names `pulse` save
/// the same table and raise no revision between them.
pub(crate) fn write_snapcast_table(
    table: &mut toml::map::Map<String, toml::Value>,
    setup: Option<&SnapcastSetup>,
) {
    let Some(setup) = setup.filter(|s| !s.host.trim().is_empty()) else {
        table.remove("snapcast");
        return;
    };
    if table.get("snapcast").is_some_and(|value| !value.is_table()) {
        table.remove("snapcast");
    }
    let section = table
        .entry("snapcast".to_string())
        .or_insert_with(|| toml::Value::Table(toml::map::Map::new()));
    let Some(section) = section.as_table_mut() else {
        return;
    };
    section.insert("host".to_string(), toml::Value::String(setup.host.clone()));
    section.insert(
        "port".to_string(),
        toml::Value::Integer(i64::from(setup.port)),
    );
    section.insert(
        "play_here".to_string(),
        toml::Value::Boolean(setup.play_here),
    );
    match &setup.snapclient_host {
        Some(host) => {
            section.insert(
                "snapclient_host".to_string(),
                toml::Value::String(host.clone()),
            );
        }
        None => {
            section.remove("snapclient_host");
        }
    }
    match setup.snapclient_port {
        Some(port) => {
            section.insert(
                "snapclient_port".to_string(),
                toml::Value::Integer(i64::from(port)),
            );
        }
        None => {
            section.remove("snapclient_port");
        }
    }
    section.insert(
        "snapclient_player".to_string(),
        toml::Value::String(setup.snapclient_player.as_str().to_string()),
    );
    match &setup.snapclient_mixer {
        Some(mixer) => {
            section.insert(
                "snapclient_mixer".to_string(),
                toml::Value::String(mixer.as_str().to_string()),
            );
        }
        None => {
            section.remove("snapclient_mixer");
        }
    }
    match &setup.snapclient_soundcard {
        Some(soundcard) => {
            section.insert(
                "snapclient_soundcard".to_string(),
                toml::Value::String(soundcard.clone()),
            );
        }
        None => {
            section.remove("snapclient_soundcard");
        }
    }
    match setup.snapclient_latency_ms {
        Some(latency) => {
            section.insert(
                "snapclient_latency_ms".to_string(),
                toml::Value::Integer(i64::from(latency)),
            );
        }
        None => {
            section.remove("snapclient_latency_ms");
        }
    }
    crate::snapcast_tls::write_snapcast_tls(section, setup.tls.as_ref());
    section.insert(
        "revision".to_string(),
        toml::Value::Integer(i64::try_from(setup.revision).unwrap_or(i64::MAX)),
    );
}

/// The committed `[snapcast]` record on disk, as the durable boundary holds
/// it. `Ok(None)` while the file or its table is absent — the setup is
/// removed. A parse failure is an error, not `None`: a malformed file must
/// not read as a removed setup.
pub fn committed_snapcast_setup() -> Result<Option<SnapcastSetup>, ConfigError> {
    committed_snapcast_setup_at(&config_path())
}

pub fn committed_snapcast_setup_at(
    path: &std::path::Path,
) -> Result<Option<SnapcastSetup>, ConfigError> {
    if !path.exists() {
        return Ok(None);
    }
    let doc = read_config_doc(path)?;
    Ok(parse_snapcast_section(doc.get("snapcast")))
}

/// The committed `[services]` enabled flag for `service` on disk (change
/// `per-source-settings-pages`, design D9). It sits beside the committed
/// `[snapcast]` read because the Owner's Snapclient decisions consult both:
/// the enabled flag has no ctrl message of its own, so the daemon reads it
/// from the same committed config the setup reread reads, and a flag the
/// user writes reaches the Owner exactly as a setup save does.
///
/// An absent file, table, or key is enabled, so a `config.toml` written
/// before the table existed keeps every Service on. A parse failure is an
/// error, not "enabled": the caller decides what an unreadable config means,
/// and an unreadable file must not silently decide a Service's state.
pub fn committed_service_enabled(service: Service) -> Result<bool, ConfigError> {
    committed_service_enabled_at(service, &config_path())
}

pub fn committed_service_enabled_at(
    service: Service,
    path: &std::path::Path,
) -> Result<bool, ConfigError> {
    if !path.exists() {
        return Ok(true);
    }
    let doc = read_config_doc(path)?;
    Ok(parse_services_section(doc.get("services")).enabled(service))
}

/// Persist the singleton Snapcast setup in the `[snapcast]` table while
/// preserving unrelated TOML sections and keys. Every save that changes the
/// record raises `revision` over the persisted one; a save whose content
/// matches the persisted record keeps its revision. Returns the persisted
/// record so the caller can reconcile its in-memory copy.
pub fn save_snapcast_setup(setup: &SnapcastSetup) -> Result<SnapcastSetup, ConfigError> {
    save_snapcast_setup_at(setup, &config_path())
}

pub fn save_snapcast_setup_at(
    setup: &SnapcastSetup,
    path: &std::path::Path,
) -> Result<SnapcastSetup, ConfigError> {
    let _guard = lock_config_at(path)?;
    save_snapcast_setup_locked(setup, path)
}

/// The save body without the lock: the caller holds it. The host check
/// lives here, so an update-path save is guarded too.
///
/// The saved record is normalized the way the parser normalizes it, so a
/// value that parses as absent can never be written back as present: the host
/// and the soundcard are trimmed, and an empty soundcard is `None`. Without
/// that, a record carrying `Some("")` would save a key the parser reads as
/// `None`, and every later save of the same record would see a content change
/// and raise `revision` again — a spurious Owner signal and child restart
/// each time.
fn save_snapcast_setup_locked(
    setup: &SnapcastSetup,
    path: &std::path::Path,
) -> Result<SnapcastSetup, ConfigError> {
    if setup.host.trim().is_empty() {
        return Err(ConfigError::lifecycle("Snapcast setup requires a host"));
    }
    let mut doc = read_config_doc(path)?;
    let table = doc.as_table_mut().ok_or_else(|| {
        ConfigError::lifecycle(format!("update {}: root is not a table", path.display()))
    })?;
    let existing = parse_snapcast_section(table.get("snapcast"));
    let mut persisted = setup.clone();
    persisted.host = setup.host.trim().to_string();
    persisted.snapclient_soundcard = setup
        .snapclient_soundcard
        .as_deref()
        .map(str::trim)
        .filter(|soundcard| !soundcard.is_empty())
        .map(String::from);
    persisted.revision = match &existing {
        None => persisted.revision.max(1),
        Some(existing) if existing.matches_content(&persisted) => existing.revision,
        Some(existing) => existing
            .revision
            .checked_add(1)
            .ok_or_else(|| ConfigError::lifecycle("Snapcast setup revision exhausted"))?,
    };
    write_snapcast_table(table, Some(&persisted));
    write_doc(&doc, path)?;
    Ok(persisted)
}

/// One serialized `[snapcast]` read-modify-write: the lock covers the
/// committed-record read, `apply`'s change, and the write as one step, so
/// a save or toggle from the other process lands on top of this one
/// instead of being clobbered by a copy read before the lock. `apply`
/// receives the committed record — `None` while the file or its table is
/// absent — and answers the next record; `None` removes the table, and
/// skips the write when nothing was there.
pub fn update_snapcast_setup(
    apply: impl FnOnce(Option<SnapcastSetup>) -> Option<SnapcastSetup>,
) -> Result<Option<SnapcastSetup>, ConfigError> {
    update_snapcast_setup_at(&config_path(), apply)
}

/// [`update_snapcast_setup`] without waiting for the shared config lock:
/// when another save holds it, the update fails at once with a `Save`
/// error naming the lock instead of blocking the caller for as long as
/// that holder stays. The Owner's event loop uses it for the Tray's
/// play-here toggle — a save held open by a slow or hung process is a
/// refusal there, never a wait.
pub fn try_update_snapcast_setup(
    apply: impl FnOnce(Option<SnapcastSetup>) -> Option<SnapcastSetup>,
) -> Result<Option<SnapcastSetup>, ConfigError> {
    try_update_snapcast_setup_at(&config_path(), apply)
}

pub fn update_snapcast_setup_at(
    path: &std::path::Path,
    apply: impl FnOnce(Option<SnapcastSetup>) -> Option<SnapcastSetup>,
) -> Result<Option<SnapcastSetup>, ConfigError> {
    let _guard = lock_config_at(path)?;
    update_snapcast_setup_locked(path, apply)
}

pub fn try_update_snapcast_setup_at(
    path: &std::path::Path,
    apply: impl FnOnce(Option<SnapcastSetup>) -> Option<SnapcastSetup>,
) -> Result<Option<SnapcastSetup>, ConfigError> {
    let _guard = try_lock_config_at(path)?;
    update_snapcast_setup_locked(path, apply)
}

/// The update body without the lock: the caller holds it. The whole
/// read-modify-write runs under the caller's lock, so a save or toggle
/// from the other process lands on top of it instead of being clobbered
/// by a copy read before the lock.
fn update_snapcast_setup_locked(
    path: &std::path::Path,
    apply: impl FnOnce(Option<SnapcastSetup>) -> Option<SnapcastSetup>,
) -> Result<Option<SnapcastSetup>, ConfigError> {
    let existing = committed_snapcast_setup_at(path)?;
    let had_record = existing.is_some();
    if let Some(setup) = apply(existing) {
        save_snapcast_setup_locked(&setup, path).map(Some)
    } else {
        // Nothing to remove when no record was read — or the file was
        // deleted while the update ran.
        if had_record && path.exists() {
            remove_snapcast_setup_locked(path)?;
        }
        Ok(None)
    }
}

/// Remove the `[snapcast]` table, preserving every other section and key.
/// A missing file is already removed.
pub fn remove_snapcast_setup() -> Result<(), ConfigError> {
    remove_snapcast_setup_at(&config_path())
}

pub fn remove_snapcast_setup_at(path: &std::path::Path) -> Result<(), ConfigError> {
    let _guard = lock_config_at(path)?;
    if !path.exists() {
        return Ok(());
    }
    remove_snapcast_setup_locked(path)
}

/// The removal body without the lock: the caller holds it, and the file
/// exists.
fn remove_snapcast_setup_locked(path: &std::path::Path) -> Result<(), ConfigError> {
    let mut doc = read_config_doc(path)?;
    let table = doc.as_table_mut().ok_or_else(|| {
        ConfigError::lifecycle(format!("update {}: root is not a table", path.display()))
    })?;
    table.remove("snapcast");
    write_doc(&doc, path)
}
