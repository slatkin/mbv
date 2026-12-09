//! The Queue credential store of the packaged owner (change
//! `mbvd-queue-credentials`, design D2, D3).

use super::r#loop::{TestLoop, test_loop_with_queue, test_loop_with_role};
use super::*;
use mbv_ctrl::QueueCredential;

mod edits;
mod prune;
mod rejection;
mod start_after_install;

/// A packaged loop holding `items`, with a connected ctrl client.
fn packaged_loop(
    items: Vec<QueueItem>,
    active: usize,
) -> (TestLoop, u64, mpsc::Receiver<CtrlOutbound>) {
    let t = test_loop_with_queue(DaemonRole::Packaged, items, active);
    let (client_id, client_rx) = connect_client(&mut t.event_loop.ctrl_clients.lock().unwrap());
    (t, client_id, client_rx)
}

/// Hands one queue edit to the loop as `client_id` and returns the events the
/// requesting client receives.
fn send_edit(t: &mut TestLoop, client_id: u64, cmd: CtrlCmd) -> mpsc::Receiver<CtrlOutbound> {
    let (reply_tx, reply_rx) = mpsc::channel();
    t.event_loop
        .handle_event(DaemonEvent::Ctrl(cmd, client_id, reply_tx));
    reply_rx
}

/// A whole-queue replacement of `items` that carries `credentials`.
fn replace_cmd(items: Vec<QueueItem>, credentials: Vec<QueueCredential>) -> CtrlCmd {
    CtrlCmd::UnifiedQueueReplace {
        items,
        slots: Vec::new(),
        start_idx: None,
        source: QueueSource::Remote,
        start_position_secs: None,
        op: None,
        queue: None,
        credentials,
    }
}

/// An append of `items` that carries `credentials`.
fn append_cmd(items: Vec<QueueItem>, credentials: Vec<QueueCredential>) -> CtrlCmd {
    CtrlCmd::UnifiedQueueAppend {
        items,
        before: None,
        op: None,
        queue: None,
        credentials,
    }
}

/// Contract: the held credential of a kind and a candidate belong to the same
/// account only on the identity fields that kind defines (design D2). A
/// credential of a kind the queue holds nothing for matches, because there is
/// no account to differ from.
#[rstest]
// Emby identifies its account by the server and the user id.
#[case::emby_same_identity(
    emby_credential("https://emby.test", "u1", "held"),
    emby_credential("https://emby.test/", "u1", "new"),
    true
)]
#[case::emby_other_server(
    emby_credential("https://emby.test", "u1", "held"),
    emby_credential("https://other.test", "u1", "new"),
    false
)]
#[case::emby_other_user(
    emby_credential("https://emby.test", "u1", "held"),
    emby_credential("https://emby.test", "u2", "new"),
    false
)]
// Audiobookshelf has no user field: its API key is the identity.
#[case::audiobookshelf_same_identity(
    abs_credential("https://abs.test", "key-1"),
    abs_credential("https://abs.test", "key-1"),
    true
)]
#[case::audiobookshelf_other_server(
    abs_credential("https://abs.test", "key-1"),
    abs_credential("https://other.test", "key-1"),
    false
)]
#[case::audiobookshelf_other_key(
    abs_credential("https://abs.test", "key-1"),
    abs_credential("https://abs.test", "key-2"),
    false
)]
// Subsonic identifies its account by the server and the user name.
#[case::subsonic_same_identity(
    subsonic_credential("https://music.test", "alice", "held"),
    subsonic_credential("https://music.test/", "alice", "new"),
    true
)]
#[case::subsonic_other_server(
    subsonic_credential("https://music.test", "alice", "held"),
    subsonic_credential("https://other.test", "alice", "new"),
    false
)]
#[case::subsonic_other_user(
    subsonic_credential("https://music.test", "alice", "held"),
    subsonic_credential("https://music.test", "bob", "new"),
    false
)]
fn identity_conflict_compares_that_kinds_identity_fields(
    #[case] held: QueueCredential,
    #[case] candidate: QueueCredential,
    #[case] matches: bool,
) {
    let mut credentials = QueueCredentials::default();
    credentials.install(held);
    assert_eq!(credentials.identity_conflict(&candidate).is_none(), matches);
}

/// Contract: an empty store matches every candidate, so a first credential
/// never conflicts with a held account.
#[test]
fn an_empty_store_matches_every_candidate() {
    let credentials = QueueCredentials::default();
    assert!(
        credentials
            .identity_conflict(&emby_credential("https://emby.test", "u1", "token"))
            .is_none()
    );
}

/// Contract: the reason a different account is rejected names the kind, the
/// server the queue holds, and the account the queue holds, and no secret
/// (design D2, D9).
#[rstest]
#[case::emby(
    emby_credential("https://emby.test", "u1", "held-secret"),
    emby_credential("https://other.test", "u1", "new-secret"),
    "the queue holds Emby on https://emby.test for u1; a different account needs a queue replacement"
)]
#[case::subsonic(
    subsonic_credential("https://music.test", "alice", "held-secret"),
    subsonic_credential("https://music.test", "bob", "new-secret"),
    "the queue holds Subsonic on https://music.test for alice; a different account needs a queue replacement"
)]
#[case::audiobookshelf(
    abs_credential("https://abs.test", "held-secret"),
    abs_credential("https://abs.test", "new-secret"),
    "the queue holds Audiobookshelf on https://abs.test with another API key; a new key needs a queue replacement"
)]
fn identity_conflict_names_identity_fields_only(
    #[case] held: QueueCredential,
    #[case] candidate: QueueCredential,
    #[case] expected: &str,
) {
    let mut credentials = QueueCredentials::default();
    credentials.install(held);
    let reason = credentials
        .identity_conflict(&candidate)
        .expect("a different account is a conflict");
    assert_eq!(reason, expected);
    assert!(!reason.contains("held-secret"));
    assert!(!reason.contains("new-secret"));
}
