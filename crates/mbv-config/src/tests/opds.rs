//! The OPDS config surface (change `add-opds-ebook-reader`, task 4.1): the
//! `[services] opds` flag, the `[opds]` setup, the `[reader]` preferences, the
//! books destination identity, and the mode-0600 `opds.json` secret that keeps
//! the password out of `config.toml`.

use crate::{
    Config, DEFAULT_EPUB_FONT_SIZE_PX, DEFAULT_PAGE_ZOOM_PERCENT, MAX_EPUB_FONT_SIZE_PX,
    MAX_PAGE_ZOOM_PERCENT, MIN_EPUB_FONT_SIZE_PX, MIN_PAGE_ZOOM_PERCENT, OpdsSetup, PageFitMode,
    ReaderSettings, ReaderTheme, Service, TabIdentity, TestStateDirGuard, config_path,
    load_opds_secret, opds_secret_path, remove_opds_setup, save_opds_setup,
};

/// A setup spelled the way a setup form hands it over: a trailing slash and
/// surrounding whitespace that the record normalizes away.
fn opds_setup() -> OpdsSetup {
    OpdsSetup::new("https://read.example.test/opds/", "  alice ")
}

/// Contract: `[services] opds` is enabled by default — a `config.toml` written
/// before the key existed keeps OPDS on — and `opds = false` turns it off
/// without touching another Service.
#[test]
fn the_opds_service_is_enabled_without_a_services_table() {
    let parsed = crate::parse_config("[session]\nstay_alive = false\n").unwrap();
    assert!(parsed.service_enabled(Service::Opds));

    let disabled = crate::parse_config("[services]\nopds = false\n").unwrap();
    assert!(!disabled.service_enabled(Service::Opds));
    assert!(disabled.service_enabled(Service::Subsonic));
}

/// Contract: the settings save writes `opds = false` for a Service the user
/// turned off and the flag survives a reload.
#[test]
fn a_settings_save_round_trips_the_opds_enabled_flag() {
    let scratch = crate::TestTempDir::new();
    let path = scratch.join("config.toml");
    let mut cfg = Config::default();
    cfg.set_service_enabled(Service::Opds, false);
    crate::save_config_settings_at(&cfg, &path).unwrap();

    let text = std::fs::read_to_string(&path).unwrap();
    assert!(
        text.contains("opds = false"),
        "the disabled flag is written:\n{text}"
    );
    let reloaded = crate::parse_config(&text).unwrap();
    assert!(!reloaded.service_enabled(Service::Opds));
    assert!(reloaded.service_enabled(Service::Emby));
}

/// Contract: the settings save round-trips the `[opds]` setup through a real
/// file, and a save without a setup writes no `[opds]` table.
#[test]
fn a_settings_save_round_trips_the_opds_table() {
    let scratch = crate::TestTempDir::new();
    let path = scratch.join("config.toml");
    let cfg = Config {
        opds_setup: Some(opds_setup()),
        ..Config::default()
    };
    crate::save_config_settings_at(&cfg, &path).unwrap();

    let text = std::fs::read_to_string(&path).unwrap();
    let reloaded = crate::parse_config(&text).unwrap();
    assert_eq!(reloaded.opds_setup, cfg.opds_setup);
    let setup = reloaded.opds_setup.expect("the stored setup");
    assert_eq!(setup.server_url, "https://read.example.test/opds");
    assert_eq!(setup.username, "alice");
    assert_eq!(setup.revision, 1);

    crate::save_config_settings_at(&Config::default(), &path).unwrap();
    let cleared = std::fs::read_to_string(&path).unwrap();
    assert!(
        !cleared.contains("[opds]"),
        "a save without a setup writes no table:\n{cleared}"
    );
}

/// Contract: design D3 — the reader defaults are an 18px font, the default
/// theme, width fit, and 100% zoom, both in the struct and through a parse of
/// a file that names none of them.
#[test]
fn the_reader_defaults_are_the_documented_ones() {
    let reader = ReaderSettings::default();
    assert_eq!(reader.epub_font_size_px, DEFAULT_EPUB_FONT_SIZE_PX);
    assert_eq!(reader.epub_font_size_px, 18);
    assert_eq!(reader.epub_theme, ReaderTheme::Default);
    assert_eq!(reader.page_fit_mode, PageFitMode::FitWidth);
    assert_eq!(reader.page_zoom_percent, DEFAULT_PAGE_ZOOM_PERCENT);
    assert_eq!(reader.page_zoom_percent, 100);
    assert_eq!(crate::parse_config("").unwrap().reader, reader);
}

/// Contract: the settings save round-trips `[reader]` values off the defaults.
#[test]
fn a_settings_save_round_trips_the_reader_table() {
    let scratch = crate::TestTempDir::new();
    let path = scratch.join("config.toml");
    let cfg = Config {
        reader: ReaderSettings {
            epub_font_size_px: 24,
            epub_theme: ReaderTheme::Sepia,
            page_fit_mode: PageFitMode::FitHeight,
            page_zoom_percent: 175,
        },
        ..Config::default()
    };
    crate::save_config_settings_at(&cfg, &path).unwrap();

    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("epub_theme = \"sepia\""), "{text}");
    assert!(text.contains("page_fit_mode = \"fit_height\""), "{text}");
    assert_eq!(crate::parse_config(&text).unwrap().reader, cfg.reader);
}

/// Contract: the reader's own save writes `[reader]` alone, so a preference a
/// reading changed never puts a stale snapshot's other tables back over what
/// another client wrote.
#[test]
fn a_reader_section_save_rewrites_the_reader_table_alone() {
    let scratch = crate::TestTempDir::new();
    let path = scratch.join("config.toml");
    std::fs::write(&path, "[queue]\nalways_play_next = true\n").unwrap();
    let cfg = Config {
        reader: ReaderSettings {
            epub_font_size_px: 24,
            epub_theme: ReaderTheme::Sepia,
            page_fit_mode: PageFitMode::Custom,
            page_zoom_percent: 150,
        },
        ..Config::default()
    };

    crate::save_config_section_at(&cfg, &path, crate::ConfigSection::Reader).unwrap();

    let text = std::fs::read_to_string(&path).unwrap();
    assert_eq!(crate::parse_config(&text).unwrap().reader, cfg.reader);
    assert!(
        text.contains("always_play_next = true"),
        "another table survives the write:\n{text}"
    );
}

/// Contract: design D3 — the font size clamps to `12..=32` and the page zoom to
/// `50..=300`, so a hand-edited `config.toml` cannot push the reader off its
/// scale.
#[test]
fn reader_values_outside_their_range_read_back_clamped() {
    for (written, expected) in [(5, MIN_EPUB_FONT_SIZE_PX), (100, MAX_EPUB_FONT_SIZE_PX)] {
        let text = format!("[reader]\nepub_font_size_px = {written}\n");
        assert_eq!(
            crate::parse_config(&text).unwrap().reader.epub_font_size_px,
            expected,
            "a stored font size of {written} reads back clamped"
        );
    }
    for (written, expected) in [(10, MIN_PAGE_ZOOM_PERCENT), (500, MAX_PAGE_ZOOM_PERCENT)] {
        let text = format!("[reader]\npage_zoom_percent = {written}\n");
        assert_eq!(
            crate::parse_config(&text).unwrap().reader.page_zoom_percent,
            expected,
            "a stored zoom of {written} reads back clamped"
        );
    }

    // The same clamp answers for a value that never went through the parser,
    // so a caller holding a fresh struct cannot save one out of range either.
    let clamped = ReaderSettings {
        epub_font_size_px: 1,
        page_zoom_percent: u16::MAX,
        ..ReaderSettings::default()
    }
    .clamped();
    assert_eq!(clamped.epub_font_size_px, MIN_EPUB_FONT_SIZE_PX);
    assert_eq!(clamped.page_zoom_percent, MAX_PAGE_ZOOM_PERCENT);
}

/// Contract: an OPDS commit writes the setup into `[opds]` and the password
/// into `opds.json` at mode 0600 — never into `config.toml` — and a second
/// commit raises the revision.
#[test]
fn an_opds_save_keeps_the_password_in_a_0600_secret_file() {
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt;
    let _guard = TestStateDirGuard::new();
    let mut config = Config::default();

    save_opds_setup(&mut config, opds_setup(), "opds-pw").unwrap();

    let text = std::fs::read_to_string(config_path()).unwrap();
    assert!(
        !text.contains("opds-pw"),
        "the password stays out of config.toml:\n{text}"
    );
    let committed = config.opds_setup.clone().expect("the committed setup");
    assert_eq!(committed.revision, 1);
    let stored = crate::parse_config(&text)
        .unwrap()
        .opds_setup
        .expect("the stored setup");
    assert_eq!(stored, committed);
    assert_eq!(load_opds_secret().as_deref(), Some("opds-pw"));

    let secret_path = opds_secret_path();
    assert_eq!(secret_path.file_name().unwrap(), "opds.json");
    assert_eq!(
        secret_path.parent().unwrap().file_name().unwrap(),
        "secrets"
    );
    #[cfg(unix)]
    assert_eq!(
        std::fs::metadata(&secret_path)
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o600,
        "the secret file is owner-only"
    );

    save_opds_setup(&mut config, opds_setup(), "opds-pw-2").unwrap();
    assert_eq!(
        config.opds_setup.expect("the recommitted setup").revision,
        2,
        "a repair is a fresh commit"
    );
    assert_eq!(load_opds_secret().as_deref(), Some("opds-pw-2"));
}

/// Contract: a removal drops the setup and the secret and keeps `[reader]`,
/// which names no server item.
#[test]
fn opds_removal_drops_the_setup_and_secret_only() {
    let _guard = TestStateDirGuard::new();
    let mut config = Config::default();
    config.reader.epub_theme = ReaderTheme::Sepia;
    config.reader.page_zoom_percent = 150;
    save_opds_setup(&mut config, opds_setup(), "opds-pw").unwrap();
    crate::save_config_settings_at(&config, &config_path()).unwrap();

    remove_opds_setup(&mut config).unwrap();

    assert!(config.opds_setup.is_none(), "the in-memory setup is gone");
    assert!(
        !opds_secret_path().exists(),
        "the secret file is removed with the setup"
    );
    assert_eq!(load_opds_secret(), None);
    let text = std::fs::read_to_string(config_path()).unwrap();
    assert!(!text.contains("[opds]"), "the table is gone:\n{text}");
    let saved = crate::parse_config(&text).unwrap();
    assert!(saved.opds_setup.is_none());
    assert_eq!(saved.reader, config.reader);
}

/// Contract: the books destination has a stable identity of its own, so a
/// saved launch location resolves back to it.
#[test]
fn the_opds_books_tab_identity_round_trips() {
    let json = serde_json::to_string(&TabIdentity::OpdsBooks).unwrap();
    assert_eq!(json, r#"{"type":"opds_books"}"#);
    let restored: TabIdentity = serde_json::from_str(&json).unwrap();
    assert_eq!(restored, TabIdentity::OpdsBooks);
}
