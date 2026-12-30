// What the Owner admits of a Filesystem track (add-filesystem-service task
// 4.1, design D6): where its `play_target` resolves, not which Queue credential
// the edit carries. The transport gates are the other rule, in
// `tests/filesystem_queue.rs`.

use super::*;
use crate::control_queue::missing_service_reason;

/// Contract: spec `filesystem-playback` *A Player owner admits a Filesystem
/// track it can play*, "A shared track reaches packaged mbvd" — a shared track
/// enters the queue with no Queue credential, because Filesystem needs none.
#[test]
fn packaged_mbvd_admits_a_shared_track_with_no_queue_credential() {
    let item = shared_filesystem_qi("Album/track-1.flac");
    let admission = admission();

    assert_eq!(
        missing_service_reason(DaemonRole::Packaged, &admission, [&item]),
        None,
        "a shared track is not a rejected Service item"
    );
    assert!(
        daemon_admits(&item, &admission),
        "the owner plays the share the item carries"
    );
}

/// Contract: spec `filesystem-playback` *A Player owner admits a Filesystem
/// track it can play*, "An unshared track reaches a remote owner" — every role
/// rejects the item with a reason that names Filesystem, and does not admit it.
#[test]
fn an_unshared_track_from_another_origin_is_rejected_naming_filesystem() {
    let item = filesystem_qi("Album/track-1.flac");
    let admission = admission();

    assert!(
        !daemon_admits(&item, &admission),
        "another machine's unshared track has nowhere to play from"
    );
    assert_rejected_naming_filesystem(DaemonRole::Packaged, &admission, &item);
    assert_rejected_naming_filesystem(DaemonRole::Local, &admission, &item);
}

/// `role` rejects `item` with a reason that names Filesystem.
fn assert_rejected_naming_filesystem(
    role: DaemonRole,
    admission: &DaemonAdmission,
    item: &QueueItem,
) {
    let reason = missing_service_reason(role, admission, [item]).expect("a reason names the gap");
    assert!(
        reason.contains("Filesystem"),
        "{role:?} names Filesystem, got: {reason}"
    );
}
