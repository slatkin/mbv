use crate::app::dispatch::session::snapcast_setup_input::SnapcastSetupInput;
use mbv_core::service_runtime::{ServiceState, SetupGeneration};
use std::sync::mpsc;

/// The validated Snapserver endpoint of a successful Snapcast setup
/// validation (`add-snapcast-service`, design D3/D7): the worker validated
/// exactly this host, port, and TLS, so the completion carries them for the
/// save and the worker start.
#[derive(Debug)]
pub struct SnapcastValidatedCandidate {
    pub(in crate::app) host: String,
    pub(in crate::app) port: u16,
    pub(in crate::app) tls: Option<mbv_config::SnapcastTls>,
}

#[derive(Debug)]
pub struct SnapcastSetupCompletion {
    pub(in crate::app) generation: SetupGeneration,
    pub(in crate::app) previous_state: ServiceState,
    pub(in crate::app) result: Result<SnapcastValidatedCandidate, mbv_snapcast::SnapcastError>,
}

/// The answer of a Snapcast setup Test (the Service page's Test button): the
/// typed values checked against the Snapserver with nothing saved. The
/// worker always sends one completion before exiting.
#[derive(Debug)]
pub struct SnapcastSetupTestCompletion {
    pub(in crate::app) result: Result<(), mbv_snapcast::SnapcastError>,
}

pub(in crate::app) fn start_snapcast_setup_test(
    input: SnapcastSetupInput,
) -> mpsc::Receiver<SnapcastSetupTestCompletion> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let result = mbv_snapcast::validate(&input.endpoint());
        let _ = tx.send(SnapcastSetupTestCompletion { result });
    });
    rx
}

/// Snapcast setup validation off the core thread (spec `snapcast-service`):
/// one-shot connect and RPC-version check through `mbv_snapcast::validate`,
/// no reconnect. The worker always sends one completion before exiting; the
/// drain generation-gates it.
pub(in crate::app) fn start_snapcast_validation(
    input: SnapcastSetupInput,
    generation: SetupGeneration,
    previous_state: ServiceState,
) -> mpsc::Receiver<SnapcastSetupCompletion> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let result =
            mbv_snapcast::validate(&input.endpoint()).map(|()| SnapcastValidatedCandidate {
                host: input.host,
                port: input.port,
                tls: input.tls,
            });
        let _ = tx.send(SnapcastSetupCompletion {
            generation,
            previous_state,
            result,
        });
    });
    rx
}
