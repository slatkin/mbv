use super::{Config, ConfigError, LibraryAggregation, Service, config_path};
use crate::atomic_replace::write_bytes_atomically;
use crate::snapcast_setup::lock_config_at;

mod setup;
mod subsonic;

pub(crate) use setup::write_setup_url_and_revision;
use subsonic::write_subsonic_section;

pub(super) fn read_config_doc(path: &std::path::Path) -> Result<toml::Value, ConfigError> {
    Ok(read_config_doc_if_present(path)?.unwrap_or_else(empty_doc))
}

/// Rewrite the whole document at `path`, letting `edit` change its root table.
///
/// The shared config lock is held across the whole read-modify-write, so a save
/// from another process commits before this read or after this write — never in
/// between, where the stale document read here would put every other table back
/// over it.
pub(super) fn rewrite_config_doc_at(
    path: &std::path::Path,
    edit: impl FnOnce(&mut toml::map::Map<String, toml::Value>),
) -> Result<(), ConfigError> {
    let _guard = lock_config_at(path)?;
    let mut doc = read_config_doc(path)?;
    let Some(table) = doc.as_table_mut() else {
        return Err(ConfigError::save(format!(
            "update {}: root is not a table",
            path.display()
        )));
    };
    edit(table);
    let text = toml::to_string(&doc)
        .map_err(|e| ConfigError::save(format!("serialize {}: {e}", path.display())))?;
    write_config_text_at(path, &text)
}

/// [`read_config_doc`] for the removal paths: an absent file is `None` rather
/// than an empty document, because a removal with nothing to remove writes
/// nothing — it must not create the config file to take a table out of it.
pub(super) fn read_config_doc_if_present(
    path: &std::path::Path,
) -> Result<Option<toml::Value>, ConfigError> {
    match std::fs::read_to_string(path) {
        Ok(text) => toml::from_str(&text)
            .map(Some)
            .map_err(|e| ConfigError::parse(format!("parse {}: {e}", path.display()))),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(ConfigError::io(format!("read {}: {e}", path.display()))),
    }
}

/// An empty `config.toml` document.
fn empty_doc() -> toml::Value {
    toml::Value::Table(toml::map::Map::new())
}

pub(super) fn save_config_settings_at(
    cfg: &Config,
    path: &std::path::Path,
) -> Result<(), ConfigError> {
    rewrite_config_doc_at(path, |table| {
        write_server_section(table, cfg);
        write_audiobookshelf_section(table, cfg);
        write_subsonic_section(table, cfg);
        write_services_section(table, cfg);
        // `[snapcast]` is NOT written here (add-snapcast-service): the record has
        // its own save (`save_snapcast_setup`) and removal
        // (`remove_snapcast_setup`) paths, so a settings save from a Client whose
        // cached copy is stale never reverts a play-here flip the Tray or another
        // window made, and never resurrects a removed setup. The lock taken at
        // the top serializes this save against those paths instead.
        write_session_section(table, cfg);
        write_library_section(table, cfg);
        write_display_section(table, cfg);
        write_string_table(table, "library_routes", &cfg.library_routes);
        // `[library_icons]` is NOT written here (design D6 of
        // `add-miniview-navigation-rail`): only `App::set_library_icon`'s
        // `ConfigSection::LibraryIcons` write touches it, so a settings save
        // from a Client whose cached copy is stale never rewrites a choice
        // another window made, and never erases the table with an empty map.
        write_feeds_section(table, cfg);
        write_queue_section(table, cfg);
        write_mpv_section(table, cfg);
        write_idle_feed_section(table, cfg);
        // Remove the retired shared-data section when rewriting an existing config.
        table.remove("shared_data");
        write_mbvd_section(table, cfg);
        write_playback_section(table, cfg);
        // `[keys]` is NOT written here (add-gui-settings-screen D8): only the
        // Keys editor's `ConfigSection::Keys` write touches it, so a settings
        // save from a Client that loaded its bindings earlier never puts back
        // its own copy over another Client's accepted edit.
        write_panel_section(table, cfg);
    })
}

pub(super) fn section<'a>(
    table: &'a mut toml::map::Map<String, toml::Value>,
    name: &str,
) -> &'a mut toml::map::Map<String, toml::Value> {
    table
        .entry(name.to_string())
        .or_insert_with(|| toml::Value::Table(toml::map::Map::new()))
        .as_table_mut()
        .unwrap()
}

/// Write one `[name]` table of string keys to string values, or remove it when
/// `entries` is empty: an empty map leaves no table behind. Every key and value
/// stays the text it is, so `[library_routes]` and `[library_icons]` write the
/// same way and differ only in the keys they read.
fn write_string_table(
    table: &mut toml::map::Map<String, toml::Value>,
    name: &str,
    entries: &std::collections::BTreeMap<String, String>,
) {
    if entries.is_empty() {
        table.remove(name);
        return;
    }
    let mut entries_table = toml::map::Map::new();
    for (key, value) in entries {
        entries_table.insert(key.clone(), toml::Value::String(value.clone()));
    }
    table.insert(name.to_string(), toml::Value::Table(entries_table));
}

fn write_server_section(table: &mut toml::map::Map<String, toml::Value>, cfg: &Config) {
    let setup = cfg.emby_setup.as_ref().filter(|s| !s.server_url.is_empty());
    let server_url = setup.map_or(cfg.server_url.as_str(), |s| s.server_url.as_str());
    if !server_url.is_empty() {
        let server = section(table, "server");
        server.insert(
            "url".to_string(),
            toml::Value::String(server_url.to_string()),
        );
        if let Some(setup) = setup {
            server.insert(
                "user_id".to_string(),
                toml::Value::String(setup.user_id.clone()),
            );
        } else {
            server.remove("user_id");
        }
    }
}

fn write_audiobookshelf_section(table: &mut toml::map::Map<String, toml::Value>, cfg: &Config) {
    let audiobookshelf = cfg
        .audiobookshelf_setup
        .as_ref()
        .filter(|setup| !setup.server_url.is_empty());
    if let Some(setup) = audiobookshelf {
        write_setup_url_and_revision(
            section(table, "audiobookshelf"),
            &setup.server_url,
            setup.revision,
        );
    } else {
        table.remove("audiobookshelf");
    }
}

/// The `[services]` enabled flags (change `per-source-settings-pages`,
/// design D2): one key per Service the user turned off. An all-enabled
/// configuration writes no table at all, which is the absent-table value the
/// parser reads, so the table first appears with the first toggle and deleting
/// it restores every Service. A key the user turned back on is removed; keys
/// this save does not own stay in the file.
fn write_services_section(table: &mut toml::map::Map<String, toml::Value>, cfg: &Config) {
    let services = section(table, "services");
    for service in Service::ALL {
        if cfg.service_enabled(service) {
            services.remove(service.key());
        } else {
            services.insert(service.key().to_string(), toml::Value::Boolean(false));
        }
    }
    if services.is_empty() {
        table.remove("services");
    }
}

fn write_session_section(table: &mut toml::map::Map<String, toml::Value>, cfg: &Config) {
    let session = section(table, "session");
    session.insert(
        "stay_alive".to_string(),
        toml::Value::Boolean(cfg.stay_alive),
    );
    session.insert(
        "auto_reconnect".to_string(),
        toml::Value::Boolean(cfg.auto_reconnect),
    );
    session.insert(
        "save_playlist_on_quit".to_string(),
        toml::Value::Boolean(cfg.save_playlist_on_quit),
    );
    session.insert(
        "always_skip_intro".to_string(),
        toml::Value::Boolean(cfg.always_skip_intro),
    );
    session.insert(
        "quit_timeout_secs".to_string(),
        toml::Value::Integer(i64::try_from(cfg.quit_timeout_secs).unwrap_or(i64::MAX)),
    );
    session.insert(
        "progress_interval_secs".to_string(),
        toml::Value::Integer(i64::try_from(cfg.progress_interval_secs).unwrap_or(i64::MAX)),
    );
}

/// Emby library settings are written only to `[emby]` and `[emby.<type>]`
/// (add-subsonic-service D8); the old `[library]` keys a previous version wrote
/// are removed by [`migrate_legacy_library_table`].
fn write_library_section(table: &mut toml::map::Map<String, toml::Value>, cfg: &Config) {
    let emby = section(table, "emby");
    emby.insert(
        "hidden_libraries".to_string(),
        toml::Value::Array(
            cfg.hidden_libraries
                .iter()
                .map(|s| toml::Value::String(s.clone()))
                .collect(),
        ),
    );
    emby.insert(
        "feed_view_libraries".to_string(),
        toml::Value::Array(
            cfg.feed_view_libraries
                .iter()
                .map(|s| toml::Value::String(s.clone()))
                .collect(),
        ),
    );

    if !cfg.music_levels.is_empty() {
        let music = section(emby, "music");
        music.insert(
            "levels".to_string(),
            toml::Value::Array(
                cfg.music_levels
                    .iter()
                    .map(|s| toml::Value::String(s.clone()))
                    .collect(),
            ),
        );
    }

    write_library_aggregation(emby, cfg);
    migrate_legacy_library_table(table);
}

/// Removes the old `[library]` keys this save migrated to `[emby]`: the owned
/// keys, the owned keys inside each `[library.<type>]` sub-table, a sub-table
/// left empty, and an empty `[library]` itself. Keys the save does not own —
/// including unknown keys inside a sub-table — stay in the file.
fn migrate_legacy_library_table(table: &mut toml::map::Map<String, toml::Value>) {
    let Some(library) = table.get_mut("library").and_then(toml::Value::as_table_mut) else {
        return;
    };
    for key in ["hidden_libraries", "feed_view_libraries", "hidden_latest"] {
        library.remove(key);
    }
    let sub_tables: Vec<String> = library
        .iter()
        .filter(|(_, value)| value.is_table())
        .map(|(key, _)| key.clone())
        .collect();
    for name in sub_tables {
        let Some(sub) = library.get_mut(&name).and_then(toml::Value::as_table_mut) else {
            continue;
        };
        for key in ["levels", "aggregate_libraries", "aggregate_name"] {
            sub.remove(key);
        }
        if sub.is_empty() {
            library.remove(&name);
        }
    }
    if library.is_empty() {
        table.remove("library");
    }
}

/// Writes `[emby.<type>]` aggregation keys only where a setting differs
/// from its default, and clears a key that returned to its default. Every
/// sub-table in the file is visited, so a stored non-default value cannot
/// outlive the in-memory setting.
fn write_library_aggregation(emby: &mut toml::map::Map<String, toml::Value>, cfg: &Config) {
    let mut type_keys: std::collections::BTreeSet<String> = emby
        .iter()
        .filter(|(_, value)| value.is_table())
        .map(|(key, _)| key.clone())
        .collect();
    type_keys.extend(cfg.library_aggregation.keys().cloned());

    for collection_type in type_keys {
        let settings = cfg
            .library_aggregation
            .get(&collection_type)
            .cloned()
            .unwrap_or_default();
        if !emby
            .get(&collection_type)
            .is_some_and(toml::Value::is_table)
        {
            if settings.is_default() {
                continue;
            }
            emby.insert(
                collection_type.clone(),
                toml::Value::Table(toml::map::Map::new()),
            );
        }
        write_aggregation_settings(section(emby, &collection_type), &settings);
    }
}

fn write_aggregation_settings(
    type_section: &mut toml::map::Map<String, toml::Value>,
    settings: &LibraryAggregation,
) {
    if settings.aggregate_libraries {
        type_section.remove("aggregate_libraries");
    } else {
        type_section.insert(
            "aggregate_libraries".to_string(),
            toml::Value::Boolean(false),
        );
    }
    if let Some(name) = &settings.aggregate_name {
        type_section.insert(
            "aggregate_name".to_string(),
            toml::Value::String(name.clone()),
        );
    } else {
        type_section.remove("aggregate_name");
    }
}

/// The `[display]` keys [`Config`] owns, written by a settings save. The keys
/// a UI writes from its own state (`image_cache_size`, `use_nerd_fonts`,
/// `indicator_style`, `visualizer_glyph`, `image_protocol`) are NOT written
/// here: [`save_display_settings`] owns them, as the Keys editor's section
/// write owns `[keys]` (PR 1091 review, 2026-12-03).
fn write_display_section(table: &mut toml::map::Map<String, toml::Value>, cfg: &Config) {
    let display = section(table, "display");
    display.insert(
        "system_notifications".to_string(),
        toml::Value::Boolean(cfg.system_notifications),
    );
    display.insert(
        "mouse_support".to_string(),
        toml::Value::Boolean(cfg.mouse_support),
    );
}

/// The `[display]` keys a UI owns. Written only by
/// [`save_display_settings_at`], which holds the shared config lock, so a
/// settings save from another process can never put its stale copy of these
/// keys back over them.
///
/// `visualizer_glyph` is written as given: one printable cell wide is the
/// caller's contract (`mbv-client-core`'s `validated_visualizer_glyph`
/// normalises it, and the same normalisation applies on read, so a file
/// written with any other glyph still reads back as a valid one).
fn write_ui_display_section(
    table: &mut toml::map::Map<String, toml::Value>,
    display: &UiDisplay,
    path: &std::path::Path,
) -> Result<(), ConfigError> {
    let entry = table
        .entry("display".to_string())
        .or_insert_with(|| toml::Value::Table(toml::map::Map::new()));
    let Some(display_table) = entry.as_table_mut() else {
        return Err(ConfigError::save(format!(
            "update {}: display is not a table",
            path.display()
        )));
    };
    display_table.insert(
        "image_cache_size".to_string(),
        toml::Value::Integer(i64::try_from(display.image_cache_size).unwrap_or(i64::MAX)),
    );
    display_table.insert(
        "use_nerd_fonts".to_string(),
        toml::Value::Boolean(display.use_nerd_fonts),
    );
    display_table.insert(
        "indicator_style".to_string(),
        toml::Value::String(display.indicator_style.clone()),
    );
    display_table.insert(
        "visualizer_glyph".to_string(),
        toml::Value::String(display.visualizer_glyph.clone()),
    );
    if let Some(protocol) = &display.image_protocol {
        display_table.insert(
            "image_protocol".to_string(),
            toml::Value::String(protocol.clone()),
        );
    } else {
        // The retired per-surface key goes with it: both name the same
        // protocol, and a stale `card_image_protocol` would win the read
        // that falls back to it.
        display_table.remove("image_protocol");
        display_table.remove("card_image_protocol");
    }
    Ok(())
}

fn write_feeds_section(table: &mut toml::map::Map<String, toml::Value>, cfg: &Config) {
    if cfg.feeds.is_empty() {
        table.remove("feeds");
    } else {
        // Saved as a feeds array of tables (read back by `parse_feeds`).
        // Merge-in-place preserves the rest of the file untouched.
        let feeds_arr = cfg
            .feeds
            .iter()
            .map(|f| {
                let mut row = toml::map::Map::new();
                row.insert("name".to_string(), toml::Value::String(f.name.clone()));
                row.insert("url".to_string(), toml::Value::String(f.url.clone()));
                row.insert(
                    "kind".to_string(),
                    toml::Value::String(f.kind.as_str().to_string()),
                );
                toml::Value::Table(row)
            })
            .collect();
        table.insert("feeds".to_string(), toml::Value::Array(feeds_arr));
    }
}

fn write_queue_section(table: &mut toml::map::Map<String, toml::Value>, cfg: &Config) {
    let queue = section(table, "queue");
    queue.insert(
        "always_play_next".to_string(),
        toml::Value::Boolean(cfg.always_play_next),
    );
    queue.insert(
        "consume_videos".to_string(),
        toml::Value::Boolean(cfg.consume_videos),
    );
    queue.insert(
        "consume_audio".to_string(),
        toml::Value::Boolean(cfg.consume_audio),
    );
    queue.insert(
        "save_playlist_on_consume".to_string(),
        toml::Value::Boolean(cfg.save_playlist_on_consume),
    );
    queue.insert(
        "save_playlist_on_consume_audio".to_string(),
        toml::Value::Boolean(cfg.save_playlist_on_consume_audio),
    );
}

fn write_mpv_section(table: &mut toml::map::Map<String, toml::Value>, cfg: &Config) {
    let mpv = section(table, "mpv");
    mpv.insert(
        "show_audio_window".to_string(),
        toml::Value::Boolean(cfg.show_audio_window),
    );
    mpv.insert(
        "video_in_window".to_string(),
        toml::Value::Boolean(cfg.video_in_window),
    );
    mpv.insert(
        "use_mpv_config".to_string(),
        toml::Value::Boolean(cfg.use_mpv_config),
    );
    mpv.insert(
        "video_cache_forward_mb".to_string(),
        toml::Value::Integer(i64::from(cfg.video_cache_forward_mb)),
    );
    mpv.insert(
        "video_cache_back_mb".to_string(),
        toml::Value::Integer(i64::from(cfg.video_cache_back_mb)),
    );
    mpv.insert(
        "no_scripts".to_string(),
        toml::Value::Boolean(cfg.no_scripts),
    );
    mpv.insert("autoload".to_string(), toml::Value::Boolean(cfg.autoload));
    mpv.insert(
        "audio_device".to_string(),
        toml::Value::String(cfg.audio_device.clone()),
    );
}

fn write_idle_feed_section(table: &mut toml::map::Map<String, toml::Value>, cfg: &Config) {
    let idle_feed = section(table, "idle_feed");
    idle_feed.insert(
        "rss_url".to_string(),
        toml::Value::String(cfg.idle_feed_rss_url.clone()),
    );
    idle_feed.insert(
        "rotation_interval_secs".to_string(),
        toml::Value::Integer(i64::try_from(cfg.idle_feed_rotation_secs).unwrap_or(i64::MAX)),
    );
}

fn write_mbvd_section(table: &mut toml::map::Map<String, toml::Value>, cfg: &Config) {
    let mbvd = section(table, "mbvd");
    mbvd.insert(
        "broadcast_ms".to_string(),
        toml::Value::Integer(i64::try_from(cfg.daemon_broadcast_ms).unwrap_or(i64::MAX)),
    );
    mbvd.insert(
        "audio_pipe_enabled".to_string(),
        toml::Value::Boolean(cfg.audio_pipe_enabled),
    );
    mbvd.insert(
        "audio_pipe_path".to_string(),
        toml::Value::String(cfg.audio_pipe_path.clone()),
    );
    mbvd.insert(
        "audio_pipe_samplerate".to_string(),
        toml::Value::Integer(i64::from(cfg.audio_pipe_samplerate)),
    );
    mbvd.insert(
        "audio_pipe_bitdepth".to_string(),
        toml::Value::Integer(i64::from(cfg.audio_pipe_bitdepth)),
    );
    match cfg.audio_pipe_playout_delay_ms {
        Some(delay_ms) => {
            mbvd.insert(
                "audio_pipe_playout_delay_ms".to_string(),
                toml::Value::Integer(i64::try_from(delay_ms).unwrap_or(i64::MAX)),
            );
        }
        None => {
            mbvd.remove("audio_pipe_playout_delay_ms");
        }
    }
    // The removed `[mbvd.client]` table (the explicit daemon-endpoint mode,
    // issue #972) is dropped on the first save, like the old `[panel]`
    // column keys.
    mbvd.remove("client");
    let mbvd_server = section(mbvd, "server");
    if cfg.daemon_server_tcp_listen.trim().is_empty() {
        mbvd_server.remove("tcp_listen");
    } else {
        mbvd_server.insert(
            "tcp_listen".to_string(),
            toml::Value::String(cfg.daemon_server_tcp_listen.clone()),
        );
    }
}

fn write_playback_section(table: &mut toml::map::Map<String, toml::Value>, cfg: &Config) {
    let playback = section(table, "playback");
    playback.insert(
        "show_systray_icon".to_string(),
        toml::Value::Boolean(cfg.show_systray_icon),
    );
    if cfg.subtitle_mode.is_empty() {
        playback.remove("subtitle_mode");
    } else {
        playback.insert(
            "subtitle_mode".to_string(),
            toml::Value::String(cfg.subtitle_mode.clone()),
        );
    }
    if cfg.subtitle_lang.is_empty() {
        playback.remove("subtitle_lang");
    } else {
        playback.insert(
            "subtitle_lang".to_string(),
            toml::Value::String(cfg.subtitle_lang.clone()),
        );
    }
    if cfg.audio_lang.is_empty() {
        playback.remove("audio_lang");
    } else {
        playback.insert(
            "audio_lang".to_string(),
            toml::Value::String(cfg.audio_lang.clone()),
        );
    }
    if cfg.my_languages.is_empty() {
        playback.remove("my_languages");
    } else {
        playback.insert(
            "my_languages".to_string(),
            toml::Value::Array(
                cfg.my_languages
                    .iter()
                    .map(|s| toml::Value::String(s.clone()))
                    .collect(),
            ),
        );
    }
}

// `[keys]`: patched like any other section through the read-patch-write path,
// in the section-outer file shape that `parse_raw_keybinds` reads back. An
// all-defaults configuration — or one whose sections all lost their entries —
// prunes the whole table; a section with no surviving entries contributes no
// table.
fn write_keys_section(table: &mut toml::map::Map<String, toml::Value>, cfg: &Config) {
    let mut keys_table = toml::map::Map::new();
    if let Some(prefix) = &cfg.keybinds.prefix {
        keys_table.insert(
            "prefix".to_string(),
            toml::Value::String(prefix.to_string()),
        );
    }
    for (section, bindings) in &cfg.keybinds.sections {
        if bindings.router.is_empty() && bindings.prefix.is_empty() {
            continue;
        }
        let mut section_table = toml::map::Map::new();
        for (action_id, chord) in &bindings.router {
            section_table.insert(
                action_id.to_string(),
                toml::Value::String(chord.to_string()),
            );
        }
        if !bindings.prefix.is_empty() {
            let mut prefix_table = toml::map::Map::new();
            for (action_id, chord) in &bindings.prefix {
                prefix_table.insert(
                    action_id.to_string(),
                    toml::Value::String(chord.to_string()),
                );
            }
            section_table.insert("prefix".to_string(), toml::Value::Table(prefix_table));
        }
        keys_table.insert(
            section.name().to_ascii_lowercase(),
            toml::Value::Table(section_table),
        );
    }
    if keys_table.is_empty() {
        table.remove("keys");
    } else {
        table.insert("keys".to_string(), toml::Value::Table(keys_table));
    }
}

// `[panel]`: written in full like
// `[session]`/`[display]`, so a default layout is explicit in the file and the
// old `cols`/`cols_expanded` keys are dropped on the first save.
fn write_panel_section(table: &mut toml::map::Map<String, toml::Value>, cfg: &Config) {
    let panel = section(table, "panel");
    // The retired column keys are dropped from an existing file, not kept
    // beside the pixel widths.
    panel.remove("cols");
    panel.remove("cols_expanded");
    panel.insert(
        "side".to_string(),
        toml::Value::String(cfg.panel.side.as_str().to_string()),
    );
    panel.insert(
        "reserve".to_string(),
        toml::Value::Boolean(cfg.panel.reserve),
    );
    panel.insert(
        "gutter_top".to_string(),
        toml::Value::Integer(i64::from(cfg.panel.gutter_top)),
    );
    panel.insert(
        "gutter_bottom".to_string(),
        toml::Value::Integer(i64::from(cfg.panel.gutter_bottom)),
    );
    panel.insert(
        "gutter_left".to_string(),
        toml::Value::Integer(i64::from(cfg.panel.gutter_left)),
    );
    panel.insert(
        "gutter_right".to_string(),
        toml::Value::Integer(i64::from(cfg.panel.gutter_right)),
    );
    panel.insert("accent".to_string(), toml::Value::Boolean(cfg.panel.accent));
    panel.insert(
        "accent_color".to_string(),
        toml::Value::String(cfg.panel.accent_color.to_string()),
    );
    panel.insert(
        "accent_width".to_string(),
        toml::Value::Integer(i64::from(cfg.panel.accent_width.get())),
    );
}

pub(super) fn write_config_text_at(path: &std::path::Path, text: &str) -> Result<(), ConfigError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| {
            ConfigError::save(format!("create directory {}: {e}", parent.display()))
        })?;
    }
    let tmp = path.with_extension("toml.tmp");
    std::fs::write(&tmp, text)
        .map_err(|e| ConfigError::save(format!("write {}: {e}", tmp.display())))?;
    std::fs::rename(&tmp, path).map_err(|e| {
        ConfigError::save(format!(
            "rename {} to {}: {e}",
            tmp.display(),
            path.display()
        ))
    })
}

pub fn save_config_settings(cfg: &Config) -> Result<(), ConfigError> {
    save_config_settings_at(cfg, &config_path())
}

/// A `config.toml` section that can be written in isolation. Section-scoped
/// saves exist because several mbv processes share one config file
/// (stay-alive keeps a background client alive): a full rewrite from one
/// client's in-memory snapshot erases whole sections another client changed
/// since that snapshot was loaded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfigSection {
    Playback,
    Library,
    Feeds,
    LibraryRoutes,
    /// The `[library_icons]` table, written by `App::set_library_icon` (design
    /// D6 of `add-miniview-navigation-rail`). A settings save never writes it.
    LibraryIcons,
    /// The `[keys]` table, written by the Keys editor's accepted edit
    /// (`add-gui-settings-screen` D8). A settings save never writes it.
    Keys,
}

/// Rewrite only `section` from `cfg`, leaving every other section in the
/// file exactly as another client last wrote it.
pub fn save_config_section(cfg: &Config, section: ConfigSection) -> Result<(), ConfigError> {
    save_config_section_at(cfg, &config_path(), section)
}

pub(super) fn save_config_section_at(
    cfg: &Config,
    path: &std::path::Path,
    section: ConfigSection,
) -> Result<(), ConfigError> {
    rewrite_config_doc_at(path, |table| match section {
        ConfigSection::Playback => write_playback_section(table, cfg),
        ConfigSection::Library => write_library_section(table, cfg),
        ConfigSection::Feeds => write_feeds_section(table, cfg),
        ConfigSection::LibraryRoutes => {
            write_string_table(table, "library_routes", &cfg.library_routes);
        }
        ConfigSection::LibraryIcons => {
            write_string_table(table, "library_icons", &cfg.library_icons);
        }
        ConfigSection::Keys => write_keys_section(table, cfg),
    })
}

/// The `[display]` keys a UI holds in its own state and saves on their own,
/// rather than through [`Config`]: the image cache size, Nerd Font glyphs,
/// the indicator style, the visualizer glyph, and the cover-image protocol.
///
/// The write is [`save_display_settings`], which takes the shared config
/// lock; a settings save never writes these keys, so a stale settings save
/// from one Client cannot revert a display change another Client made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiDisplay {
    /// Decoded cover images the disk and memory caches keep.
    pub image_cache_size: usize,
    /// Whether Nerd Font icon glyphs are drawn.
    pub use_nerd_fonts: bool,
    /// The indicator style name, e.g. `"keyvalue"`.
    pub indicator_style: String,
    /// The visualizer glyph. One printable cell wide is the caller's
    /// contract: `mbv-client-core`'s `validated_visualizer_glyph` normalises
    /// it, and the same normalisation applies on read.
    pub visualizer_glyph: String,
    /// The cover-image protocol. `None` removes both `image_protocol` and the
    /// retired `card_image_protocol`.
    pub image_protocol: Option<String>,
}

/// Write only the [`UiDisplay`] keys of `[display]`, leaving every other key
/// in the file — including the settings save's own `[display]` keys — exactly
/// as another client last wrote it.
pub fn save_display_settings(display: &UiDisplay) -> Result<(), ConfigError> {
    save_display_settings_at(display, &config_path())
}

pub(super) fn save_display_settings_at(
    display: &UiDisplay,
    path: &std::path::Path,
) -> Result<(), ConfigError> {
    // The same shared lock as the settings and section saves: this is a
    // whole-doc read-modify-write too, so a display save must not put a
    // `[snapcast]` table, a section, or a Server setup it read before
    // another process committed back over it (PR 1091 review, 2026-12-03).
    let _guard = lock_config_at(path)?;
    let mut doc = read_config_doc(path)?;
    let Some(table) = doc.as_table_mut() else {
        return Err(ConfigError::save(format!(
            "update {}: root is not a table",
            path.display()
        )));
    };
    write_ui_display_section(table, display, path)?;
    let s = toml::to_string(&doc)
        .map_err(|e| ConfigError::save(format!("serialize {}: {e}", path.display())))?;
    // The process-unique temporary path, not `write_config_text_at`'s shared
    // `config.toml.tmp`: the GUI Client and the Owner daemon both save here,
    // and two processes must never write through one temporary file even if
    // the lock file is lost or stale.
    write_bytes_atomically(path, s.as_bytes())
        .map_err(|error| ConfigError::save(format!("write {}: {error}", path.display())))
}
