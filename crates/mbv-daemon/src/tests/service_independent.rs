use super::*;

/// Stores an Emby, an Audiobookshelf, and a Subsonic setup with its Service
/// secret, as an earlier `mbvd --connect` left them on the host.
fn store_every_service_setup() {
    mbv_config::persist_emby_setup_and_secret(
        &mbv_config::EmbySetup::new("https://emby.example.test", "owner-user"),
        "stored-emby-token",
    )
    .unwrap();
    mbv_config::persist_audiobookshelf_setup_and_secret(
        &mbv_config::AudiobookshelfSetup::new("https://books.example.test"),
        "stored-abs-key",
    )
    .unwrap();
    mbv_config::persist_subsonic_setup_and_secret(
        &mbv_config::SubsonicSetup::new("https://music.example.test", "alice"),
        "stored-subsonic-password",
    )
    .unwrap();
}

/// Contract: spec *Packaged daemon starts without a Remote Service*, scenarios
/// *Stored Emby setup is present at startup* and *Earlier Service setup is on
/// disk* — a packaged startup reads its stored Emby setup
/// into an Emby runtime, and holds no Audiobookshelf or Subsonic runtime, also
/// when every Service setup and Service secret file is on disk.
#[test]
fn packaged_startup_context_reads_only_the_stored_emby_setup() {
    let _guard = mbv_config::TestStateDirGuard::new();
    store_every_service_setup();
    let config = mbv_config::load_config().expect("the owner configuration loads");
    assert!(
        config.emby_setup.is_some()
            && config.audiobookshelf_setup.is_some()
            && config.subsonic_setup.is_some(),
        "the fixture stores all three Service setups"
    );

    let startup = DaemonStartupContext::new(config, DaemonRole::Packaged);

    assert_eq!(startup.role, DaemonRole::Packaged);
    let emby = startup
        .emby
        .as_ref()
        .expect("a packaged startup holds the stored Emby runtime");
    let client = emby.client.lock().unwrap();
    assert_eq!(
        (client.config.server_url.as_str(), client.token.as_str()),
        ("https://emby.example.test", "stored-emby-token"),
        "the Emby runtime reads the stored setup and secret"
    );
    assert!(
        startup.audiobookshelf.is_none() && startup.subsonic.is_none(),
        "a packaged startup holds no Audiobookshelf or Subsonic runtime"
    );
}

/// Contract: spec *Packaged daemon rereads a rotated Emby token* — an Emby run
/// on a packaged `mbvd` fails after a stored secret for the same server
/// changed, and later Emby requests use the new token — and spec *Packaged
/// mbvd takes Service credentials only from its queue*, scenario *Queue
/// enrichment uses the held credential*: the Audiobookshelf readers still take
/// the runtime's carried key.
#[test]
fn a_packaged_owner_rereads_a_rotated_emby_secret_and_holds_its_audiobookshelf_key() {
    let _guard = mbv_config::TestStateDirGuard::new();
    store_every_service_setup();
    let mut t = super::r#loop::test_loop_with_role(DaemonRole::Packaged);
    t.event_loop.client.lock().unwrap().token = "held-emby-token".into();
    t.event_loop.audiobookshelf_runtime = Some(AudiobookshelfOwnerContext {
        setup: mbv_config::AudiobookshelfSetup::new("https://books.example.test"),
        api_key: "held-abs-key".into(),
        device_id: "held-device".into(),
        generation: SetupGeneration::default(),
    });
    let run_identity = t
        .event_loop
        .player
        .status
        .lock()
        .unwrap()
        .sequence_generation;

    t.event_loop
        .handle_event(DaemonEvent::Player(PlayerEvent::Stopped {
            slot_id: None,
            run_identity,
            position_ticks: 0,
            played: false,
            consume: false,
            error: Some("the run failed".into()),
        }));

    assert_eq!(
        t.event_loop.client.lock().unwrap().token,
        "stored-emby-token",
        "a failed run rereads the changed stored Emby secret for later requests"
    );
    assert_eq!(
        t.event_loop
            .player
            .emby_credentials()
            .map(|(_server_url, token)| token),
        Some("stored-emby-token".to_string()),
        "the player's submit credentials carry the reread token too"
    );
    let abs = crate::cast_resolve::abs_cast_context(
        t.event_loop
            .audiobookshelf_runtime
            .as_ref()
            .expect("the held Audiobookshelf runtime"),
    )
    .expect("the held key builds the Audiobookshelf context");
    assert_eq!(
        abs.credential, "held-abs-key",
        "the Audiobookshelf readers use the held key, not the leftover secret"
    );
}

/// Contract: spec `ctrl-protocol` — *Packaged owner-service reconciliation is
/// local-only*: a packaged `mbvd` applies `ApplyServiceSetup` for Emby on its
/// local Unix ctrl socket, from the setup and Service secret its own storage
/// holds, and refuses Audiobookshelf and Subsonic with `UnsupportedService` on
/// every transport, because it stores none of theirs: the setups on its host
/// change no other runtime.
#[rstest]
#[case::emby_applied(mbv_queue::ServiceKind::Emby, None)]
#[case::subsonic_unsupported(
    mbv_queue::ServiceKind::Subsonic,
    Some(ServiceSetupRejection::UnsupportedService)
)]
fn a_packaged_owner_reconciles_only_the_emby_setup(
    #[case] kind: mbv_queue::ServiceKind,
    #[case] expected: Option<ServiceSetupRejection>,
) {
    let _guard = mbv_config::TestStateDirGuard::new();
    store_every_service_setup();
    let revision = mbv_config::load_config()
        .expect("the owner configuration loads")
        .emby_setup
        .expect("the fixture stores the Emby setup")
        .revision;
    let mut t = super::r#loop::test_loop_with_role(DaemonRole::Packaged);
    let (client_id, _client_rx) = connect_client(&mut t.event_loop.ctrl_clients.lock().unwrap());
    let (reply_tx, reply_rx) = mpsc::channel();

    t.event_loop.handle_event(DaemonEvent::Ctrl(
        CtrlCmd::ApplyServiceSetup { kind, revision },
        client_id,
        reply_tx,
    ));

    match (expected, recv_event(&reply_rx)) {
        (
            None,
            CtrlEvent::ServiceSetupApplied {
                kind: applied,
                revision: applied_revision,
            },
        ) => {
            assert_eq!(applied, kind);
            assert_eq!(applied_revision, revision);
        }
        (
            Some(reason),
            CtrlEvent::ServiceSetupRejected {
                kind: rejected,
                revision: rejected_revision,
                reason: rejected_with,
            },
        ) => {
            assert_eq!(rejected, kind);
            assert_eq!(
                rejected_revision, revision,
                "the answer echoes the requested revision"
            );
            assert_eq!(rejected_with, reason);
        }
        (expected, other) => panic!("expected {expected:?} for {kind:?}, got {other:?}"),
    }

    if expected.is_none() {
        let emby = t
            .event_loop
            .emby_runtime
            .as_ref()
            .expect("the applied Emby setup installs the Emby runtime");
        assert_eq!(
            emby.client.lock().unwrap().token,
            "stored-emby-token",
            "the runtime reads the Emby setup and Service secret from the owner's storage"
        );
    } else {
        assert!(
            t.event_loop.emby_runtime.is_none(),
            "a refused setup installs no Emby runtime"
        );
    }
    assert!(
        t.event_loop.audiobookshelf_runtime.is_none() && t.event_loop.subsonic_runtime.is_none(),
        "a packaged owner installs no Audiobookshelf or Subsonic runtime, also when its host stores one"
    );
}

/// Contract: the Local run entry point refuses a startup whose role is not
/// `DaemonRole::Local`, so a packaged startup can never reach it together
/// with the `LocalOutputHooks` that express a remote output (spec "Packaged
/// runtime setup has no remote-output choice").
#[test]
fn run_local_with_options_refuses_a_packaged_startup() {
    let startup = DaemonStartupContext {
        role: DaemonRole::Packaged,
        config: Config::default(),
        emby: None,
        audiobookshelf: None,
        subsonic: None,
        filesystem_share: None,
        external_mpv_ipc: None,
        shutdown: None,
    };
    let error = run_local_with_options(
        startup,
        false,
        DaemonRuntimeHooks {
            on_player_ready: Box::new(|_| {}),
            on_tray_ready: Box::new(|_| None),
            open_command: Box::new(|_| Err(String::new())),
            notify: Box::new(|_| {}),
            on_started: Box::new(|_| {}),
        },
        LocalOutputHooks {
            cast_connector: local_cast_connector(),
            emby_session_output: false,
            output_devices: None,
            follow_remote: None,
        },
    )
    .expect_err("a packaged startup is refused on the Local entry");

    assert!(
        matches!(error, LocalStartupError::NotLocal(DaemonRole::Packaged)),
        "the refusal names the packaged role: {error}"
    );
    assert!(
        error.to_string().contains("Local"),
        "the refusal states the role rule: {error}"
    );
}

#[test]
fn audiobookshelf_reconciliation_installs_context_and_enables_admission() {
    let _guard = mbv_config::TestStateDirGuard::new();
    mbv_config::persist_audiobookshelf_setup_and_secret(
        &mbv_config::AudiobookshelfSetup::new("https://books.example"),
        "owner-secret",
    )
    .unwrap();

    let item = abs_qi("library-a", "episode-1");
    assert!(
        !daemon_admits(&item, &admission()),
        "without installed runtime the item is ineligible"
    );

    let mut current = None;
    reconcile_abs(1, &mut current).unwrap();
    assert!(
        current.is_some(),
        "matching revision installs the Audiobookshelf owner context"
    );

    assert!(
        daemon_admits(
            &item,
            &DaemonAdmission {
                services: OwnerServices {
                    audiobookshelf: true,
                    ..Default::default()
                },
                ..admission()
            }
        ),
        "installed runtime enables Audiobookshelf admission"
    );
}

#[test]
fn emby_absence_keeps_feed_admission_and_rejects_emby_admission() {
    let feed = QueueItem::Feed(FeedEntry {
        guid: "feed-1".into(),
        title: "Episode".into(),
        enclosure_url: Some("https://example.test/episode.mp3".into()),
        link: None,
        mime_type: Some("audio/mpeg".into()),
        duration_ticks: None,
        pub_date_secs: None,
        feed_kind: Some(mbv_queue::FeedKind::Audio),
        feed_id: None,
        position_ticks: 0,
        played: false,
        image_url: None,
    });
    assert!(daemon_admits(&feed, &admission()));
    assert!(!daemon_admits(
        &emby_qi("old", "Video", "Movie"),
        &admission()
    ));
}

#[test]
fn absent_emby_websocket_is_a_noop_for_ctrl_and_queue_state() {
    let player = cold_player();
    let registry = Arc::new(Mutex::new(CtrlClients::default()));
    let (id, rx) = {
        let mut clients = registry.lock().unwrap();
        connect_client(&mut clients)
    };
    let mut queue = crate::tests::empty_queue();
    let mut source = QueueSource::Unknown;
    let mut transitions = mbv_player::transition::OwnerTransitionState::default();
    handle_ws(
        WsEvent::TogglePause,
        None,
        &player,
        false,
        &mut queue,
        &mut source,
        &mut transitions,
        &shared_queue_state(),
        &registry,
    );
    assert!(registry.lock().unwrap().has_client(id));
    assert!(rx.try_recv().is_err());
    assert!(queue.is_empty());
}

#[test]
fn owner_administration_is_local_transport_only() {
    assert!(owner_admin_transport_allowed(
        DaemonRole::Packaged,
        mbv_queue::ServiceKind::Emby,
        Some(CtrlTransport::Local)
    ));
    assert!(!owner_admin_transport_allowed(
        DaemonRole::Packaged,
        mbv_queue::ServiceKind::Emby,
        Some(CtrlTransport::Tcp)
    ));
    assert!(!owner_admin_transport_allowed(
        DaemonRole::Packaged,
        mbv_queue::ServiceKind::Emby,
        None
    ));
    // The user-owned Local daemon may reconcile Audiobookshelf but not Emby.
    assert!(owner_admin_transport_allowed(
        DaemonRole::Local,
        mbv_queue::ServiceKind::Audiobookshelf,
        Some(CtrlTransport::Local)
    ));
    assert!(!owner_admin_transport_allowed(
        DaemonRole::Local,
        mbv_queue::ServiceKind::Emby,
        Some(CtrlTransport::Local)
    ));
    // The Filesystem setup reaches the Local Owner's share registry, and only
    // over its own Unix socket (add-filesystem-service design D8).
    assert!(owner_admin_transport_allowed(
        DaemonRole::Local,
        mbv_queue::ServiceKind::Filesystem,
        Some(CtrlTransport::Local)
    ));
    assert!(!owner_admin_transport_allowed(
        DaemonRole::Local,
        mbv_queue::ServiceKind::Filesystem,
        Some(CtrlTransport::Tcp)
    ));
}

#[test]
fn audiobookshelf_reconciliation_rejects_revision_mismatch_without_state_change() {
    let _guard = mbv_config::TestStateDirGuard::new();
    mbv_config::persist_audiobookshelf_setup_and_secret(
        &mbv_config::AudiobookshelfSetup::new("https://books.example"),
        "owner-secret",
    )
    .unwrap();

    let mut current = None;
    reconcile_abs(1, &mut current).unwrap();
    assert!(current.is_some(), "matching revision must install context");
    let pre = current.as_ref().unwrap().generation;

    let result = reconcile_abs(2, &mut current);
    assert!(
        matches!(result, Err(ServiceSetupRejection::RevisionMismatch)),
        "mismatched revision must be rejected, got {result:?}"
    );
    assert_eq!(
        current.as_ref().unwrap().generation,
        pre,
        "a rejected reconciliation must not change the installed runtime"
    );
}

#[test]
fn audiobookshelf_reconciliation_reports_storage_unavailable_without_state_change() {
    let _guard = mbv_config::TestStateDirGuard::new();
    mbv_config::persist_audiobookshelf_setup_and_secret(
        &mbv_config::AudiobookshelfSetup::new("https://books.example"),
        "owner-secret",
    )
    .unwrap();

    let mut current = None;
    reconcile_abs(1, &mut current).unwrap();
    assert!(current.is_some());
    let pre = current.as_ref().unwrap().generation;

    // Drop the Service secret so the owner context can no longer be loaded.
    mbv_config::clear_service_secret(mbv_queue::ServiceKind::Audiobookshelf);

    let result = reconcile_abs(1, &mut current);
    assert!(
        matches!(result, Err(ServiceSetupRejection::StorageUnavailable)),
        "unreadable storage must be rejected, got {result:?}"
    );
    assert_eq!(
        current.as_ref().unwrap().generation,
        pre,
        "a rejected reconciliation must not change the installed runtime"
    );
}

#[test]
fn audiobookshelf_reconciliation_drops_context_when_setup_is_absent() {
    let _guard = mbv_config::TestStateDirGuard::new();
    mbv_config::persist_audiobookshelf_setup_and_secret(
        &mbv_config::AudiobookshelfSetup::new("https://books.example"),
        "owner-secret",
    )
    .unwrap();

    let mut current = None;
    reconcile_abs(1, &mut current).unwrap();
    assert!(
        current.is_some(),
        "setup must install context before removal"
    );

    mbv_config::remove_audiobookshelf_setup_and_secret().unwrap();
    reconcile_abs(1, &mut current).unwrap();
    assert!(
        current.is_none(),
        "removal signal must drop the Audiobookshelf owner context"
    );
}

// A reconcile fixture with a specific canonical queue so the replacement and
// removal paths can assert Bound-slot purge alongside context changes.
fn reconcile_abs_with_queue(
    revision: u64,
    current: &mut Option<super::AudiobookshelfOwnerContext>,
    queue: &mut PlaybackQueue,
    source: &mut QueueSource,
) -> Result<(), ServiceSetupRejection> {
    let player = cold_player();
    let shared = shared_queue_state();
    let clients = Arc::new(Mutex::new(CtrlClients::default()));
    let client = Arc::new(Mutex::new(mbv_emby::EmbyClient::new(Config::default())));
    let (merged_tx, _merged_rx) = mpsc::channel::<DaemonEvent>();
    let mut owner = DaemonPlayerOwner::default();
    owner.core.queue = std::mem::replace(queue, crate::tests::empty_queue());
    owner.core.source = std::mem::replace(source, QueueSource::Unknown);
    let result = reconcile_packaged_audiobookshelf(
        revision,
        current,
        &mut DaemonOwnerContext {
            player: &player,
            client: &client,
            owner: &mut owner,
            shared_queue: &shared,
            ctrl_clients: &clients,
            merged_tx: &merged_tx,
            audiobookshelf: None,
            subsonic: None,
            filesystem_share: None,
        },
    );
    *queue = owner.core.queue;
    *source = owner.core.source;
    result
}

#[test]
fn audiobookshelf_replacement_finalizes_and_purges_abs_slots() {
    let _guard = mbv_config::TestStateDirGuard::new();
    mbv_config::persist_audiobookshelf_setup_and_secret(
        &mbv_config::AudiobookshelfSetup::new("https://a.example"),
        "secret-a",
    )
    .unwrap();

    let mut queue = PlaybackQueue::from_queue_items(
        vec![abs_qi("li_1", "ep_1"), emby_qi("movie1", "Video", "Movie")],
        Some(0),
        crate::tests::revision_mint(),
    );
    let mut source = QueueSource::Remote;

    let mut current = None;
    reconcile_abs_with_queue(1, &mut current, &mut queue, &mut source).unwrap();
    assert!(current.is_some(), "initial setup installs context");

    // Replace with a different server.
    mbv_config::replace_audiobookshelf_setup_and_secret(
        &mbv_config::AudiobookshelfSetup::new("https://b.example"),
        "secret-b",
        || -> Result<(), mbv_config::ConfigError> { Ok(()) },
        || {},
    )
    .unwrap();

    reconcile_abs_with_queue(2, &mut current, &mut queue, &mut source).unwrap();

    assert_eq!(
        queue.len(),
        1,
        "replacement purges the ABS slot and keeps the Emby slot"
    );
    assert!(queue.slots()[0].item.is_emby());
    assert!(
        queue
            .slots()
            .iter()
            .all(|slot| !slot.item.is_audiobookshelf()),
        "no Audiobookshelf slot may survive a different-server replacement"
    );
    assert_eq!(
        current.as_ref().unwrap().setup.server_url,
        "https://b.example",
        "replacement installs the new server context"
    );
}

#[test]
fn audiobookshelf_disconnect_stops_queue_and_purges_abs_slots() {
    let _guard = mbv_config::TestStateDirGuard::new();
    mbv_config::persist_audiobookshelf_setup_and_secret(
        &mbv_config::AudiobookshelfSetup::new("https://a.example"),
        "secret-a",
    )
    .unwrap();

    let mut queue = PlaybackQueue::from_queue_items(
        vec![
            abs_qi("li_1", "ep_1"),
            book_qi("book_1"),
            emby_qi("movie1", "Video", "Movie"),
            QueueItem::Feed(FeedEntry {
                guid: "feed-1".into(),
                title: "Episode".into(),
                enclosure_url: Some("https://example.test/episode.mp3".into()),
                link: None,
                mime_type: Some("audio/mpeg".into()),
                duration_ticks: None,
                pub_date_secs: None,
                feed_kind: Some(mbv_queue::FeedKind::Audio),
                feed_id: None,
                position_ticks: 0,
                played: false,
                image_url: None,
            }),
        ],
        Some(0),
        crate::tests::revision_mint(),
    );
    let mut source = QueueSource::Remote;

    let mut current = None;
    reconcile_abs_with_queue(1, &mut current, &mut queue, &mut source).unwrap();
    assert!(current.is_some());

    // Removal (the daemon-side effect of `mbvd --disconnect abs`).
    mbv_config::remove_audiobookshelf_setup_and_secret().unwrap();
    reconcile_abs_with_queue(0, &mut current, &mut queue, &mut source).unwrap();

    assert!(current.is_none(), "removal drops the owner context");
    assert_eq!(
        queue.len(),
        2,
        "ABS episode and book slots purged, Emby and Feed slots retained"
    );
    assert!(
        queue.slots()[0].item.is_emby() && queue.slots()[1].item.is_feed(),
        "Emby and Feed slots must remain in canonical order"
    );
    assert!(
        queue
            .slots()
            .iter()
            .all(|slot| !slot.item.is_audiobookshelf()),
        "no Audiobookshelf episode or book slot may survive a disconnect"
    );
}

#[test]
fn every_setup_rejection_reason_is_wire_representable() {
    for reason in [
        ServiceSetupRejection::UnsupportedService,
        ServiceSetupRejection::RevisionMismatch,
        ServiceSetupRejection::StorageUnavailable,
        ServiceSetupRejection::TransitionRejected,
    ] {
        let event = CtrlEvent::ServiceSetupRejected {
            kind: mbv_queue::ServiceKind::Emby,
            revision: 4,
            reason,
        };
        let decoded: CtrlEvent =
            serde_json::from_str(&serde_json::to_string(&event).unwrap()).unwrap();
        assert!(
            matches!(decoded, CtrlEvent::ServiceSetupRejected { reason: decoded_reason, .. } if decoded_reason == reason)
        );
    }
}
use mbv_ctrl::ServiceSetupRejection;

#[test]
fn daemon_install_audiobookshelf_context_enables_player_admission() {
    let _guard = mbv_config::TestStateDirGuard::new();
    mbv_config::persist_audiobookshelf_setup_and_secret(
        &mbv_config::AudiobookshelfSetup::new("https://books.example"),
        "owner-secret",
    )
    .unwrap();
    let runtime = super::AudiobookshelfOwnerContext::from_values(
        crate::reconciliation::read_audiobookshelf_values(&mbv_config::load_config().unwrap())
            .unwrap()
            .expect("owner storage holds an Audiobookshelf setup"),
        SetupGeneration::default(),
    );

    let player = cold_player();
    let (merged_tx, _merged_rx) = mpsc::channel::<DaemonEvent>();

    assert!(!player.can_admit_audiobookshelf());
    install_daemon_audiobookshelf_context(&player, Some(&runtime), &merged_tx);
    assert!(
        player.can_admit_audiobookshelf(),
        "installed runtime enables Audiobookshelf admission on the daemon player"
    );

    install_daemon_audiobookshelf_context(&player, None, &merged_tx);
    assert!(
        !player.can_admit_audiobookshelf(),
        "clearing the runtime clears Audiobookshelf admission"
    );
}

/// Reconcile the Audiobookshelf owner with a fresh, empty player and queue.
/// Isolates the reconcile/context-install path from active playback so the
/// setup-transition tests stay focused on runtime state.
fn reconcile_abs(
    revision: u64,
    current: &mut Option<super::AudiobookshelfOwnerContext>,
) -> Result<(), ServiceSetupRejection> {
    let mut queue = crate::tests::empty_queue();
    let mut source = QueueSource::Unknown;
    reconcile_abs_with_queue(revision, current, &mut queue, &mut source)
}

/// Reconcile the Emby owner with a fresh, empty player and queue, as the Local
/// role's `ApplyServiceSetup` does.
fn reconcile_emby(
    revision: u64,
    current: &mut Option<super::EmbyOwnerContext>,
) -> Result<(), ServiceSetupRejection> {
    let player = cold_player();
    let shared = shared_queue_state();
    let clients = Arc::new(Mutex::new(CtrlClients::default()));
    let client = Arc::new(Mutex::new(mbv_emby::EmbyClient::new(Config::default())));
    let (merged_tx, _merged_rx) = mpsc::channel::<DaemonEvent>();
    let mut owner = DaemonPlayerOwner::default();
    let mut ws_send_tx = None;
    reconcile_packaged_emby(
        revision,
        current,
        &mut ws_send_tx,
        &merged_tx,
        &[],
        false,
        &mut DaemonOwnerContext {
            player: &player,
            client: &client,
            owner: &mut owner,
            shared_queue: &shared,
            ctrl_clients: &clients,
            merged_tx: &merged_tx,
            audiobookshelf: None,
            subsonic: None,
            filesystem_share: None,
        },
    )
}

/// Contract: spec `ctrl-protocol` — *Packaged owner-service reconciliation is
/// local-only*: an Emby reconcile with no stored setup answers
/// `StorageUnavailable` and installs nothing. Guard for PR 1123 review: the
/// runtime split made it drop the runtime and answer Applied, so a Client read
/// a setup as applied that the owner never applied.
#[test]
fn emby_reconciliation_reports_storage_unavailable_without_a_stored_setup() {
    let _guard = mbv_config::TestStateDirGuard::new();
    // Owner storage holds an Audiobookshelf setup and no Emby setup.
    mbv_config::persist_audiobookshelf_setup_and_secret(
        &mbv_config::AudiobookshelfSetup::new("https://books.example"),
        "owner-secret",
    )
    .unwrap();
    let mut current = None;

    let result = reconcile_emby(1, &mut current);

    assert!(
        matches!(result, Err(ServiceSetupRejection::StorageUnavailable)),
        "an absent Emby setup rejects, got {result:?}"
    );
    assert!(
        current.is_none(),
        "a rejected reconciliation installs no runtime"
    );
}

/// Contract: removing the stored Emby setup drops the installed runtime when the
/// removal reconcile carries that runtime's revision, without a restart.
#[test]
fn emby_reconciliation_drops_the_installed_runtime_after_setup_removal() {
    let _guard = mbv_config::TestStateDirGuard::new();
    mbv_config::persist_emby_setup_and_secret(
        &mbv_config::EmbySetup::new("https://emby.example.test", "owner-user"),
        "stored-emby-token",
    )
    .unwrap();
    let mut current = None;
    reconcile_emby(1, &mut current).expect("the stored Emby setup installs");
    assert!(current.is_some(), "the runtime is installed before removal");

    mbv_config::remove_emby_setup_and_secret().unwrap();
    reconcile_emby(1, &mut current).expect("the removal reconcile applies");

    assert!(
        current.is_none(),
        "the removed setup drops the Emby runtime"
    );
}
