// `CtrlCmd::ShareFilesystemTracks` and the applied Filesystem setup on the
// Owner's event loop (change `add-filesystem-service`, design D8): which
// connection may share, what one refused track answers, and what an applied
// `[filesystem]` folder change does to the registry. The registry's own rules
// are `tests/filesystem_share/`; these cases own the ctrl wiring.

use super::r#loop::test_loop_with_queue;
use super::*;
use std::fs;
use std::path::{Path, PathBuf};

/// The track a case shares, relative to its library.
pub(super) const TRACK_PATH: &str = "Artist/Album/01 - Track.flac";

/// The address a case shares on. No case reaches a bind: every case here
/// either has no registry for the request, is refused before the first token,
/// or asks for a track of a folder the applied setup dropped.
const ADDR: std::net::IpAddr = std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST);

/// A per-case directory under the workspace's build directory: the same place
/// the integration tests' `CARGO_TARGET_TMPDIR` names, which a library test
/// does not receive. No case writes outside it.
pub(super) fn scratch(name: &str) -> PathBuf {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/mbv-daemon-test-scratch")
        .join(name);
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).expect("create the case directory");
    path
}

/// The library folder of a case, holding one shareable track.
pub(super) fn library(root: &Path) -> PathBuf {
    let library = root.join("library");
    let track = library.join(TRACK_PATH);
    fs::create_dir_all(track.parent().expect("the track sits in a folder"))
        .expect("create the album folder");
    fs::write(&track, b"").expect("write the track");
    library
}

/// The share request for `path`, read in `library`.
fn track(library: &Path, path: &str) -> mbv_ctrl::FilesystemTrackRef {
    mbv_ctrl::FilesystemTrackRef {
        library: library.to_string_lossy().into_owned(),
        path: String::from(path),
    }
}

/// A ctrl client on `transport`, and the channel its answers arrive on.
fn connect_over(
    clients: &ClientRegistry,
    transport: CtrlTransport,
) -> (u64, CtrlSender, mpsc::Receiver<CtrlOutbound>) {
    let (tx, rx) = mpsc::channel();
    let id = clients.lock().unwrap().connect_with_role(
        tx.clone(),
        transport,
        false,
        false,
        crate::ctrl::PeerHelloCapabilities::default(),
        crate::ctrl::CtrlConnectionRole::Client,
    );
    (id, tx, rx)
}

/// The registry's sizes, as its redacting `Debug` form prints them: how many
/// tokens it holds and whether it bound a listener (design D7).
fn sizes(registry: &ShareRegistry) -> (bool, bool) {
    let debug = format!("{registry:?}");
    (debug.contains("shares: 0"), debug.contains("listeners: 0"))
}

/// Contract: spec `ctrl-protocol` *The Filesystem share request is Owner-only
/// and additively negotiated* — a request on a TCP connection is refused with
/// `CommandRejected`, and it binds no share listener (design D8).
#[test]
fn a_tcp_share_request_is_rejected_and_binds_no_listener() {
    let root = scratch("a_tcp_share_request_is_rejected_and_binds_no_listener");
    let library = library(&root);
    let mut t = test_loop_with_queue(crate::DaemonRole::Local, Vec::new(), 0);
    t.event_loop.filesystem_share = Some(ShareRegistry::new(vec![library.clone()], true));
    let (client_id, reply_tx, rx) = connect_over(&t.event_loop.ctrl_clients, CtrlTransport::Tcp);

    t.event_loop.handle_event(DaemonEvent::Ctrl(
        CtrlCmd::ShareFilesystemTracks {
            op: 7,
            addr: ADDR,
            tracks: vec![track(&library, TRACK_PATH)],
        },
        client_id,
        reply_tx,
    ));

    assert!(matches!(recv_event(&rx), CtrlEvent::CommandRejected(_)));
    let (no_share, no_listener) = sizes(
        t.event_loop
            .filesystem_share
            .as_ref()
            .expect("the Local role holds a registry"),
    );
    assert!(
        no_share && no_listener,
        "a refused share request keeps no token and binds no listener"
    );
}

/// Contract: design D8 — one refused track answers the whole request, naming
/// the track and the rule it breaks, and keeps no token of the tracks the
/// request made before it (design D7's all-or-nothing share).
#[test]
fn one_refused_track_rejects_the_request_and_keeps_no_token() {
    let root = scratch("one_refused_track_rejects_the_request_and_keeps_no_token");
    let library = library(&root);
    let mut t = test_loop_with_queue(crate::DaemonRole::Local, Vec::new(), 0);
    t.event_loop.filesystem_share = Some(ShareRegistry::new(vec![library.clone()], true));
    let (client_id, reply_tx, rx) = connect_over(&t.event_loop.ctrl_clients, CtrlTransport::Local);

    t.event_loop.handle_event(DaemonEvent::Ctrl(
        CtrlCmd::ShareFilesystemTracks {
            op: 7,
            addr: ADDR,
            tracks: vec![
                track(&library, TRACK_PATH),
                track(&library, "../outside.flac"),
            ],
        },
        client_id,
        reply_tx,
    ));

    match recv_event(&rx) {
        CtrlEvent::FilesystemShareRejected {
            op,
            library: refused_library,
            path,
            reason,
        } => {
            assert_eq!(op, 7);
            assert_eq!(refused_library, library.to_string_lossy());
            assert_eq!(path, "../outside.flac");
            assert_eq!(reason, mbv_ctrl::FilesystemShareRejection::OutsideLibrary);
        }
        other => panic!("expected a share rejection, got {other:?}"),
    }
    let (no_share, no_listener) = sizes(
        t.event_loop
            .filesystem_share
            .as_ref()
            .expect("the Local role holds a registry"),
    );
    assert!(
        no_share && no_listener,
        "the sound track of a refused request keeps no token"
    );
}

/// Contract: spec `ctrl-protocol` *Packaged owner-service reconciliation is
/// local-only* — packaged `mbvd` has no stored Filesystem setup and answers
/// `UnsupportedService` on every transport (design D8).
#[test]
fn packaged_mbvd_rejects_the_filesystem_setup() {
    let mut t = test_loop_with_queue(crate::DaemonRole::Packaged, Vec::new(), 0);
    let (client_id, reply_tx, rx) = connect_over(&t.event_loop.ctrl_clients, CtrlTransport::Local);

    t.event_loop.handle_event(DaemonEvent::Ctrl(
        CtrlCmd::ApplyServiceSetup {
            kind: mbv_queue::ServiceKind::Filesystem,
            revision: 1,
        },
        client_id,
        reply_tx,
    ));

    match recv_event(&rx) {
        CtrlEvent::ServiceSetupRejected {
            kind,
            revision,
            reason,
        } => {
            assert_eq!(kind, mbv_queue::ServiceKind::Filesystem);
            assert_eq!(revision, 1);
            assert_eq!(reason, mbv_ctrl::ServiceSetupRejection::UnsupportedService);
        }
        other => panic!("expected an unsupported-service rejection, got {other:?}"),
    }
    assert!(
        t.event_loop.filesystem_share.is_none(),
        "the packaged role still holds no share registry"
    );
}

/// Contract: spec `ctrl-protocol` *The Owner applies a Filesystem folder
/// change* — the Owner rereads `[filesystem]` over its Unix socket and applies
/// it to the share registry, so a track of a folder the new list drops is no
/// longer shareable (design D7, D8). The token-ending side of that apply is
/// `tests/filesystem_share/apply.rs`; this owns the ctrl wiring.
#[test]
fn the_owner_applies_a_filesystem_folder_change() {
    let _state = mbv_config::TestStateDirGuard::new();
    let root = scratch("the_owner_applies_a_filesystem_folder_change");
    let removed = library(&root);
    let kept = root.join("kept");
    fs::create_dir_all(kept.join("Artist")).expect("create the kept folder");
    let revision = save_folders(std::slice::from_ref(&kept));
    let mut t = test_loop_with_queue(crate::DaemonRole::Local, Vec::new(), 0);
    t.event_loop.filesystem_share = Some(ShareRegistry::new(vec![removed.clone()], true));
    let (client_id, reply_tx, rx) = connect_over(&t.event_loop.ctrl_clients, CtrlTransport::Local);

    t.event_loop.handle_event(DaemonEvent::Ctrl(
        CtrlCmd::ApplyServiceSetup {
            kind: mbv_queue::ServiceKind::Filesystem,
            revision,
        },
        client_id,
        reply_tx,
    ));

    match recv_event(&rx) {
        CtrlEvent::ServiceSetupApplied {
            kind,
            revision: applied,
        } => {
            assert_eq!(kind, mbv_queue::ServiceKind::Filesystem);
            assert_eq!(applied, revision);
        }
        other => panic!("expected the applied answer, got {other:?}"),
    }
    let registry = t
        .event_loop
        .filesystem_share
        .as_mut()
        .expect("the Local role holds a registry");
    let refused = registry.share(
        &[ShareTrack {
            library: removed.to_string_lossy().into_owned(),
            path: String::from(TRACK_PATH),
        }],
        ADDR,
    );
    assert!(
        matches!(
            refused,
            Err(ShareError::Refused(refusal))
                if refusal.reason == ShareRefusalReason::LibraryNotAdded
        ),
        "the applied folder list dropped the removed folder"
    );
    let (_, no_listener) = sizes(registry);
    assert!(no_listener, "a refused track binds no listener");
}

/// Contract: design D8 — the applied setup carries the committed `[filesystem]`
/// revision, so a stale one rejects without touching the registry, as every
/// Service kind's reread does.
#[test]
fn a_stale_filesystem_revision_is_rejected_without_touching_the_registry() {
    let _state = mbv_config::TestStateDirGuard::new();
    let root = scratch("a_stale_filesystem_revision_is_rejected_without_touching_the_registry");
    let library = library(&root);
    let revision = save_folders(std::slice::from_ref(&library));
    let mut t = test_loop_with_queue(crate::DaemonRole::Local, Vec::new(), 0);
    t.event_loop.filesystem_share = Some(ShareRegistry::new(Vec::new(), false));
    let (client_id, reply_tx, rx) = connect_over(&t.event_loop.ctrl_clients, CtrlTransport::Local);

    t.event_loop.handle_event(DaemonEvent::Ctrl(
        CtrlCmd::ApplyServiceSetup {
            kind: mbv_queue::ServiceKind::Filesystem,
            revision: revision + 1,
        },
        client_id,
        reply_tx,
    ));

    match recv_event(&rx) {
        CtrlEvent::ServiceSetupRejected { reason, .. } => {
            assert_eq!(reason, mbv_ctrl::ServiceSetupRejection::RevisionMismatch);
        }
        other => panic!("expected a revision-mismatch rejection, got {other:?}"),
    }
    let registry = t
        .event_loop
        .filesystem_share
        .as_mut()
        .expect("the Local role holds a registry");
    assert!(
        matches!(
            registry.share(
                &[ShareTrack {
                    library: library.to_string_lossy().into_owned(),
                    path: String::from(TRACK_PATH),
                }],
                ADDR,
            ),
            Err(ShareError::Refused(refusal))
                if refusal.reason == ShareRefusalReason::ServiceDisabled
        ),
        "a rejected reread leaves the registry's folders and flag alone"
    );
}

/// Saves `folders` as the scratch config's `[filesystem]` list, answering the
/// revision it committed.
fn save_folders(folders: &[PathBuf]) -> u64 {
    let mut config = mbv_config::load_config().expect("the scratch config loads");
    config.filesystem.folders = folders.to_vec();
    config.filesystem.revision += 1;
    mbv_config::save_config_settings(&config).expect("the folder list saves");
    config.filesystem.revision
}
