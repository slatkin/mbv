// Snapcast setup persistence: save and removal of the `[snapcast]` table.
// There is no secret file — the Snapcast API is unauthenticated — so a save
// is one atomic config rewrite and needs no multi-file rollback.

use super::{
    ConfigError, SnapcastSetup, config_path, parse::parse_snapcast_section, save::read_config_doc,
    write_config_text_at,
};

/// Serialize and write a document one save or removal read and changed.
fn write_doc(doc: &toml::Value, path: &std::path::Path) -> Result<(), ConfigError> {
    let text = toml::to_string(doc)
        .map_err(|e| ConfigError::lifecycle(format!("serialize {}: {e}", path.display())))?;
    write_config_text_at(path, &text)
}

/// Write the `[snapcast]` table for `setup` into `table`, or remove it when
/// the setup is `None` or its host is empty. Keys inside the table the
/// config does not own are kept; the owned `snapclient_host`/
/// `snapclient_port` keys are removed when absent from the setup.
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

/// Remove the `[snapcast]` table, preserving every other section and key.
/// A missing file is already removed.
pub fn remove_snapcast_setup() -> Result<(), ConfigError> {
    remove_snapcast_setup_at(&config_path())
}

pub fn remove_snapcast_setup_at(path: &std::path::Path) -> Result<(), ConfigError> {
    if !path.exists() {
        return Ok(());
    }
    let mut doc = read_config_doc(path)?;
    let table = doc.as_table_mut().ok_or_else(|| {
        ConfigError::lifecycle(format!("update {}: root is not a table", path.display()))
    })?;
    table.remove("snapcast");
    write_doc(&doc, path)
}
