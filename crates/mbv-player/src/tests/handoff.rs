//! The one-shot overrides a run inherits from the playback host it replaces
//! (change `toggle-video-in-window`, design D3): the outgoing run's mute state
//! and track selection survive the swap, and the track override applies to the
//! new run's first file load only.

use super::queue_move::socket_pair_mpv;
use super::*;
use std::io::Read;
use std::sync::Mutex;

/// The `set_property` writes the run issued for `names`, read from the peer end
/// of the socket-pair session in order.
fn captured_property_writes(
    peer: &mut std::os::unix::net::UnixStream,
    names: &[&str],
) -> Vec<(String, serde_json::Value)> {
    peer.set_nonblocking(true).expect("nonblocking peer");
    let mut bytes = Vec::new();
    let mut chunk = [0u8; 4096];
    loop {
        match peer.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => bytes.extend_from_slice(&chunk[..n]),
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => break,
            Err(error) => panic!("peer socket read failed: {error}"),
        }
    }
    String::from_utf8(bytes)
        .expect("utf8 mpv commands")
        .lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .filter_map(|value| {
            let command = value.get("command")?.as_array()?;
            if command.first()?.as_str()? != "set_property" {
                return None;
            }
            let name = command.get(1)?.as_str()?;
            names.contains(&name).then(|| {
                (
                    name.to_string(),
                    command.get(2).cloned().unwrap_or_default(),
                )
            })
        })
        .collect()
}

/// Contract: a handed-off run starts muted when the outgoing run was muted, so
/// switching playback host never brings back sound the user turned off.
#[test]
fn a_handed_off_run_starts_muted() {
    let (mpv, mut peer) = socket_pair_mpv();
    let status = Arc::new(Mutex::new(PlayerStatus::default()));

    init_volume(&mpv, &status, 70, true, true);

    assert_eq!(
        captured_property_writes(&mut peer, &["mute"]),
        vec![("mute".to_string(), serde_json::json!(true))],
        "the replacement run starts muted"
    );
    assert!(status.lock().unwrap().muted, "the status reports the mute");
}

/// Contract: a run without a mute override clears the mute an earlier run left
/// on the long-lived window host's mpv, so status and mpv agree.
#[test]
fn a_run_without_an_override_clears_the_previous_mute() {
    let (mpv, mut peer) = socket_pair_mpv();
    let status = Arc::new(Mutex::new(PlayerStatus::default()));

    init_volume(&mpv, &status, 70, false, true);

    assert_eq!(
        captured_property_writes(&mut peer, &["mute"]),
        vec![("mute".to_string(), serde_json::json!(false))],
        "the run clears the inherited mute"
    );
    assert!(!status.lock().unwrap().muted, "the status reports no mute");
}

/// Contract: a run on the Owner's own fresh `mpv` child writes no mute, so a
/// `mute=yes` in the user's `mpv.conf` (`use_mpv_config`) stands, and the
/// observed property decides the status (change `toggle-video-in-window`,
/// review finding 5).
#[test]
fn a_run_on_its_own_child_leaves_the_configured_mute_alone() {
    let (mpv, mut peer) = socket_pair_mpv();
    let status = Arc::new(Mutex::new(PlayerStatus::default()));

    init_volume(&mpv, &status, 70, false, false);

    assert_eq!(
        captured_property_writes(&mut peer, &["volume", "mute"])
            .iter()
            .map(|(name, _)| name.as_str())
            .collect::<Vec<_>>(),
        vec!["volume"],
        "the run writes its volume only, so a configured mute stands"
    );
}

/// Contract: the handed-off track selection replaces `auto_select_tracks` on
/// the first file load — subtitles `0` meaning explicitly off — and is taken
/// there, so the queue's later slots auto-select normally.
#[test]
fn a_handoff_override_selects_the_tracks_once_on_the_first_file_load() {
    let (mut session, status, _events, http) = make_queue_session_for_pos_tests_with_mock(0);
    // The run's start and progress reports race for the mock's answers.
    for _ in 0..6 {
        http.respond(200, "");
    }
    session.handoff_overrides = Some(HandoffOverrides {
        audio_id: Some(2),
        sub_id: Some(0),
        muted: true,
    });
    let (mpv, mut peer) = socket_pair_mpv();

    session.on_playback_restart(&mpv);
    let first_load = captured_property_writes(&mut peer, &["aid", "sid"]);
    session.on_playback_restart(&mpv);
    let later_load = captured_property_writes(&mut peer, &["aid", "sid"]);

    assert_eq!(
        first_load,
        vec![
            ("aid".to_string(), serde_json::json!(2)),
            ("sid".to_string(), serde_json::json!("no")),
        ],
        "the first load keeps the handed-off tracks"
    );
    assert!(
        later_load.is_empty(),
        "a later slot selects its own tracks: {later_load:?}"
    );
    assert!(
        session.handoff_overrides.is_none(),
        "the override is one-shot"
    );
    assert_eq!(status.lock().unwrap().audio_id, 2);
    assert_eq!(status.lock().unwrap().sub_id, 0);
}

/// Contract: spec `window-video-route` — a switch that could not read the
/// outgoing run's track selection hands over none, so the replacement run
/// applies the user's subtitle preference instead of keeping a selection nobody
/// made. Guards the PR 1139 review finding: a switch inside the run's seed
/// window dropped the preference and skipped the selection entirely.
#[test]
fn a_handoff_that_names_no_track_leaves_the_selection_to_the_preference() {
    let (mut session, _status, _events, http) = make_queue_session_for_pos_tests_with_mock(0);
    // The run's start and progress reports race for the mock's answers.
    for _ in 0..6 {
        http.respond(200, "");
    }
    session.handoff_overrides = Some(HandoffOverrides {
        audio_id: None,
        sub_id: None,
        muted: true,
    });
    session.subtitle_prefs.lock().unwrap().mode = "None".to_string();
    let (mpv, mut peer) = socket_pair_mpv();

    session.on_playback_restart(&mpv);

    assert_eq!(
        captured_property_writes(&mut peer, &["aid", "sid"]),
        vec![("sid".to_string(), serde_json::json!("no"))],
        "the preference selects the tracks: subtitles off, no audio override"
    );
}
