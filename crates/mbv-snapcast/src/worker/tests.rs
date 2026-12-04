//! Pure-helper tests for the worker: the RPC version check owns the contract
//! that only major version 23 is accepted, and the liveness watch owns the
//! contract that only a received frame proves a link alive.

mod tls;

use std::time::{Duration, Instant};

use serde_json::json;

use super::{LivenessAction, LivenessWatch};
use crate::SnapcastError;
use crate::worker::handshake::check_rpc_version;

#[test]
fn accepts_major_23() {
    assert_eq!(
        check_rpc_version(&json!({"major": 23, "minor": 0, "patch": 0})),
        Ok(())
    );
}

#[test]
fn refuses_other_major() {
    assert_eq!(
        check_rpc_version(&json!({"major": 24, "minor": 0, "patch": 0})),
        Err(SnapcastError::UnsupportedRpcVersion)
    );
}

#[test]
fn missing_major_is_malformed() {
    assert!(matches!(
        check_rpc_version(&json!({"minor": 0})),
        Err(SnapcastError::MalformedFrame { .. })
    ));
}

/// A watch that started counting silence at `base`.
fn watch_from(base: Instant) -> LivenessWatch {
    LivenessWatch {
        last_inbound: base,
        probe_sent: None,
    }
}

/// Contract: a silent link is probed only after the silence bound — silence
/// is normal between Snapserver notifications and must not read as death on
/// its own, but a link quiet for the bound needs a probe to stay believed.
#[test]
fn an_idle_link_is_probed_after_the_silence_bound() {
    let base = Instant::now();
    let watch = watch_from(base);
    assert!(matches!(
        watch.action(base + Duration::from_secs(29)),
        LivenessAction::Hold
    ));
    assert!(matches!(
        watch.action(base + Duration::from_secs(30)),
        LivenessAction::Probe
    ));
}

/// Contract: an open probe that goes unanswered for the probe bound ends the
/// link — a half-open peer answers nothing, so waiting longer would only
/// hold a dead connection ready.
#[test]
fn an_unanswered_probe_ends_the_link() {
    let base = Instant::now();
    let mut watch = watch_from(base);
    watch.probe_sent = Some(base);
    assert!(matches!(
        watch.action(base + Duration::from_secs(9)),
        LivenessAction::Hold
    ));
    assert!(matches!(
        watch.action(base + Duration::from_secs(10)),
        LivenessAction::Dead
    ));
}

/// Contract: a received frame is proof of life — it clears an open probe and
/// restarts the silence window, so a link the probe was just answered on is
/// believed again without another probe until it goes silent for the bound.
#[test]
fn a_received_frame_refreshes_the_watch_and_answers_the_probe() {
    let base = Instant::now();
    let mut watch = watch_from(base);
    watch.probe_sent = Some(base);
    watch.receive();
    assert!(matches!(
        watch.action(base + Duration::from_secs(10)),
        LivenessAction::Hold
    ));
    assert!(matches!(
        watch.action(base + Duration::from_secs(40)),
        LivenessAction::Probe
    ));
}
