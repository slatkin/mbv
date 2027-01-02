#[cfg(test)]
use crate::{
    Config, EmbySetup, FeedSubscription, TestStateDirGuard, config_path, load_config,
    load_queue_state, load_service_secret, persist_emby_setup_and_secret,
    replace_emby_setup_and_secret, save_config_settings, save_queue_state, save_service_secret,
};
#[cfg(test)]
use mbv_queue::{FeedKind, QueueSource, QueueState, ServiceKind};

#[test]
fn different_server_replacement_clears_only_emby_owned_state() {
    let _guard = TestStateDirGuard::new();
    let mut config = Config {
        emby_setup: Some(EmbySetup::new("https://old.example", "old-user")),
        ..Config::default()
    };
    config.feeds.push(FeedSubscription {
        name: "News".into(),
        url: "https://feeds.example/news".into(),
        kind: FeedKind::Audio,
    });
    save_config_settings(&config).unwrap();
    save_service_secret(ServiceKind::Emby, "old-token").unwrap();
    save_queue_state(&QueueState {
        source: QueueSource::Unknown,
        items: vec![mbv_queue::QueueItem::Feed(mbv_queue::FeedEntry {
            guid: "feed-1".into(),
            title: "Episode".into(),
            enclosure_url: Some("https://feeds.example/episode.mp3".into()),
            link: None,
            mime_type: Some("audio/mpeg".into()),
            duration_ticks: None,
            pub_date_secs: None,
            feed_kind: Some(FeedKind::Audio),
            feed_id: None,
            position_ticks: 0,
            played: false,
            image_url: None,
        })],
        cursor: 0,
        last_played_content_id: None,
        last_played_item_id: None,
        last_played_completed: false,
        positions: std::collections::HashMap::default(),
    })
    .unwrap();

    let mut replacement = EmbySetup::new("https://new.example/", "new-user");
    replacement.revision = 2;
    replace_emby_setup_and_secret(&replacement, "new-token").unwrap();

    let state = load_queue_state().unwrap();
    assert_eq!(state.items.len(), 1);
    assert!(matches!(state.items[0], mbv_queue::QueueItem::Feed(_)));
    assert_eq!(
        load_service_secret(ServiceKind::Emby).as_deref(),
        Some("new-token")
    );
    assert_eq!(load_config().unwrap().feeds.len(), 1);
}

#[test]
fn persisted_setup_revision_round_trips_without_persisting_password() {
    let _guard = TestStateDirGuard::new();
    let mut setup = EmbySetup::new("https://emby.example", "user-1");
    setup.revision = 9;
    persist_emby_setup_and_secret(&setup, "long-lived-token").unwrap();
    let text = std::fs::read_to_string(config_path()).unwrap();
    assert!(text.contains("revision = 9"));
    assert!(!text.contains("long-lived-token"));
    assert!(!text.contains("password"));
    assert_eq!(load_config().unwrap().emby_setup.unwrap().revision, 9);
}

/// Contract (PR 1091 review, 2026-12-03): the Emby setup+secret transaction
/// holds the shared `config.toml.lock` across snapshot, save, and rollback,
/// so a concurrent whole-doc save — the `[snapcast]` update here — can
/// commit only before or after the transaction, never inside it, and the
/// rollback that restores the pre-transaction `config.toml` can never revert
/// that save. The injected secret write probes the concurrent writer and
/// then fails: `try_update_snapcast_setup_at` must be refused while the
/// transaction runs (the lock is held), the rollback must leave the
/// pre-transaction `[snapcast]` table and drop only the Emby keys, and the
/// same update must land once the transaction releases the lock — so the
/// probe's refusal is the lock, not a broken update path.
#[test]
fn an_emby_transaction_rolls_back_only_its_own_keys_while_a_snapcast_save_waits() {
    let scratch = crate::TestTempDir::new();
    let path = scratch.join("config.toml");
    std::fs::write(
        &path,
        "[snapcast]\nhost = \"snap.example\"\nport = 1780\nplay_here = false\n",
    )
    .unwrap();

    let result = crate::persist_emby_setup_and_secret_at(
        &EmbySetup::new("https://emby.example", "viewer"),
        "token",
        &path,
        &scratch.join("secrets/emby.json"),
        crate::save_emby_setup_unlocked_at,
        |_token, _secret_path| {
            let flip = |committed: Option<crate::SnapcastSetup>| {
                let mut next = committed.expect("a committed record");
                next.play_here = true;
                Some(next)
            };
            assert!(
                crate::try_update_snapcast_setup_at(&path, flip).is_err(),
                "the concurrent update waits for the transaction's lock"
            );
            Err(crate::ConfigError::admin("secret write rejected"))
        },
    );
    let error = result.unwrap_err();
    assert!(error.is_admin());
    assert_eq!(
        error.to_string(),
        "persist Emby secret: secret write rejected"
    );

    // The rollback restored the pre-transaction document: the Emby keys are
    // gone and the `[snapcast]` table it never snapshotted over is untouched.
    let saved = crate::parse_config(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert!(saved.emby_setup.is_none(), "the Emby keys rolled back");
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
