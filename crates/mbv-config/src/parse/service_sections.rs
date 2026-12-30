//! The per-Service setup sections: `[server]`, `[audiobookshelf]`,
//! `[subsonic]`, `[snapcast]`, and the `[services]` enabled flags.
use crate::{
    AudiobookshelfSetup, EmbySetup, FilesystemMusicSettings, FilesystemSettings, Mixer, OpdsSetup,
    Player, Service, ServicesEnabled, SnapcastSetup, SubsonicMusicSettings, SubsonicSetup,
};

/// Parse `[services]` (change `per-source-settings-pages`, design D2): one
/// enabled flag per Service. An absent table, an absent key, or a value that
/// is not a boolean leaves that Service enabled, so a `config.toml` written
/// before the table existed keeps every Service on.
pub(crate) fn parse_services_section(services: Option<&toml::Value>) -> ServicesEnabled {
    let mut enabled = ServicesEnabled::default();
    for service in Service::ALL {
        let flag = services
            .and_then(|section| section.get(service.key()))
            .and_then(toml::Value::as_bool)
            .unwrap_or(true);
        enabled.set_enabled(service, flag);
    }
    enabled
}

pub(super) fn parse_server_section(server: Option<&toml::Value>) -> (String, Option<EmbySetup>) {
    let server_url = server
        .map(|s| get_str(s, "url"))
        .unwrap_or_default()
        .trim_end_matches('/')
        .to_string();
    let user_id = server.map(|s| get_str(s, "user_id")).unwrap_or_default();
    let emby_setup = (!server_url.is_empty() && !user_id.is_empty()).then(|| {
        let mut setup = EmbySetup::new(&server_url, user_id);
        setup.revision = server
            .and_then(|s| s.get("revision"))
            .and_then(toml::Value::as_integer)
            .and_then(|v| u64::try_from(v).ok())
            .filter(|revision| *revision > 0)
            .unwrap_or(setup.revision);
        setup
    });
    (server_url, emby_setup)
}

pub(super) fn parse_audiobookshelf_section(
    audiobookshelf: Option<&toml::Value>,
) -> Option<AudiobookshelfSetup> {
    let audiobookshelf_url = audiobookshelf
        .map(|section| get_str(section, "url"))
        .unwrap_or_default();
    (!audiobookshelf_url.trim().is_empty()).then(|| {
        let mut setup = AudiobookshelfSetup::new(audiobookshelf_url);
        setup.revision = audiobookshelf
            .and_then(|s| s.get("revision"))
            .and_then(toml::Value::as_integer)
            .and_then(|v| u64::try_from(v).ok())
            .filter(|revision| *revision > 0)
            .unwrap_or(setup.revision);
        setup
    })
}

/// Parse `[subsonic]` (change `add-subsonic-service`, design D8): a setup
/// exists only with both a server URL and a username, because every request
/// carries the username and a committed setup came from a validated `ping`.
pub(super) fn parse_subsonic_section(subsonic: Option<&toml::Value>) -> Option<SubsonicSetup> {
    let server_url = subsonic
        .map(|section| get_str(section, "url"))
        .unwrap_or_default();
    let username = subsonic
        .map(|section| get_str(section, "username"))
        .unwrap_or_default();
    (!server_url.trim().is_empty() && !username.trim().is_empty()).then(|| {
        let mut setup = SubsonicSetup::new(server_url, username);
        setup.revision = subsonic
            .and_then(|s| s.get("revision"))
            .and_then(toml::Value::as_integer)
            .and_then(|v| u64::try_from(v).ok())
            .filter(|revision| *revision > 0)
            .unwrap_or(setup.revision);
        setup
    })
}

/// Parse `[opds]` (change `add-opds-ebook-reader`, design D3): a setup exists
/// only with both a server URL and a username, the same rule `[subsonic]`
/// follows, because every catalog request carries the username and a committed
/// setup came from a validated root feed.
pub(super) fn parse_opds_section(opds: Option<&toml::Value>) -> Option<OpdsSetup> {
    let server_url = opds
        .map(|section| get_str(section, "url"))
        .unwrap_or_default();
    let username = opds
        .map(|section| get_str(section, "username"))
        .unwrap_or_default();
    (!server_url.trim().is_empty() && !username.trim().is_empty()).then(|| {
        let mut setup = OpdsSetup::new(server_url, username);
        setup.revision = opds
            .and_then(|s| s.get("revision"))
            .and_then(toml::Value::as_integer)
            .and_then(|v| u64::try_from(v).ok())
            .filter(|revision| *revision > 0)
            .unwrap_or(setup.revision);
        setup
    })
}

/// Parse `[subsonic.music]` (change `add-subsonic-service`, design D6 and D8).
/// `levels` accepts only `["album"]` and `["group", "album"]`;
/// `aggregate_libraries` defaults to on and `aggregate_name` to `Subsonic`.
pub(super) fn parse_subsonic_music_section(
    subsonic: Option<&toml::Value>,
) -> SubsonicMusicSettings {
    let mut settings = SubsonicMusicSettings::default();
    parse_folder_music_fields(
        subsonic,
        &mut settings.levels,
        &mut settings.aggregate_libraries,
        &mut settings.aggregate_name,
        |named| {
            tracing::warn!(
                name: "config.subsonic.levels",
                target: "config",
                levels = %named.join(", "),
                "unsupported [subsonic.music] levels; using groups, then albums"
            );
        },
    );
    settings
}

/// Parse `[filesystem]` (change `add-filesystem-service`, design D2): the
/// folders in the order the user added them, the revision raised once for each
/// folder add or remove, and the `[filesystem.music]` settings. A relative path
/// or an entry that is not text is logged by name and skipped. An absent table
/// is no folder at revision 0.
pub(super) fn parse_filesystem_section(filesystem: Option<&toml::Value>) -> FilesystemSettings {
    let mut settings = FilesystemSettings {
        folders: Vec::new(),
        name: filesystem
            .and_then(|section| section.get("name"))
            .and_then(toml::Value::as_str)
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .map(str::to_owned),
        revision: filesystem
            .and_then(|section| section.get("revision"))
            .and_then(toml::Value::as_integer)
            .and_then(|revision| u64::try_from(revision).ok())
            .unwrap_or_default(),
        music: parse_filesystem_music_section(filesystem),
    };
    let Some(folders) = filesystem
        .and_then(|section| section.get("folders"))
        .and_then(toml::Value::as_array)
    else {
        return settings;
    };
    for entry in folders {
        let Some(folder) = entry.as_str() else {
            tracing::warn!(
                name: "config.filesystem.folders",
                target: "config",
                entry = %entry,
                "skipping a [filesystem] folder that is not text"
            );
            continue;
        };
        let path = std::path::Path::new(folder);
        if !path.is_absolute() {
            tracing::warn!(
                name: "config.filesystem.folders",
                target: "config",
                folder = %folder,
                "skipping a [filesystem] folder that is not an absolute path"
            );
            continue;
        }
        settings.folders.push(path.to_path_buf());
    }
    settings
}

/// Parse `[filesystem.music]` (change `add-filesystem-service`, design D2) with
/// the `[subsonic.music]` rules: `levels` accepts only `["album"]` and
/// `["group", "album"]`; `aggregate_libraries` defaults to on and
/// `aggregate_name` to `Filesystem`.
fn parse_filesystem_music_section(filesystem: Option<&toml::Value>) -> FilesystemMusicSettings {
    let mut settings = FilesystemMusicSettings::default();
    parse_folder_music_fields(
        filesystem,
        &mut settings.levels,
        &mut settings.aggregate_libraries,
        &mut settings.aggregate_name,
        |named| {
            tracing::warn!(
                name: "config.filesystem.levels",
                target: "config",
                levels = %named.join(", "),
                "unsupported [filesystem.music] levels; using groups, then albums"
            );
        },
    );
    settings
}

/// Shared `[<service>.music]` parser for folder-backed Music Services
/// (Subsonic and Filesystem): validates `levels`, and overrides
/// `aggregate_libraries` and `aggregate_name` when present.
fn parse_folder_music_fields(
    parent: Option<&toml::Value>,
    levels_out: &mut Vec<String>,
    aggregate_libraries_out: &mut bool,
    aggregate_name_out: &mut String,
    warn_unsupported: impl FnOnce(&[String]),
) {
    let music = parent.and_then(|section| section.get("music"));
    if let Some(levels) = music.and_then(|section| section.get("levels")) {
        let named = named_music_levels(levels);
        if music_levels_supported(&named) {
            *levels_out = named;
        } else {
            warn_unsupported(&named);
        }
    }
    *aggregate_libraries_out = music_aggregate_libraries(music).unwrap_or(*aggregate_libraries_out);
    if let Some(aggregate_name) = music_aggregate_name(music) {
        *aggregate_name_out = aggregate_name;
    }
}

/// The text entries a `[...music] levels` list names, in order. An entry that
/// is not text is dropped.
fn named_music_levels(levels: &toml::Value) -> Vec<String> {
    levels
        .as_array()
        .map(|array| {
            array
                .iter()
                .filter_map(toml::Value::as_str)
                .map(String::from)
                .collect()
        })
        .unwrap_or_default()
}

/// The levels lists a `[...music]` table may name (change `add-subsonic-service`,
/// design D6): `["album"]` and `["group", "album"]`. Every other list means the
/// default, and its parser logs the warning that names it.
fn music_levels_supported(named: &[String]) -> bool {
    let album_only = matches!(named, [only] if only == "album");
    let group_and_album = matches!(named, [group, album] if group == "group" && album == "album");
    album_only || group_and_album
}

/// The `[...music] aggregate_libraries` flag, or `None` when the table names
/// none this build can read.
fn music_aggregate_libraries(music: Option<&toml::Value>) -> Option<bool> {
    music
        .and_then(|section| section.get("aggregate_libraries"))
        .and_then(toml::Value::as_bool)
}

/// The `[...music] aggregate_name` label, trimmed, or `None` when the table
/// names none this build can read.
fn music_aggregate_name(music: Option<&toml::Value>) -> Option<String> {
    music
        .and_then(|section| section.get("aggregate_name"))
        .and_then(toml::Value::as_str)
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(String::from)
}

/// Parse `[snapcast]` (change `add-snapcast-service`, design D7): an
/// absent or empty `host` means no setup. An absent `port` resolves to
/// 1780, an absent `play_here` to false; `snapclient_host` and
/// `snapclient_port` stay optional here and resolve only in
/// `SnapcastSetup::snapclient_address`.
///
/// The local `snapclient` options (change `snapclient-local-options`) stay
/// optional: an absent or unrecognized `snapclient_mixer` and an absent,
/// empty, or non-`u32` `snapclient_latency_ms` answer `None`, leaving
/// `snapclient` on its built-in defaults. An absent or unrecognized
/// `snapclient_player` resolves to the Pulse player, the default the launched
/// command line always names.
pub(crate) fn parse_snapcast_section(snapcast: Option<&toml::Value>) -> Option<SnapcastSetup> {
    let host = snapcast
        .map(|s| get_str(s, "host"))
        .unwrap_or_default()
        .trim()
        .to_string();
    if host.is_empty() {
        return None;
    }
    let port = snapcast
        .and_then(|s| s.get("port"))
        .and_then(toml::Value::as_integer)
        .and_then(|v| u16::try_from(v).ok())
        .filter(|port| *port > 0);
    let snapclient_port = snapcast
        .and_then(|s| s.get("snapclient_port"))
        .and_then(toml::Value::as_integer)
        .and_then(|v| u16::try_from(v).ok())
        .filter(|port| *port > 0);
    let mut setup = SnapcastSetup::new(host);
    setup.port = port.unwrap_or(setup.port);
    setup.play_here = snapcast
        .and_then(|s| s.get("play_here"))
        .and_then(toml::Value::as_bool)
        .unwrap_or(false);
    setup.snapclient_host = snapcast
        .and_then(|s| s.get("snapclient_host"))
        .and_then(toml::Value::as_str)
        .map(str::trim)
        .filter(|host| !host.is_empty())
        .map(String::from);
    setup.snapclient_port = snapclient_port;
    setup.snapclient_player = snapcast
        .and_then(|s| s.get("snapclient_player"))
        .and_then(toml::Value::as_str)
        .and_then(Player::parse)
        .unwrap_or(setup.snapclient_player);
    setup.snapclient_mixer = snapcast
        .and_then(|s| s.get("snapclient_mixer"))
        .and_then(toml::Value::as_str)
        .and_then(Mixer::parse);
    setup.snapclient_soundcard = snapcast
        .and_then(|s| s.get("snapclient_soundcard"))
        .and_then(toml::Value::as_str)
        .map(str::trim)
        .filter(|soundcard| !soundcard.is_empty())
        .map(String::from);
    setup.snapclient_latency_ms = snapcast
        .and_then(|s| s.get("snapclient_latency_ms"))
        .and_then(toml::Value::as_integer)
        .and_then(|v| u32::try_from(v).ok());
    setup.tls = crate::snapcast_tls::parse_snapcast_tls(snapcast);
    setup.revision = snapcast
        .and_then(|s| s.get("revision"))
        .and_then(toml::Value::as_integer)
        .and_then(|v| u64::try_from(v).ok())
        .filter(|revision| *revision > 0)
        .unwrap_or(setup.revision);
    Some(setup)
}

fn get_str(section: &toml::Value, key: &str) -> String {
    section
        .get(key)
        .and_then(toml::Value::as_str)
        .unwrap_or("")
        .to_string()
}
