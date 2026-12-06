use std::{backtrace::Backtrace, error::Error, fmt, io, sync::mpsc};

#[derive(Debug)]
pub struct AudioOutputError {
    kind: AudioOutputErrorKind,
    backtrace: Backtrace,
}

#[derive(Debug)]
enum AudioOutputErrorKind {
    Spawn(io::Error),
    StartupTimeout(mpsc::RecvTimeoutError),
    WorkerStopped,
    SnapshotPoisoned,
    Operation {
        name: &'static str,
        message: &'static str,
        source: Box<dyn Error + Send + Sync>,
    },
}

impl AudioOutputError {
    /// Backtrace captured when this error was created.
    #[must_use]
    pub fn backtrace(&self) -> &Backtrace {
        &self.backtrace
    }

    pub(crate) fn worker_stopped() -> Self {
        Self {
            kind: AudioOutputErrorKind::WorkerStopped,
            backtrace: Backtrace::capture(),
        }
    }

    pub(crate) fn snapshot_poisoned() -> Self {
        Self {
            kind: AudioOutputErrorKind::SnapshotPoisoned,
            backtrace: Backtrace::capture(),
        }
    }

    pub(crate) fn operation(
        name: &'static str,
        message: &'static str,
        source: Box<dyn Error + Send + Sync>,
    ) -> Self {
        Self {
            kind: AudioOutputErrorKind::Operation {
                name,
                message,
                source,
            },
            backtrace: Backtrace::capture(),
        }
    }

    #[must_use]
    pub fn kind_name(&self) -> &'static str {
        match &self.kind {
            AudioOutputErrorKind::Spawn(_) => "audio_output.spawn",
            AudioOutputErrorKind::StartupTimeout(_) => "audio_output.startup_timeout",
            AudioOutputErrorKind::WorkerStopped => "audio_output.worker_stopped",
            AudioOutputErrorKind::SnapshotPoisoned => "audio_output.snapshot_poisoned",
            AudioOutputErrorKind::Operation { name, .. } => name,
        }
    }
}

impl fmt::Display for AudioOutputError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.kind {
            AudioOutputErrorKind::Spawn(error) => {
                write!(f, "failed to start PipeWire output worker: {error}")
            }
            AudioOutputErrorKind::StartupTimeout(error) => {
                write!(f, "PipeWire output startup readiness timed out: {error}")
            }
            AudioOutputErrorKind::WorkerStopped => {
                f.write_str("PipeWire output worker stopped unexpectedly")
            }
            AudioOutputErrorKind::SnapshotPoisoned => {
                f.write_str("PipeWire output snapshot was poisoned")
            }
            AudioOutputErrorKind::Operation {
                message, source, ..
            } => {
                write!(f, "{message}: {source}")
            }
        }
    }
}

impl Error for AudioOutputError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match &self.kind {
            AudioOutputErrorKind::Spawn(error) => Some(error),
            AudioOutputErrorKind::StartupTimeout(error) => Some(error),
            AudioOutputErrorKind::Operation { source, .. } => Some(source.as_ref()),
            AudioOutputErrorKind::WorkerStopped | AudioOutputErrorKind::SnapshotPoisoned => None,
        }
    }
}

impl From<io::Error> for AudioOutputError {
    fn from(source: io::Error) -> Self {
        Self {
            kind: AudioOutputErrorKind::Spawn(source),
            backtrace: Backtrace::capture(),
        }
    }
}

impl From<mpsc::RecvTimeoutError> for AudioOutputError {
    fn from(source: mpsc::RecvTimeoutError) -> Self {
        Self {
            kind: AudioOutputErrorKind::StartupTimeout(source),
            backtrace: Backtrace::capture(),
        }
    }
}
