//! The Subsonic setup+secret lifecycle (change `add-subsonic-service`, task
//! 4.3): the transactional commit, the rollback a failed secret write
//! triggers, same-server repair, different-server replacement, and removal.
//! The Audiobookshelf pair's tests live in `tests/paths.rs`; these stay beside
//! the Subsonic save-path tests in `tests/subsonic.rs` and own the durable
//! behaviour instead of the settings save.

use crate::{
    ConfigError, ServiceKind, SubsonicSetup, TestStateDirGuard, config_path, load_service_secret,
    persist_subsonic_setup_and_secret, remove_subsonic_setup_and_secret,
    replace_subsonic_setup_and_secret, save_service_secret, save_subsonic_setup_unlocked_at,
    subsonic_transaction,
};

fn setup() -> SubsonicSetup {
    SubsonicSetup::new("https://music.example.test", "alice")
}

fn saved_setup() -> SubsonicSetup {
    let text = std::fs::read_to_string(config_path()).unwrap();
    crate::parse_config(&text)
        .unwrap()
        .subsonic_setup
        .expect("a stored Subsonic setup")
}

/// Contract: one commit writes the setup into `[subsonic]` and the password
/// into the Service secret file — never into `config.toml` — and the committed
/// revision starts at 1.
#[test]
fn a_subsonic_commit_writes_the_setup_and_its_secret() {
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt;
    let _guard = TestStateDirGuard::new();

    assert_eq!(
        persist_subsonic_setup_and_secret(&setup(), "sekret").unwrap(),
        1
    );

    let text = std::fs::read_to_string(config_path()).unwrap();
    let saved = crate::parse_config(&text).unwrap();
    let committed = saved.subsonic_setup.expect("the committed setup");
    assert_eq!(committed.server_url, "https://music.example.test");
    assert_eq!(committed.username, "alice");
    assert_eq!(committed.revision, 1);
    assert!(
        !text.contains("sekret"),
        "the password stays out of config.toml:\n{text}"
    );
    assert_eq!(
        load_service_secret(ServiceKind::Subsonic).as_deref(),
        Some("sekret")
    );
    #[cfg(unix)]
    assert_eq!(
        std::fs::metadata(crate::service_secret_path(ServiceKind::Subsonic))
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o600
    );
}

/// Contract: a repair of the same server is a fresh commit — the revision
/// rises by exactly one and the `[subsonic.music]` settings the settings save
/// owns survive it.
#[test]
fn a_same_server_subsonic_repair_raises_the_revision_and_keeps_the_music_settings() {
    let _guard = TestStateDirGuard::new();
    std::fs::write(
        config_path(),
        "[subsonic.music]\nlevels = [\"group\", \"album\"]\n",
    )
    .unwrap();

    assert_eq!(
        persist_subsonic_setup_and_secret(&setup(), "first-secret").unwrap(),
        1
    );
    assert_eq!(
        persist_subsonic_setup_and_secret(&setup(), "repaired-secret").unwrap(),
        2
    );

    let saved = crate::parse_config(&std::fs::read_to_string(config_path()).unwrap()).unwrap();
    assert_eq!(
        saved
            .subsonic_setup
            .expect("the repair stored a setup")
            .revision,
        2
    );
    assert_eq!(saved.subsonic_music.levels, ["group", "album"]);
    assert_eq!(
        load_service_secret(ServiceKind::Subsonic).as_deref(),
        Some("repaired-secret")
    );
}

/// Contract: a replacement with a different server clears the previous
/// setup's owned state before it commits the new setup, and the revision
/// rises once for the replacement.
#[test]
fn a_different_server_subsonic_replacement_clears_owned_state_first() {
    let _guard = TestStateDirGuard::new();
    persist_subsonic_setup_and_secret(&setup(), "first-secret").unwrap();

    let order = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let clear_order = std::sync::Arc::clone(&order);
    let restore_order = std::sync::Arc::clone(&order);
    let revision = replace_subsonic_setup_and_secret(
        &SubsonicSetup::new("https://other.example.test", "alice"),
        "replacement-secret",
        move || -> Result<(), ConfigError> {
            clear_order.lock().unwrap().push("clear");
            Ok(())
        },
        move || restore_order.lock().unwrap().push("restore"),
    )
    .unwrap();

    assert_eq!(revision, 2);
    assert_eq!(&*order.lock().unwrap(), &["clear"]);
    assert_eq!(saved_setup().server_url, "https://other.example.test");
    assert_eq!(
        load_service_secret(ServiceKind::Subsonic).as_deref(),
        Some("replacement-secret")
    );
}

/// Contract: a secret write that fails after the setup is on disk rolls the
/// setup back, so the working setup and its secret stay paired.
#[test]
fn a_failed_subsonic_secret_write_restores_the_setup() {
    let _guard = TestStateDirGuard::new();
    persist_subsonic_setup_and_secret(&setup(), "working-secret").unwrap();
    let before = std::fs::read(config_path()).unwrap();

    let result = subsonic_transaction(|config, _secret| {
        save_subsonic_setup_unlocked_at(
            &SubsonicSetup::new("https://candidate.example.test", "bob"),
            config,
        )?;
        Err(ConfigError::lifecycle("secret write rejected"))
    });

    let error = result.unwrap_err();
    assert!(error.is_lifecycle());
    assert_eq!(error.to_string(), "secret write rejected");
    assert_eq!(std::fs::read(config_path()).unwrap(), before);
    assert_eq!(saved_setup().username, "alice");
    assert_eq!(
        load_service_secret(ServiceKind::Subsonic).as_deref(),
        Some("working-secret")
    );
}

/// Contract: removal drops the setup keys and the secret, and leaves the other
/// Services' state alone.
#[test]
fn subsonic_removal_drops_the_setup_and_secret_only() {
    let _guard = TestStateDirGuard::new();
    std::fs::write(
        config_path(),
        "[server]\nurl = \"emby.example\"\nuser_id = \"emby-user\"\n[feeds]\nkeep = true\n[subsonic]\nurl = \"https://music.example.test\"\nusername = \"alice\"\n[subsonic.music]\naggregate_libraries = false\n",
    )
    .unwrap();
    save_service_secret(ServiceKind::Subsonic, "music-secret").unwrap();
    save_service_secret(ServiceKind::Emby, "emby-secret").unwrap();

    remove_subsonic_setup_and_secret().unwrap();

    let text = std::fs::read_to_string(config_path()).unwrap();
    let saved = crate::parse_config(&text).unwrap();
    assert!(
        saved.subsonic_setup.is_none(),
        "the setup keys rolled out:\n{text}"
    );
    assert!(text.contains("emby.example") && text.contains("[feeds]"));
    assert_eq!(load_service_secret(ServiceKind::Subsonic), None);
    assert_eq!(
        load_service_secret(ServiceKind::Emby).as_deref(),
        Some("emby-secret")
    );
}

/// Contract: a removal keeps `[subsonic.music]` — the levels and aggregation a
/// user set on purpose — so the next setup presents the library in the same
/// shape.
///
/// Regression: the removal used to take the whole `[subsonic]` table, so after
/// a Remove and a new setup the Music library fell back to the album-only
/// layout and every album showed under `Unknown Artist`.
#[test]
fn a_subsonic_removal_keeps_the_music_settings() {
    let _guard = TestStateDirGuard::new();
    std::fs::write(
        config_path(),
        "[subsonic]\nurl = \"https://music.example.test\"\nusername = \"alice\"\n[subsonic.music]\nlevels = [\"group\", \"album\"]\naggregate_libraries = false\n",
    )
    .unwrap();

    remove_subsonic_setup_and_secret().unwrap();

    let saved = crate::parse_config(&std::fs::read_to_string(config_path()).unwrap()).unwrap();
    assert!(saved.subsonic_setup.is_none(), "the setup is gone");
    assert_eq!(saved.subsonic_music.levels, ["group", "album"]);
    assert!(!saved.subsonic_music.aggregate_libraries);
}
