//! Contract tests for `start_session` host-specific post-init configuration.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::Mutex;
use std::thread;

use rstest::rstest;
use serde_json::Value;

use super::{MpvRunConfig, ResolvedSpawn, start_session};
use crate::mpv_session::spawn::{RunHost, Spawner};

fn run_config(headless: bool) -> MpvRunConfig {
    MpvRunConfig {
        headless,
        use_mpv_config: false,
        video_cache_forward_mb: 50,
        video_cache_back_mb: 100,
        no_scripts: true,
        always_skip_intro: false,
        audio_pipe_path: None,
        audio_pipe_samplerate: 48_000,
        audio_pipe_bitdepth: 16,
        audio_device: Some("alsa".to_owned()),
    }
}

fn dummy_resolved() -> ResolvedSpawn {
    ResolvedSpawn {
        ipc_path: "/unused/mpv.sock".to_owned(),
        config_dir: PathBuf::from("/unused/mpv-config"),
        overlay: None,
    }
}

/// Runs `start_session` against an in-memory socket pair backed by a stub peer
/// that replies `{"error":"success"}` to every request and returns the list of
/// `set_property` names sent during startup.
fn recorded_startup_properties(in_process: bool, headless: bool) -> Vec<String> {
    let (client, peer) = UnixStream::pair().expect("socket pair");
    let peer_thread = thread::spawn(move || {
        let mut writer = peer.try_clone().expect("clone peer socket");
        let mut reader = BufReader::new(peer);
        let mut set_props = Vec::new();
        let mut line = String::new();
        while reader.read_line(&mut line).expect("read peer line") > 0 {
            let msg: Value = serde_json::from_str(&line).expect("valid JSON IPC request");
            let req_id = msg["request_id"].as_u64().expect("request_id");
            if msg["command"][0].as_str() == Some("set_property")
                && let Some(name) = msg["command"][1].as_str()
            {
                set_props.push(name.to_owned());
            }
            writeln!(writer, r#"{{"request_id":{req_id},"error":"success"}}"#).expect("write ack");
            writer.flush().expect("flush ack");
            line.clear();
        }
        set_props
    });

    let client = Mutex::new(Some(client));
    let spawner = Spawner::with_start(Box::new(move |_| {
        let stream = client.lock().unwrap().take().expect("single start");
        let host = if in_process {
            RunHost::InProcess
        } else {
            RunHost::Window
        };
        Ok((host, stream))
    }));

    let (mpv, startup_pause_armed) =
        start_session(&spawner, None, &run_config(headless), &dummy_resolved())
            .expect("start_session succeeds against stub peer");
    assert!(!startup_pause_armed);
    drop(mpv);
    peer_thread.join().expect("peer thread joins cleanly")
}

/// Contract: an in-process `libmpv` host (Android TV) owns its own `vo`,
/// `hwdec`, cache, and audio-output configuration across runs, so
/// `start_session` sends no `set_property` overrides for either video or audio
/// (headless) runs. Non-in-process hosts keep applying desktop policies.
#[rstest]
#[case::in_process_video(true, false, &[])]
#[case::in_process_headless_audio(true, true, &[])]
#[case::desktop_video(
    false,
    false,
    &["demuxer-max-bytes", "demuxer-max-back-bytes", "hwdec", "audio-device"]
)]
#[case::desktop_headless_audio(
    false,
    true,
    &["vo", "force-window", "audio-display", "demuxer-max-bytes", "demuxer-max-back-bytes", "audio-device"]
)]
fn start_session_preserves_in_process_host_properties(
    #[case] in_process: bool,
    #[case] headless: bool,
    #[case] expected_props: &[&str],
) {
    let actual = recorded_startup_properties(in_process, headless);
    let expected: Vec<String> = expected_props.iter().map(|s| (*s).to_owned()).collect();
    assert_eq!(actual, expected);
}
