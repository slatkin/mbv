//! The start of a replaced queue on packaged `mbvd` (change
//! `mbvd-queue-credentials`, design D3 step 5): the queue starts only after the
//! Service runtimes its credentials staged are installed, so the first play
//! after a credential arrives uses that credential.

use super::*;

/// Contract: design D3 step 5 — the replacement's first play runs on the
/// runtimes its credentials install. The player's Emby pair is the credential
/// the edit carried, its run is admitted with the Audiobookshelf context those
/// credentials install (a submit without it fails), and the Subsonic route the
/// tracks resolve through is present (spec `packaged-queue-credentials` —
/// *Service runtimes follow Queue credentials*, scenario *First Emby credential
/// arrives*).
#[test]
fn a_packaged_replace_starts_on_the_first_credentials_it_carries() {
    let (mut t, client_id, _client_rx) = packaged_loop(Vec::new(), 0);
    assert!(
        !t.event_loop.player.status.lock().unwrap().active,
        "a cold owner plays nothing before the edit"
    );

    let _reply = send_edit(
        &mut t,
        client_id,
        replace_cmd(
            vec![
                emby_qi("movie", "Video", "Movie"),
                abs_qi("li_1", "ep_1"),
                subsonic_qi("track"),
            ],
            vec![
                emby_credential("https://emby.test", "u1", "first-token"),
                abs_credential("https://abs.test", "first-key"),
                subsonic_credential("https://music.test", "alice", "first-token"),
            ],
        ),
    );

    assert_eq!(
        t.event_loop.player.emby_credentials(),
        Some(("https://emby.test".to_string(), "first-token".to_string())),
        "the player plays with the Emby credential the edit carried"
    );
    let status = t.event_loop.player.status.lock().unwrap().clone();
    assert!(
        status.active && status.queue_len == 3,
        "the player admitted the whole queue, Audiobookshelf slots included"
    );
    assert_eq!(
        t.event_loop.player.subsonic_generation(),
        t.event_loop
            .subsonic_runtime
            .as_ref()
            .map(|runtime| runtime.generation),
        "a Subsonic track resolves through the route the edit installed"
    );
}
