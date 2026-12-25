//! The `[opds]` setup table and the `[reader]` display preferences (change
//! `add-opds-ebook-reader`, design D3).
use super::{remove_setup_keys, section, write_setup_url_and_revision};
use crate::{Config, opds_lifecycle::OPDS_SETUP_KEYS};

/// The `[opds]` table: the setup's URL, username, and revision. Without a
/// setup only the setup keys go, as a removal leaves them.
pub(super) fn write_opds_section(table: &mut toml::map::Map<String, toml::Value>, cfg: &Config) {
    let setup = cfg
        .opds_setup
        .as_ref()
        .filter(|setup| !setup.server_url.is_empty());
    let Some(setup) = setup else {
        remove_setup_keys(table, "opds", &OPDS_SETUP_KEYS);
        return;
    };
    let opds = section(table, "opds");
    write_setup_url_and_revision(opds, &setup.server_url, setup.revision);
    opds.insert(
        "username".to_string(),
        toml::Value::String(setup.username.clone()),
    );
}

/// `[reader]`: written in full like `[panel]`, so the reading preferences are
/// explicit in the file and a `config.toml` that never had the table reads them
/// back as its defaults. Nothing here names the catalog, so an OPDS removal —
/// which touches `[opds]` only — keeps them.
pub(super) fn write_reader_section(table: &mut toml::map::Map<String, toml::Value>, cfg: &Config) {
    let reader = cfg.reader.clamped();
    let reader_table = section(table, "reader");
    reader_table.insert(
        "epub_font_size_px".to_string(),
        toml::Value::Integer(i64::from(reader.epub_font_size_px)),
    );
    reader_table.insert(
        "epub_theme".to_string(),
        toml::Value::String(reader.epub_theme.as_str().to_string()),
    );
    reader_table.insert(
        "page_fit_mode".to_string(),
        toml::Value::String(reader.page_fit_mode.as_str().to_string()),
    );
    reader_table.insert(
        "page_zoom_percent".to_string(),
        toml::Value::Integer(i64::from(reader.page_zoom_percent)),
    );
}
