#[cfg(test)]
use crate::tests::SYS_ENV_LOCK;
#[cfg(test)]
use crate::{
    AudiobookshelfSetup, EmbySetup, TestStateDirGuard, audiobookshelf_transaction, config_path,
    load_config, load_library_position_state, load_service_secret,
    persist_audiobookshelf_setup_and_secret, persist_emby_setup_and_secret,
    persist_emby_setup_and_secret_at, remove_audiobookshelf_setup_and_secret_with_owned_state,
    replace_audiobookshelf_setup_and_secret, save_audiobookshelf_setup_unlocked_at,
    save_emby_setup_unlocked_at, save_library_position_state, save_service_secret,
    service_secret_path,
};
#[cfg(test)]
use mbv_queue::{LibraryPosition, LibraryPositionLevel, LibraryPositionState, ServiceKind};
#[cfg(test)]
use std::time::{SystemTime, UNIX_EPOCH};

#[test]
fn library_position_state_round_trips_by_library() {
    let _g = SYS_ENV_LOCK.lock().unwrap();
    crate::remove_test_env_var("MBV_SYSTEM");
    let temp = std::env::temp_dir().join(format!(
        "mbv-config-test-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    crate::set_test_env_var("XDG_STATE_HOME", &temp);

    let mut state = LibraryPositionState::default();
    state.libraries.insert(
        "lib-movies".into(),
        LibraryPosition {
            levels: vec![LibraryPositionLevel {
                fetched_rows: None,
                parent_id: "lib-movies".into(),
                title: "Movies".into(),
                focused_item_id: Some("movie-2".into()),
                cursor_index: 7,
                item_types: Some("Movie".into()),
                unplayed_only: false,
                sort_by: "SortName".into(),
                sort_order: "Ascending".into(),
                letter_filter_index: None,
                tv_content_mode: None,
                library_total: None,
            }],
            feed_selected_group: 0,
            feed_video_cursor: 0,
            feed_video_scroll: 0,
        },
    );

    save_library_position_state(&state);

    assert_eq!(load_library_position_state(), state);

    crate::remove_test_env_var("XDG_STATE_HOME");
    let _ = std::fs::remove_dir_all(temp);
}

#[cfg(test)]
fn transaction_test_paths() -> (std::path::PathBuf, std::path::PathBuf, std::path::PathBuf) {
    let root = std::env::temp_dir().join(format!("mbv-emby-transaction-{}", uuid::Uuid::new_v4()));
    let config = root.join("config.toml");
    let secret = root.join("secrets/emby.json");
    let _ = std::fs::create_dir_all(secret.parent().unwrap());
    (root, config, secret)
}

#[test]
fn emby_setup_persistence_removes_legacy_credentials_and_preserves_unrelated_toml() {
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt;
    let _guard = TestStateDirGuard::new();
    std::fs::write(
        config_path(),
        "[server]\nurl = \"old\"\nuser_id = \"old-user\"\nusername = \"alice\"\npassword = \"secret\"\napi_key = \"key\"\n[general]\nkeep = true\n",
    )
    .unwrap();
    persist_emby_setup_and_secret(&EmbySetup::new("https://new/", "new-user"), "new-token")
        .unwrap();
    let doc: toml::Value =
        toml::from_str(&std::fs::read_to_string(config_path()).unwrap()).unwrap();
    let server = doc.get("server").unwrap().as_table().unwrap();
    assert_eq!(server["url"].as_str(), Some("https://new"));
    assert_eq!(server["user_id"].as_str(), Some("new-user"));
    for key in ["username", "password", "api_key"] {
        assert!(!server.contains_key(key), "legacy key remained: {key}");
    }
    persist_emby_setup_and_secret(
        &EmbySetup::new("https://new/", "new-user").with_username("Alice"),
        "new-token",
    )
    .unwrap();
    let doc: toml::Value =
        toml::from_str(&std::fs::read_to_string(config_path()).unwrap()).unwrap();
    // The saved account name survives a reload: the settings page shows it.
    assert_eq!(doc["server"]["username"].as_str(), Some("Alice"));
    assert_eq!(doc["general"]["keep"].as_bool(), Some(true));
    assert_eq!(
        load_service_secret(ServiceKind::Emby).as_deref(),
        Some("new-token")
    );
    #[cfg(unix)]
    assert_eq!(
        std::fs::metadata(service_secret_path(ServiceKind::Emby))
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o600
    );
}

#[test]
fn emby_setup_transaction_restores_exact_files_on_either_write_failure() {
    let (root, config, secret) = transaction_test_paths();
    let old_config = b"[server]\nurl = \"old\"\nuser_id = \"old-user\"\n";
    let old_secret = b"old secret bytes";
    std::fs::write(&config, old_config).unwrap();
    std::fs::write(&secret, old_secret).unwrap();
    let setup = EmbySetup::new("https://new", "new-user");

    let result = persist_emby_setup_and_secret_at(
        &setup,
        "new-token",
        &config,
        &secret,
        |_setup, _path| Err(crate::ConfigError::admin("setup write rejected")),
        |_token, _path| -> Result<(), crate::ConfigError> { Ok(()) },
    );
    let error = result.unwrap_err();
    assert!(error.is_admin());
    assert_eq!(
        error.to_string(),
        "persist Emby setup: setup write rejected"
    );
    assert_eq!(std::fs::read(&config).unwrap(), old_config);
    assert_eq!(std::fs::read(&secret).unwrap(), old_secret);

    let result = persist_emby_setup_and_secret_at(
        &setup,
        "new-token",
        &config,
        &secret,
        // The transaction holds the shared config lock, so the injected save
        // is the unlocked body — the locked one would deadlock on a second
        // `flock` from this process (PR 1091 review, 2026-12-03).
        save_emby_setup_unlocked_at,
        |_token, _path| Err(crate::ConfigError::admin("secret write rejected")),
    );
    let error = result.unwrap_err();
    assert!(error.is_admin());
    assert_eq!(
        error.to_string(),
        "persist Emby secret: secret write rejected"
    );
    assert_eq!(std::fs::read(&config).unwrap(), old_config);
    assert_eq!(std::fs::read(&secret).unwrap(), old_secret);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn emby_setup_transaction_rejects_arbitrary_snapshot_read_errors_before_writing() {
    let (root, config, secret) = transaction_test_paths();
    std::fs::write(&config, b"placeholder").unwrap();
    std::fs::remove_file(&config).unwrap();
    std::fs::create_dir(&config).unwrap();
    let old_secret = b"old secret bytes";
    std::fs::write(&secret, old_secret).unwrap();
    let called = std::cell::Cell::new(false);
    let result = persist_emby_setup_and_secret_at(
        &EmbySetup::new("https://new", "new-user"),
        "new-token",
        &config,
        &secret,
        |_setup, _path| -> Result<(), crate::ConfigError> {
            called.set(true);
            Ok(())
        },
        |_token, _path| -> Result<(), crate::ConfigError> { Ok(()) },
    );
    let error = result.unwrap_err();
    assert!(error.is_admin());
    assert!(!called.get());
    assert_eq!(std::fs::read(&secret).unwrap(), old_secret);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn audiobookshelf_revision_advances_per_commit() {
    let _guard = TestStateDirGuard::new();
    assert_eq!(
        persist_audiobookshelf_setup_and_secret(
            &AudiobookshelfSetup::new("https://books.example"),
            "first-secret",
        )
        .unwrap(),
        1
    );
    // Same-server repair advances the persisted revision without a clear.
    assert_eq!(
        persist_audiobookshelf_setup_and_secret(
            &AudiobookshelfSetup::new("https://books.example"),
            "repaired-secret",
        )
        .unwrap(),
        2
    );
    // Different-server replacement advances again.
    assert_eq!(
        replace_audiobookshelf_setup_and_secret(
            &AudiobookshelfSetup::new("https://new-books.example"),
            "replacement-secret",
            || -> Result<(), crate::ConfigError> { Ok(()) },
            || {},
        )
        .unwrap(),
        3
    );
    assert_eq!(
        load_config()
            .unwrap()
            .audiobookshelf_setup
            .unwrap()
            .revision,
        3
    );
}

#[test]
fn audiobookshelf_lifecycle_isolated_and_ordered() {
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt;
    let _guard = TestStateDirGuard::new();
    std::fs::write(
        config_path(),
        "[server]\nurl = \"emby.example\"\nuser_id = \"emby-user\"\n[feeds]\nkeep = true\n",
    )
    .unwrap();
    save_service_secret(ServiceKind::Emby, "emby-secret").unwrap();
    persist_audiobookshelf_setup_and_secret(
        &AudiobookshelfSetup::new("https://books.example/"),
        "books-secret",
    )
    .unwrap();
    let doc: toml::Value =
        toml::from_str(&std::fs::read_to_string(config_path()).unwrap()).unwrap();
    assert_eq!(
        doc["audiobookshelf"]["url"].as_str(),
        Some("https://books.example")
    );
    assert!(
        !std::fs::read_to_string(config_path())
            .unwrap()
            .contains("books-secret")
    );
    #[cfg(unix)]
    {
        assert_eq!(
            std::fs::metadata(service_secret_path(ServiceKind::Audiobookshelf))
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o600
        );
    };

    let owned_state = std::sync::Arc::new(std::sync::Mutex::new("preserved"));
    persist_audiobookshelf_setup_and_secret(
        &AudiobookshelfSetup::new("https://books.example"),
        "repaired-books-secret",
    )
    .unwrap();
    assert_eq!(*owned_state.lock().unwrap(), "preserved");

    let order = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let clear_order = std::sync::Arc::clone(&order);
    let restore_order = std::sync::Arc::clone(&order);
    replace_audiobookshelf_setup_and_secret(
        &AudiobookshelfSetup::new("https://new-books.example"),
        "new-books-secret",
        move || -> Result<(), crate::ConfigError> {
            clear_order.lock().unwrap().push("clear");
            Ok(())
        },
        move || restore_order.lock().unwrap().push("restore"),
    )
    .unwrap();
    assert_eq!(&*order.lock().unwrap(), &["clear"]);
    assert_eq!(
        load_service_secret(ServiceKind::Audiobookshelf).as_deref(),
        Some("new-books-secret")
    );
    assert_eq!(
        load_service_secret(ServiceKind::Emby).as_deref(),
        Some("emby-secret")
    );

    let remove_order = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let remove_clear = std::sync::Arc::clone(&remove_order);
    remove_audiobookshelf_setup_and_secret_with_owned_state(
        move || -> Result<(), crate::ConfigError> {
            remove_clear.lock().unwrap().push("clear");
            Ok(())
        },
        || panic!("owned-state restore is not expected"),
    )
    .unwrap();
    assert_eq!(&*remove_order.lock().unwrap(), &["clear"]);
    assert!(load_service_secret(ServiceKind::Audiobookshelf).is_none());
    let config = std::fs::read_to_string(config_path()).unwrap();
    assert!(!config.contains("audiobookshelf"));
    assert!(config.contains("emby.example"));
    assert!(config.contains("[feeds]"));
}

#[test]
fn failed_audiobookshelf_transaction_leaves_working_state() {
    let _guard = TestStateDirGuard::new();
    persist_audiobookshelf_setup_and_secret(
        &AudiobookshelfSetup::new("https://working.example"),
        "working-secret",
    )
    .unwrap();
    let before = std::fs::read(config_path()).unwrap();

    let result = audiobookshelf_transaction(|config, _secret| {
        save_audiobookshelf_setup_unlocked_at(
            &AudiobookshelfSetup::new("https://candidate.example"),
            config,
        )?;
        Err(crate::ConfigError::lifecycle(
            "candidate persistence rejected",
        ))
    });
    assert!(result.unwrap_err().is_lifecycle());
    assert_eq!(std::fs::read(config_path()).unwrap(), before);
    assert_eq!(
        load_service_secret(ServiceKind::Audiobookshelf),
        Some("working-secret".into())
    );
}

/// Contract (PR 1091 review, 2026-12-03): the Audiobookshelf setup+secret
/// transaction holds the shared `config.toml.lock` across snapshot, save,
/// and rollback, so a concurrent whole-doc save — the `[snapcast]` update
/// here — can commit only before or after the transaction, never inside it,
/// and the rollback that restores the pre-transaction `config.toml` can
/// never revert that save. The injected operation probes the concurrent
/// writer after the Audiobookshelf setup save and then fails:
/// `try_update_snapcast_setup_at` must be refused while the transaction
/// runs (the lock is held), the rollback must leave the pre-transaction
/// `[snapcast]` table and drop only the Audiobookshelf keys, and the same
/// update must land once the transaction releases the lock — so the
/// probe's refusal is the lock, not a broken update path.
#[test]
fn an_audiobookshelf_transaction_rolls_back_only_its_own_keys_while_a_snapcast_save_waits() {
    let scratch = crate::TestTempDir::new();
    let path = scratch.join("config.toml");
    std::fs::write(
        &path,
        "[snapcast]\nhost = \"snap.example\"\nport = 1780\nplay_here = false\n",
    )
    .unwrap();

    let result = crate::audiobookshelf_transaction_at(
        &path,
        &scratch.join("secrets/audiobookshelf.json"),
        |config, _secret| {
            crate::save_audiobookshelf_setup_unlocked_at(
                &AudiobookshelfSetup::new("https://books.example"),
                config,
            )?;
            let flip = |committed: Option<crate::SnapcastSetup>| {
                let mut next = committed.expect("a committed record");
                next.play_here = true;
                Some(next)
            };
            assert!(
                crate::try_update_snapcast_setup_at(&path, flip).is_err(),
                "the concurrent update waits for the transaction's lock"
            );
            Err(crate::ConfigError::lifecycle("secret write rejected"))
        },
    );
    let error = result.unwrap_err();
    assert!(error.is_lifecycle());
    assert_eq!(error.to_string(), "secret write rejected");

    // The rollback restored the pre-transaction document: the Audiobookshelf
    // keys are gone and the `[snapcast]` table it never snapshotted over is
    // untouched.
    let saved = crate::parse_config(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert!(
        saved.audiobookshelf_setup.is_none(),
        "the Audiobookshelf keys rolled back"
    );
    assert!(!saved.snapcast_setup.expect("the table survives").play_here);

    // The waiting writer commits now that the transaction released the lock.
    crate::update_snapcast_setup_at(&path, |committed| {
        let mut next = committed.expect("a committed record");
        next.play_here = true;
        Some(next)
    })
    .unwrap();
    let saved = crate::parse_config(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert!(saved.snapcast_setup.expect("the table survives").play_here);
}

#[test]
fn load_library_position_state_defaults_for_missing_or_invalid_file() {
    let _g = SYS_ENV_LOCK.lock().unwrap();
    crate::remove_test_env_var("MBV_SYSTEM");
    let temp = std::env::temp_dir().join(format!(
        "mbv-config-test-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let state_dir = temp.join("mbv");
    std::fs::create_dir_all(&state_dir).unwrap();
    crate::set_test_env_var("XDG_STATE_HOME", &temp);

    assert_eq!(
        load_library_position_state(),
        LibraryPositionState::default()
    );

    std::fs::write(state_dir.join("library_position_state.json"), "{not json").unwrap();

    assert_eq!(
        load_library_position_state(),
        LibraryPositionState::default()
    );

    crate::remove_test_env_var("XDG_STATE_HOME");
    let _ = std::fs::remove_dir_all(temp);
}

/// #361 collapsed the old `{default, power}` two-scope shape down to a
/// bare `LibraryPosition` per library. A pre-#361 on-disk file still has
/// the nested shape; per decision 7 in the #361 plan, that file is not
/// migrated -- it loads as empty (all libraries reset to root) rather
/// than failing or panicking.
#[test]
fn legacy_nested_scope_shape_loads_as_empty_without_error() {
    let _g = SYS_ENV_LOCK.lock().unwrap();
    crate::remove_test_env_var("MBV_SYSTEM");
    let temp = std::env::temp_dir().join(format!(
        "mbv-config-test-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let state_dir = temp.join("mbv");
    std::fs::create_dir_all(&state_dir).unwrap();
    crate::set_test_env_var("XDG_STATE_HOME", &temp);

    let legacy = serde_json::json!({
        "libraries": {
            "lib-1": {
                "default": { "levels": [{"parent_id": "p", "title": "t"}] },
                "power": { "levels": [{"parent_id": "p2", "title": "t2"}] }
            }
        }
    });
    std::fs::write(
        state_dir.join("library_position_state.json"),
        serde_json::to_string(&legacy).unwrap(),
    )
    .unwrap();

    let state = load_library_position_state();
    let restored = state.libraries.get("lib-1").expect("entry present");
    assert!(
        restored.levels.is_empty(),
        "legacy nested scopes must not be salvaged -- library resets to root"
    );

    crate::remove_test_env_var("XDG_STATE_HOME");
    let _ = std::fs::remove_dir_all(temp);
}
