use std::error::Error;
use std::io;

use mbv_audio_output::AudioOutputWorker;

/// The startup handshake reports the `Failed` path when the connect step fails, and no
/// `PipeWire` daemon is involved: the injected step returns its own error.
#[test]
fn connect_failure_reports_failed_startup() {
    let result = AudioOutputWorker::start_with(
        |_context| {
            Err(Box::new(io::Error::other("injected connect failure"))
                as Box<dyn Error + Send + Sync>)
        },
        || {},
    );

    let error = result.unwrap_err();

    assert_eq!(error.kind_name(), "audio_output.connect");
    assert!(error.to_string().contains("failed to connect to PipeWire"));
    assert!(error.to_string().contains("injected connect failure"));
}
