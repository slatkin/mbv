//! The credential rules of a queue edit on the packaged owner (change
//! `mbvd-queue-credentials`, design D2, D3, D4): what each edit installs,
//! refreshes, and rejects.

use super::*;

/// Contract: spec `packaged-queue-credentials` — *A queue replacement installs
/// its own credentials* (scenario *Replacement from a different account*). A
/// replacement drops the credential of the account the queue held and installs
/// the one it carries.
#[test]
fn a_packaged_replacement_installs_its_own_credentials() {
    let (mut t, client_id, _client_rx) = packaged_loop(vec![subsonic_qi("old")], 0);
    t.event_loop
        .owner
        .queue_credentials
        .install(subsonic_credential(
            "https://music.test",
            "alice",
            "held-token",
        ));

    let _reply = send_edit(
        &mut t,
        client_id,
        replace_cmd(
            vec![subsonic_qi("new")],
            vec![subsonic_credential(
                "https://other.test",
                "bob",
                "new-token",
            )],
        ),
    );

    assert_eq!(
        t.event_loop.owner.core.queue.slots()[0].item.id(),
        "new",
        "the replacement installs the queue it carries"
    );
    assert!(
        t.event_loop
            .owner
            .queue_credentials
            .identity_conflict(&subsonic_credential(
                "https://other.test",
                "bob",
                "other-token"
            ))
            .is_none(),
        "the queue holds only the replacement's Subsonic account"
    );
}

/// Contract: spec `packaged-queue-credentials` — *An add with the same account
/// refreshes the credential* (scenario *Client sends a refreshed Subsonic
/// token*): a credential for the same server and user but a different token and
/// salt replaces the held secret, and later Subsonic requests use it.
#[test]
fn an_append_from_the_same_account_refreshes_the_subsonic_token() {
    let (mut t, client_id, _client_rx) = packaged_loop(vec![subsonic_qi("held")], 0);
    t.event_loop
        .owner
        .queue_credentials
        .install(subsonic_credential(
            "https://music.test",
            "alice",
            "held-token",
        ));

    let _reply = send_edit(
        &mut t,
        client_id,
        append_cmd(
            vec![subsonic_qi("added")],
            vec![mbv_ctrl::QueueCredential::Subsonic {
                server_url: "https://music.test".into(),
                username: "alice".into(),
                token: mbv_ctrl::ServiceSecret::from("refreshed-token"),
                salt: mbv_ctrl::ServiceSecret::from("refreshed-salt"),
            }],
        ),
    );

    assert_eq!(
        t.event_loop.owner.core.queue.len(),
        2,
        "the append lands on the queue"
    );
    assert_eq!(
        t.event_loop
            .subsonic_runtime
            .as_ref()
            .map(|runtime| runtime.auth.clone()),
        Some(mbv_subsonic::SubsonicAuth::Token {
            token: "refreshed-token".into(),
            salt: "refreshed-salt".into(),
        }),
        "later Subsonic requests use the refreshed token and salt"
    );
}

/// Contract: spec `packaged-queue-credentials` — *An add with a different
/// account is rejected* (scenario *Second Client uses another Subsonic
/// server*).
#[test]
fn an_append_from_another_subsonic_server_is_rejected() {
    let (mut t, client_id, _client_rx) = packaged_loop(vec![subsonic_qi("held")], 0);
    t.event_loop
        .owner
        .queue_credentials
        .install(subsonic_credential(
            "https://music.test",
            "alice",
            "held-token",
        ));

    let reply = send_edit(
        &mut t,
        client_id,
        append_cmd(
            vec![subsonic_qi("added")],
            vec![subsonic_credential(
                "https://other.test",
                "alice",
                "other-token",
            )],
        ),
    );

    let CtrlEvent::CommandRejected(reason) = recv_event(&reply) else {
        panic!("the append from another server must be rejected");
    };
    assert!(
        reason.contains("Subsonic"),
        "the reason names the kind: {reason}"
    );
    assert!(
        reason.contains("https://music.test"),
        "the reason names the server the queue holds: {reason}"
    );
    assert_eq!(
        t.event_loop.owner.core.queue.len(),
        1,
        "a rejected append leaves the queue unchanged"
    );
    assert!(
        t.event_loop
            .owner
            .queue_credentials
            .identity_conflict(&subsonic_credential("https://music.test", "alice", "other"))
            .is_none(),
        "a rejected append keeps the credential the queue held"
    );
}

/// Contract: spec `packaged-queue-credentials` — *An add can use a credential
/// the queue already holds* (scenario *Append without a credential to a queue
/// that has one*).
#[test]
fn an_append_without_a_credential_uses_the_held_one() {
    let (mut t, client_id, _client_rx) = packaged_loop(vec![subsonic_qi("held")], 0);
    t.event_loop
        .owner
        .queue_credentials
        .install(subsonic_credential(
            "https://music.test",
            "alice",
            "held-token",
        ));

    let _reply = send_edit(
        &mut t,
        client_id,
        append_cmd(vec![subsonic_qi("added")], Vec::new()),
    );

    assert_eq!(
        t.event_loop.owner.core.queue.len(),
        2,
        "the append lands on the queue with the held credential"
    );
    assert!(
        t.event_loop
            .owner
            .queue_credentials
            .identity_conflict(&subsonic_credential("https://music.test", "alice", "other"))
            .is_none(),
        "the queue keeps the Subsonic account it held"
    );
}

/// Contract: spec `unified-playback-queue` — *A Player owner binds only
/// playable items* (scenario *Packaged mbvd receives a Service item without a
/// credential*), and `packaged-queue-credentials` scenario *Older Client sends
/// Subsonic items without credentials*. Emby is admitted by its runtime and not
/// by a credential, so its item is rejected by name when that runtime is absent
/// too (design D4 of `mbvd-emby-stored-setup`).
#[rstest]
#[case::subsonic(subsonic_qi("track"), "Subsonic")]
#[case::emby(emby_qi("movie", "Video", "Movie"), "Emby")]
fn a_service_item_without_its_capability_is_rejected_naming_its_kind(
    #[case] item: QueueItem,
    #[case] kind: &str,
) {
    let (mut t, client_id, _client_rx) = packaged_loop(Vec::new(), 0);

    let reply = send_edit(&mut t, client_id, replace_cmd(vec![item], Vec::new()));

    let CtrlEvent::CommandRejected(reason) = recv_event(&reply) else {
        panic!("a {kind} item the owner cannot serve must be rejected");
    };
    assert!(
        reason.contains(kind),
        "the reason names the missing capability: {reason}"
    );
    assert_eq!(
        t.event_loop.owner.core.queue.len(),
        0,
        "a rejected replacement leaves the queue unchanged"
    );
}

/// Contract: spec `unified-playback-queue` — *A Player owner binds only
/// playable items* (scenario *Packaged mbvd receives an Emby item with stored
/// Emby setup*): an edit that carries no Queue credential still lands its Emby
/// item, because the Emby capability comes from the runtime and not from the
/// credential set (design D4 of `mbvd-emby-stored-setup`).
#[test]
fn a_packaged_owner_with_an_emby_runtime_admits_an_emby_item_with_no_credential() {
    let (mut t, client_id, _client_rx) = packaged_loop(Vec::new(), 0);
    // The Emby runtime a stored Emby setup installs, as `mbvd` builds it at
    // startup: the client carries the stored token, and the owner context runs
    // it.
    t.event_loop.client.lock().unwrap().token = "stored-token".to_string();
    t.event_loop.emby_runtime = Some(crate::EmbyOwnerContext::from_client(
        t.event_loop.client.lock().unwrap().clone(),
        1,
    ));

    let _reply = send_edit(
        &mut t,
        client_id,
        replace_cmd(vec![emby_qi("movie", "Video", "Movie")], Vec::new()),
    );

    assert_eq!(
        t.event_loop.owner.core.queue.len(),
        1,
        "the Emby item of an edit with no credential lands on the queue"
    );
}

/// Contract: spec `ctrl-protocol` — *Only a capable Owner accepts Queue
/// credentials* (scenario *Queue credential reaches a Local daemon*).
#[test]
fn a_local_owner_rejects_queue_credentials() {
    let mut t = test_loop_with_role(DaemonRole::Local);
    let (client_id, _client_rx) = connect_client(&mut t.event_loop.ctrl_clients.lock().unwrap());

    let reply = send_edit(
        &mut t,
        client_id,
        replace_cmd(
            vec![subsonic_qi("track")],
            vec![subsonic_credential("https://music.test", "alice", "token")],
        ),
    );

    let CtrlEvent::CommandRejected(reason) = recv_event(&reply) else {
        panic!("the Local daemon must reject a Queue credential");
    };
    assert!(
        reason.contains("does not take Service credentials"),
        "the reason says the owner takes none: {reason}"
    );
    assert_eq!(
        t.event_loop.owner.core.queue.len(),
        0,
        "a rejected replacement leaves the queue unchanged"
    );
}
