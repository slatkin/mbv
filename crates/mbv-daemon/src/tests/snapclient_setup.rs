// `CtrlCmd::ApplySnapclientSetup` reread handling (add-snapcast-service
// design D12): revision gating, the absent-table stop, and the supervisor's
// program-missing report, all through a recording fake of the supervisor
// seam. The Hello capability advertisement lives in
// `core_ctrl_spawn/tests.rs`.

use super::*;

/// The recording fake for the supervisor seam: every applied or queued
/// setting lands in `settings`, and `missing` scripts the program-missing
/// report the reread's reply wait reads.
struct FakeSnapclient {
    settings: Mutex<Vec<mbv_snapcast::PlayHereSetting>>,
    missing: bool,
}

impl crate::snapclient::SnapclientControl for FakeSnapclient {
    fn apply_setting(&self, setting: mbv_snapcast::PlayHereSetting) -> bool {
        self.settings.lock().unwrap().push(setting);
        self.missing
    }

    fn notify_setting(&self, setting: mbv_snapcast::PlayHereSetting) {
        self.settings.lock().unwrap().push(setting);
    }

    fn shutdown(&mut self) {}
}

fn fake_snapclient(missing: bool) -> FakeSnapclient {
    FakeSnapclient {
        settings: Mutex::new(Vec::new()),
        missing,
    }
}

/// Dispatches one `ApplySnapclientSetup` through the role-gated ctrl handler
/// as the Local owner, with the fake supervisor wired in.
fn apply_snapclient_setup(
    revision: u64,
    snapclient: &dyn crate::snapclient::SnapclientControl,
    reply_tx: &mpsc::Sender<CtrlOutbound>,
) {
    let player = cold_player();
    let registry = Arc::new(Mutex::new(CtrlClients::default()));
    let (client_id, _client_rx) = connect_client(&mut registry.lock().unwrap());
    let client = Arc::new(Mutex::new(EmbyClient::new(Config::default())));
    let (merged_tx, _merged_rx) = mpsc::channel::<DaemonEvent>();
    let mut owner = DaemonPlayerOwner::default();
    handle_ctrl_for_role(
        CtrlCmd::ApplySnapclientSetup { revision },
        CtrlContext {
            reply_tx,
            client_id,
            client: &client,
            player: &player,
            audio_only: false,
            owner: &mut owner,
            shared_queue: &shared_queue_state(),
            ctrl_clients: &registry,
            audiobookshelf: None,
            snapclient: Some(snapclient),
            merged_tx: &merged_tx,
            owner_settings: crate::owner_settings::fixed_reader(false),
            role: crate::DaemonRole::Local,
            op: std::cell::Cell::new(None),
        },
    );
}

/// Persists one Snapcast setup in the scratch config and returns the
/// committed record (with its persisted revision).
fn save_setup(host: &str, play_here: bool) -> mbv_config::SnapcastSetup {
    let mut setup = mbv_config::SnapcastSetup::new(host);
    setup.play_here = play_here;
    mbv_config::save_snapcast_setup(&setup).expect("the setup saves")
}

/// Contract: design D12 — a command whose revision is not the committed
/// setup's revision is a stale reread: rejected `RevisionMismatch`, and the
/// supervisor is never touched.
#[test]
fn a_stale_revision_is_rejected_without_touching_the_supervisor() {
    let _guard = mbv_config::TestStateDirGuard::new();
    let persisted = save_setup("snap.example", true);
    let snapclient = fake_snapclient(false);
    let (reply_tx, reply_rx) = mpsc::channel();

    apply_snapclient_setup(persisted.revision + 1, &snapclient, &reply_tx);

    match recv_event(&reply_rx) {
        CtrlEvent::SnapclientSetupRejected { revision, reason } => {
            assert_eq!(revision, persisted.revision + 1);
            assert_eq!(reason, mbv_ctrl::SnapclientSetupRejection::RevisionMismatch);
        }
        other => panic!("expected a revision-mismatch rejection, got {other:?}"),
    }
    assert!(
        snapclient.settings.lock().unwrap().is_empty(),
        "a stale reread never reaches the supervisor"
    );
}

/// Contract: design D12 — an absent `[snapcast]` table is play-here off: the
/// Snapclient stops and the command is applied whatever revision it carried.
#[test]
fn an_absent_snapcast_table_stops_the_snapclient_and_applies() {
    let _guard = mbv_config::TestStateDirGuard::new();
    let snapclient = fake_snapclient(false);
    let (reply_tx, reply_rx) = mpsc::channel();

    apply_snapclient_setup(7, &snapclient, &reply_tx);

    match recv_event(&reply_rx) {
        CtrlEvent::SnapclientSetupApplied { revision } => assert_eq!(revision, 7),
        other => panic!("expected the setup applied answer, got {other:?}"),
    }
    assert_eq!(
        *snapclient.settings.lock().unwrap(),
        vec![mbv_snapcast::PlayHereSetting {
            on: false,
            address: String::new(),
        }],
        "the absent table applies play-here off"
    );
}

/// Contract: design D12 — a current revision applies the committed play-here
/// setting (`play_here` plus the snapclient endpoint) through the supervisor
/// and answers applied.
#[test]
fn a_current_revision_applies_the_committed_setting() {
    let _guard = mbv_config::TestStateDirGuard::new();
    let persisted = save_setup("snap.example", true);
    let snapclient = fake_snapclient(false);
    let (reply_tx, reply_rx) = mpsc::channel();

    apply_snapclient_setup(persisted.revision, &snapclient, &reply_tx);

    match recv_event(&reply_rx) {
        CtrlEvent::SnapclientSetupApplied { revision } => {
            assert_eq!(revision, persisted.revision);
        }
        other => panic!("expected the setup applied answer, got {other:?}"),
    }
    assert_eq!(
        *snapclient.settings.lock().unwrap(),
        vec![mbv_snapcast::PlayHereSetting {
            on: true,
            address: "snap.example:1704".to_string(),
        }],
        "the committed play-here setting reaches the supervisor"
    );
}

/// Contract: design D12 — the supervisor reporting a missing `snapclient`
/// program turns the reread into a `ProgramMissing` rejection.
#[test]
fn a_missing_program_is_rejected() {
    let _guard = mbv_config::TestStateDirGuard::new();
    let persisted = save_setup("snap.example", true);
    let snapclient = fake_snapclient(true);
    let (reply_tx, reply_rx) = mpsc::channel();

    apply_snapclient_setup(persisted.revision, &snapclient, &reply_tx);

    match recv_event(&reply_rx) {
        CtrlEvent::SnapclientSetupRejected { revision, reason } => {
            assert_eq!(revision, persisted.revision);
            assert_eq!(reason, mbv_ctrl::SnapclientSetupRejection::ProgramMissing);
        }
        other => panic!("expected a program-missing rejection, got {other:?}"),
    }
}

/// Contract: PR 1091 review — a config that cannot be read or parsed rejects
/// the reread `StorageUnavailable` and leaves the hosted Snapclient on its
/// current setting: a corrupt file (even a corrupt unrelated section) must
/// not read as a removed setup and stop a Snapclient whose `[snapcast]`
/// table is still valid.
#[test]
fn an_unreadable_config_rejects_without_touching_the_supervisor() {
    let _guard = mbv_config::TestStateDirGuard::new();
    save_setup("snap.example", true);
    std::fs::write(mbv_config::config_path(), "invalid toml !!!")
        .expect("the config file corrupts");
    let snapclient = fake_snapclient(false);
    let (reply_tx, reply_rx) = mpsc::channel();

    apply_snapclient_setup(7, &snapclient, &reply_tx);

    match recv_event(&reply_rx) {
        CtrlEvent::SnapclientSetupRejected { revision, reason } => {
            assert_eq!(revision, 7);
            assert_eq!(
                reason,
                mbv_ctrl::SnapclientSetupRejection::StorageUnavailable
            );
        }
        other => panic!("expected a storage-unavailable rejection, got {other:?}"),
    }
    assert!(
        snapclient.settings.lock().unwrap().is_empty(),
        "an unreadable config never reaches the supervisor"
    );
}

/// Contract: change `add-snapcast-service` (the Owner's Connect and Disconnect
/// Snapclient tray items) — the toggle flips the saved play-here setting,
/// persists it with a raised revision, and reconciles the supervisor with the
/// committed record.
#[rstest::rstest]
#[case(false, true)]
#[case(true, false)]
fn the_tray_toggle_flips_the_saved_play_here(#[case] saved_on: bool, #[case] expected_on: bool) {
    let _guard = mbv_config::TestStateDirGuard::new();
    let saved = save_setup("snap.example", saved_on);
    let snapclient = fake_snapclient(false);

    let state = crate::snapclient::toggle_play_here(Some(&snapclient)).expect("a saved setup");

    assert_eq!(
        state,
        mbv_ctrl::SnapclientTrayState {
            configured: true,
            enabled: expected_on,
        }
    );
    let persisted = mbv_config::load_config()
        .expect("the config loads")
        .snapcast_setup
        .expect("the setup stays saved");
    assert_eq!(persisted.play_here, expected_on);
    assert!(persisted.revision > saved.revision);
    assert_eq!(
        *snapclient.settings.lock().unwrap(),
        vec![crate::snapclient::play_here_setting(Some(&persisted))],
        "the supervisor gets the committed play-here setting"
    );
}

/// Contract: change `add-snapcast-service` — the tray's shared state follows the
/// saved setup: a Settings change republishes it, and removing the setup both
/// stops the item and reads play-here off.
#[test]
fn the_tray_state_follows_the_saved_setup() {
    let _guard = mbv_config::TestStateDirGuard::new();
    let cell = mbv_ctrl::SnapclientTrayCell::default();

    crate::snapclient::publish_saved_state(&cell);
    assert_eq!(cell.snapshot(), mbv_ctrl::SnapclientTrayState::default());

    save_setup("snap.example", true);
    crate::snapclient::publish_saved_state(&cell);
    assert_eq!(
        cell.snapshot(),
        mbv_ctrl::SnapclientTrayState {
            configured: true,
            enabled: true,
        }
    );

    mbv_config::remove_snapcast_setup().expect("the setup removes");
    crate::snapclient::publish_saved_state(&cell);
    assert_eq!(cell.snapshot(), mbv_ctrl::SnapclientTrayState::default());
}
