//! The Subsonic Service's Client-side lifecycle (change `add-subsonic-service`,
//! task 8.1): the setup a validated candidate commits, the previous setup a
//! rejected credential keeps, the completion a superseded attempt cannot apply,
//! and the queue state a replacement clears.

use crate::app::config::TestStateDirGuard;
use crate::app::dispatch::notify::ToastSeverity;
use crate::app::dispatch::session::service_startup::{
    SubsonicSetupCompletion, SubsonicSetupRequest, SubsonicStartupCompletion,
    SubsonicValidatedCandidate, SubsonicWorkerStep,
};
use crate::app::music::music_key;
use crate::app::tests;
use mbv_core::service_runtime::{ServiceState, SetupGeneration};
use mbv_queue::{QueueItem, ServiceKind};
use mbv_subsonic::{MusicFolder, SubsonicAuth, SubsonicClient, SubsonicError};

/// The server a committing test names. A closed loopback port, so the folder
/// listing a commit starts fails at once instead of reaching a server.
const COMMITTING_SERVER: &str = "http://127.0.0.1:1";

/// The Music folder a startup would have listed, so a replacement has held
/// state to drop.
fn music_folder() -> MusicFolder {
    MusicFolder {
        id: "folder-1".into(),
        name: Some("Music".into()),
    }
}

/// A candidate the server accepted under the album-only layout: its setup, the
/// password with it, and the client of those values. No request is sent for any
/// of it.
fn candidate(server_url: &str, username: &str) -> SubsonicValidatedCandidate {
    candidate_with_layout(server_url, username, vec!["album".to_owned()])
}

/// The same candidate under the Library layout `levels` names (change
/// `unify-service-setup-lifecycle`, design D9): the layout the Save's pick
/// carried, which the commit writes.
fn candidate_with_layout(
    server_url: &str,
    username: &str,
    levels: Vec<String>,
) -> SubsonicValidatedCandidate {
    SubsonicValidatedCandidate {
        setup: mbv_config::SubsonicSetup::new(server_url, username),
        password: "secret".into(),
        client: SubsonicClient::new(
            server_url,
            username,
            &SubsonicAuth::Password("secret".into()),
        )
        .expect("the candidate's own values build a client"),
        levels,
    }
}

/// One setup validation's answer, as its worker sends it.
fn completion(
    generation: SetupGeneration,
    previous_state: ServiceState,
    result: Result<SubsonicValidatedCandidate, SubsonicError>,
) -> SubsonicSetupCompletion {
    SubsonicSetupCompletion {
        generation,
        previous_state,
        result,
    }
}

/// The committed setup the tests replace: the same shape `save_service_secret`
/// and the config record hold.
fn committed_setup(server_url: &str, username: &str) -> mbv_config::SubsonicSetup {
    mbv_config::SubsonicSetup::new(server_url, username)
}

/// The Subsonic queue item of `track_id`.
fn subsonic_item(track_id: &str) -> QueueItem {
    QueueItem::Subsonic(Box::new(mbv_queue::SubsonicQueueItem {
        library_id: "folder-1".into(),
        group_id: String::new(),
        album_id: "album-1".into(),
        track_id: track_id.into(),
        title: "Track".into(),
        artist: "Artist".into(),
        album: "Album".into(),
        duration_secs: 120,
        cover_id: None,
        suffix: Some("flac".into()),
    }))
}

/// Contract (spec `subsonic-service` *Setup validates before commit*): a
/// candidate the server accepted is stored with its credential and the Service
/// reports Ready, and the form closes.
#[test]
fn a_valid_candidate_commits_the_setup_and_reports_ready() {
    let _guard = TestStateDirGuard::new();
    let mut app = tests::make_app_stub();
    app.answer_subsonic_folder_load_for_test(vec![music_folder()]);
    let config = app.config.lock().unwrap().clone();
    app.ensure_subsonic_setup_form(&config);
    let generation = app.subsonic_runtime.begin_setup();
    if let Some(form) = app.setup.subsonic_setup_form.as_mut() {
        form.generation = Some(generation);
        form.busy = true;
    }
    let (tx, rx) = std::sync::mpsc::channel();
    app.setup.subsonic_setup_rx = Some(rx);
    tx.send(completion(
        generation,
        ServiceState::NotConfigured,
        Ok(candidate(COMMITTING_SERVER, "ada")),
    ))
    .expect("the drain holds the receiver");

    assert!(app.drain_startup_workers().events);

    assert_eq!(app.subsonic_runtime.gate.state, ServiceState::Ready);
    assert_eq!(
        app.config.lock().unwrap().subsonic_setup,
        Some(committed_setup(COMMITTING_SERVER, "ada"))
    );
    assert_eq!(
        mbv_config::load_service_secret(ServiceKind::Subsonic),
        Some("secret".into())
    );
    assert!(app.setup.subsonic_setup_form.is_none());
}

/// Contract (the Library a commit opens): a commit carries the client but no
/// Music folder list, so it runs the shared post-Ready folder load under the
/// generation the gate still holds, and that worker's answer stores the
/// folders. Without it the list -- and the Music library with it -- stayed
/// empty until the next launch.
#[test]
fn a_committed_setup_starts_the_music_folder_listing() {
    let _guard = TestStateDirGuard::new();
    let mut app = tests::make_app_stub();
    let config = app.config.lock().unwrap().clone();
    app.ensure_subsonic_setup_form(&config);
    let generation = app.subsonic_runtime.begin_setup();

    app.apply_subsonic_setup_completion(completion(
        generation,
        ServiceState::NotConfigured,
        Ok(candidate(COMMITTING_SERVER, "ada")),
    ));

    let listing = app
        .setup
        .subsonic_startup_rx
        .take()
        .expect("the commit starts the Music folder listing");
    assert!(
        app.subsonic_runtime.accepts(listing.generation),
        "the gate accepts the listing the commit issued"
    );

    app.apply_subsonic_startup_completion(SubsonicStartupCompletion {
        generation: listing.generation,
        result: Ok(SubsonicWorkerStep::Listed(vec![music_folder()])),
    });

    assert_eq!(app.subsonic_runtime.folders, vec![music_folder()]);
}

/// Contract (spec `subsonic-service` *Setup validates before commit*, scenario
/// *The server rejects the credential*): a rejected candidate stores nothing,
/// keeps the setup and credential it replaced, and reports on the form.
#[test]
fn a_rejected_credential_keeps_the_previous_setup() {
    let _guard = TestStateDirGuard::new();
    let mut app = tests::make_app_stub();
    app.config.lock().unwrap().subsonic_setup =
        Some(committed_setup("https://music.example.test", "ada"));
    mbv_config::save_service_secret(ServiceKind::Subsonic, "saved").expect("a saved credential");
    app.subsonic_runtime.gate.state = ServiceState::Ready;
    let config = app.config.lock().unwrap().clone();
    app.ensure_subsonic_setup_form(&config);
    let generation = app.subsonic_runtime.begin_setup();
    if let Some(form) = app.setup.subsonic_setup_form.as_mut() {
        form.busy = true;
    }

    app.apply_subsonic_setup_completion(completion(
        generation,
        ServiceState::Ready,
        Err(SubsonicError::CredentialRejected),
    ));

    assert_eq!(app.subsonic_runtime.gate.state, ServiceState::Ready);
    assert_eq!(
        app.config.lock().unwrap().subsonic_setup,
        Some(committed_setup("https://music.example.test", "ada"))
    );
    assert_eq!(
        mbv_config::load_service_secret(ServiceKind::Subsonic),
        Some("saved".into())
    );
    let form = app
        .setup
        .subsonic_setup_form
        .as_ref()
        .expect("a failed Save keeps the form");
    assert!(!form.busy);
    assert!(
        form.running.is_none(),
        "the failure paints no result in the form"
    );
    assert_eq!(app.newest_toast_severity(), ToastSeverity::Warning);
    assert!(!app.newest_toast_text().is_empty(), "the toast reports it");
}

/// Contract (spec `subsonic-service` *Subsonic follows the singleton Service
/// lifecycle*, scenario *A late completion is ignored*): a completion from an
/// attempt a newer one superseded changes neither the Service state nor the
/// stored setup.
#[test]
fn a_completion_from_a_superseded_attempt_is_dropped() {
    let _guard = TestStateDirGuard::new();
    let mut app = tests::make_app_stub();
    app.config.lock().unwrap().subsonic_setup =
        Some(committed_setup("https://music.example.test", "ada"));
    app.subsonic_runtime.gate.state = ServiceState::Ready;
    let stale = app.subsonic_runtime.begin_setup();
    let latest = app.subsonic_runtime.begin_setup();

    app.apply_subsonic_setup_completion(completion(
        stale,
        ServiceState::Ready,
        Ok(candidate("https://other.example.test", "ada")),
    ));

    assert!(app.subsonic_runtime.accepts(latest));
    assert!(!app.subsonic_runtime.accepts(stale));
    assert_eq!(app.subsonic_runtime.gate.state, ServiceState::Connecting);
    assert!(app.setup.pending_subsonic_replacement.is_none());
    assert_eq!(
        app.config.lock().unwrap().subsonic_setup,
        Some(committed_setup("https://music.example.test", "ada"))
    );
}

/// Contract (spec `subsonic-service` *Subsonic follows the singleton Service
/// lifecycle*, scenario *Replacement clears owned state*): committing another
/// server replaces the stored setup and its credential, drops the Music state
/// the previous setup held -- its cover art on disk included -- and removes
/// every Subsonic slot from the queue.
#[test]
fn a_replacement_clears_owned_state_and_the_queue() {
    let _guard = TestStateDirGuard::new();
    let (mut app, cmd_rx) = tests::stub_app_with_queue_and_cmd_rx(0);
    let first = QueueItem::Emby(Box::new(mbv_emby_model::test_support::make_item(
        "First", "Audio",
    )));
    let last = QueueItem::Emby(Box::new(mbv_emby_model::test_support::make_item(
        "Last", "Audio",
    )));
    app.seed_local_queue_items_for_test(vec![first, subsonic_item("track-1"), last], 0);
    let subsonic_slot = mbv_ctrl::slot_id_to_u64(app.local_view.slots()[1].slot_id);
    mbv_config::persist_subsonic_setup_and_secret(
        &committed_setup("https://music.example.test", "ada"),
        "old-secret",
    )
    .expect("the committed setup");
    app.config.lock().unwrap().subsonic_setup =
        Some(committed_setup("https://music.example.test", "ada"));
    let generation = app.subsonic_runtime.begin_setup();
    app.subsonic_runtime.commit_ready(
        generation,
        SubsonicClient::new(
            "https://music.example.test",
            "ada",
            &SubsonicAuth::Password("old-secret".into()),
        )
        .expect("the committed values build a client"),
    );
    app.subsonic_runtime.folders.push(music_folder());
    app.setup.pending_subsonic_replacement = Some(
        crate::app::dispatch::session::service_startup::SubsonicPendingReplacement {
            candidate: candidate(COMMITTING_SERVER, "alan"),
            previous_state: ServiceState::Ready,
        },
    );
    let old_cover_key =
        mbv_images::subsonic_cover_cache_key("1", "cover-1", mbv_images::SUBSONIC_HERO_COVER_SIZE);
    let audiobookshelf_key =
        mbv_images::audiobookshelf_cover_cache_key("https://abs.example.test", "book-1", "600");
    mbv_config::write_image_disk_cache(&old_cover_key, b"the old server's cover");
    mbv_config::write_image_disk_cache(&audiobookshelf_key, b"an Audiobookshelf cover");

    app.replace_subsonic_confirmed(generation);

    assert!(mbv_config::read_image_disk_cache(&old_cover_key).is_none());
    assert!(mbv_config::read_image_disk_cache(&audiobookshelf_key).is_some());

    let committed = app
        .config
        .lock()
        .unwrap()
        .subsonic_setup
        .clone()
        .expect("the replacement commits");
    assert_eq!(committed.server_url, COMMITTING_SERVER);
    assert_eq!(committed.username, "alan");
    assert_eq!(committed.revision, 2);
    assert_eq!(
        mbv_config::load_service_secret(ServiceKind::Subsonic),
        Some("secret".into())
    );
    assert_eq!(app.subsonic_runtime.gate.state, ServiceState::Ready);
    assert_eq!(app.subsonic_runtime.folders, Vec::new());
    assert!(app.setup.pending_subsonic_replacement.is_none());
    match cmd_rx.try_recv() {
        Ok(mbv_ctrl::CtrlCmd::UnifiedQueueRemoveSlots { slot_ids, .. }) => {
            assert_eq!(slot_ids, vec![subsonic_slot]);
        }
        _ => panic!("the replacement removes the Subsonic slot"),
    }
}

/// Contract (change `unify-service-setup-lifecycle` row 1.1, design D1): a
/// replacement runs the one post-Ready Music folder load a first commit runs,
/// under the committed generation and without a second credential check, so
/// the new server's Music library fills with no restart. Its answer stores the
/// folders, as the first commit's does.
#[test]
fn a_replacement_runs_the_same_music_folder_load() {
    let _guard = TestStateDirGuard::new();
    let (mut app, _cmd_rx) = tests::stub_app_with_queue_and_cmd_rx(0);
    mbv_config::persist_subsonic_setup_and_secret(
        &committed_setup("https://music.example.test", "ada"),
        "old-secret",
    )
    .expect("the committed setup");
    app.config.lock().unwrap().subsonic_setup =
        Some(committed_setup("https://music.example.test", "ada"));
    let generation = app.subsonic_runtime.begin_setup();
    app.subsonic_runtime.commit_ready(
        generation,
        SubsonicClient::new(
            "https://music.example.test",
            "ada",
            &SubsonicAuth::Password("old-secret".into()),
        )
        .expect("the committed values build a client"),
    );
    app.setup.pending_subsonic_replacement = Some(
        crate::app::dispatch::session::service_startup::SubsonicPendingReplacement {
            candidate: candidate(COMMITTING_SERVER, "alan"),
            previous_state: ServiceState::Ready,
        },
    );

    app.replace_subsonic_confirmed(generation);

    let listing = app
        .setup
        .subsonic_startup_rx
        .take()
        .expect("the replacement starts the same Music folder load");
    assert!(
        app.subsonic_runtime.accepts(listing.generation),
        "the gate accepts the listing the replacement issued"
    );

    app.apply_subsonic_startup_completion(SubsonicStartupCompletion {
        generation: listing.generation,
        result: Ok(SubsonicWorkerStep::Listed(vec![music_folder()])),
    });

    assert_eq!(app.subsonic_runtime.folders, vec![music_folder()]);
}

/// Contract (change `unify-service-setup-lifecycle` row 6.1, design D9; spec
/// `subsonic-music-library` *The setup form carries the Library layout*): a
/// successful Save writes the layout its pick carried to `[subsonic.music]`,
/// and the state the previous shape described goes with it — the folder
/// listings and the artist levels — while the other Services' levels stay. The
/// post-Ready folder load that follows lists into the new shape.
#[test]
fn a_save_with_a_new_layout_writes_it_and_clears_the_listings() {
    let _guard = TestStateDirGuard::new();
    let mut app = tests::make_app_stub();
    let config = app.config.lock().unwrap().clone();
    app.ensure_subsonic_setup_form(&config);
    let generation = app.subsonic_runtime.begin_setup();
    let subsonic_level = music_key(ServiceKind::Subsonic, "folder-1:group-1");
    let emby_level = music_key(ServiceKind::Emby, "album-1");
    app.subsonic_music
        .store_roots("folder-1".to_owned(), Vec::new());
    app.album_artist_levels
        .insert(subsonic_level.clone(), filled_level());
    app.album_artist_levels
        .insert(emby_level.clone(), filled_level());

    app.apply_subsonic_setup_completion(completion(
        generation,
        ServiceState::NotConfigured,
        Ok(candidate_with_layout(
            COMMITTING_SERVER,
            "ada",
            vec!["group".to_owned(), "album".to_owned()],
        )),
    ));

    let grouped = vec!["group".to_owned(), "album".to_owned()];
    assert_eq!(app.config.lock().unwrap().subsonic_music.levels, grouped);
    assert_eq!(
        mbv_config::load_config()
            .expect("the saved configuration parses")
            .subsonic_music
            .levels,
        grouped,
        "the layout outlives the process"
    );
    assert!(
        !app.subsonic_music.roots_landed("folder-1"),
        "the listing of the old shape is dropped"
    );
    assert!(
        !app.album_artist_levels.contains_key(&subsonic_level),
        "the Subsonic artist level of the old shape is dropped"
    );
    assert!(
        app.album_artist_levels.contains_key(&emby_level),
        "another Service's artist level stays"
    );
}

/// A landed level fill, as a warm-up leaves one.
fn filled_level() -> crate::app::state::app_struct::LevelFillState {
    crate::app::state::app_struct::LevelFillState::Filled { orphan_risk: false }
}

/// A receiver its worker never answers: an attempt stays armed and the test
/// reads only the values the action handed over.
fn silent<T>() -> std::sync::mpsc::Receiver<T> {
    let (tx, rx) = std::sync::mpsc::channel();
    drop(tx);
    rx
}

/// Contract (change `unify-service-setup-lifecycle` row 2.1, design D3): Save
/// and Test hand their worker the password exactly as typed, so a password
/// that ends in a space reaches the server with the space from either action.
/// They disagreed before the change: the Save sent the field verbatim while
/// the Test trimmed it, so the same typed password was one credential to one
/// action and another to the other.
#[test]
fn a_password_that_ends_in_a_space_is_sent_the_same_by_save_and_test() {
    let _guard = TestStateDirGuard::new();
    let mut app = tests::make_app_stub();
    let (saved_tx, saved_rx) = std::sync::mpsc::channel();
    app.subsonic_setup_validation = Box::new(move |request: SubsonicSetupRequest| {
        let _ = saved_tx.send(request.password);
        silent()
    });
    let (tested_tx, tested_rx) = std::sync::mpsc::channel();
    app.subsonic_setup_test = Box::new(
        move |_server_url: String, _username: String, password: String| {
            let _ = tested_tx.send(password);
            silent()
        },
    );
    app.fill_subsonic_setup_form([
        "https://music.example.test".to_owned(),
        "ada".to_owned(),
        "secret ".to_owned(),
        "album".to_owned(),
    ]);

    app.submit_subsonic_setup();
    app.test_subsonic_setup("https://music.example.test", "ada", "secret ");

    let saved = saved_rx
        .try_recv()
        .expect("the Save hands its password to its worker");
    let tested = tested_rx
        .try_recv()
        .expect("the Test hands its password to its worker");
    assert_eq!(saved, tested, "the two actions send one password");
    assert_eq!(saved, "secret ", "the trailing space survives both");
}
