//! A Subsonic track's scrobble reporting (change `add-subsonic-service`,
//! design D11): the one completion verdict every exit path reaches, and the
//! reporter that sends the now-playing report and the submission it allows.

use crate::EndFileReason;
use mbv_queue::SubsonicQueueItem;
use std::sync::Arc;
use std::thread;

/// The share of a track's length at or above which a listen counts as played
/// (design D11).
const PLAYED_SHARE: f64 = 0.95;

/// Why a Subsonic occurrence's playback ended, as far as completion cares.
/// Every exit path reduces its own end to this one fact, so an advance and a
/// shutdown that know the same facts reach one verdict.
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum PlaybackEnd {
    /// The player reached the end of the file.
    EndOfFile,
    /// Playback ended for any other reason: a skip, a stop, a quit, or an
    /// error.
    Interrupted,
}

impl PlaybackEnd {
    /// mpv's own end-file `reason` reduced to what completion cares about: only
    /// `Eof` ends a file, never a stop, a quit request, or a redirect.
    pub(crate) const fn of_end_file(reason: EndFileReason) -> Self {
        match reason {
            EndFileReason::Eof => Self::EndOfFile,
            EndFileReason::Stop | EndFileReason::Quit | EndFileReason::Redirect => {
                Self::Interrupted
            }
        }
    }
}

/// The one completion verdict of a Subsonic occurrence (design D11). A track
/// completed when the player reached the end of its file, or when the last
/// valid position reached 95% of the track's `duration_seconds`. A track whose
/// length the server did not report completes only at the end of its file.
///
/// `is_near_end` (`proxy.rs`) is not this rule: it is always false for audio,
/// so it never sees a completed track.
#[must_use]
pub fn subsonic_occurrence_completed(
    end: PlaybackEnd,
    last_position_seconds: f64,
    duration_seconds: f64,
) -> bool {
    end == PlaybackEnd::EndOfFile
        || (duration_seconds > 0.0 && last_position_seconds >= duration_seconds * PLAYED_SHARE)
}

/// What the reporter does when the Service rejects the credential a report
/// used. The packaged owner turns it into its own report; a track that keeps no
/// rejection hook ignores the rejection (change `mbvd-queue-credentials`, design
/// D5a).
pub type ScrobbleRejectionHook = Arc<dyn Fn() + Send + Sync>;

/// What one scrobble report needs from the Service: one bounded `scrobble`
/// call. `SubsonicClient` implements it for the live path; a test substitutes
/// its own sink.
pub(crate) trait ScrobbleSink: Send + Sync {
    fn scrobble(&self, track_id: &str, submission: bool)
    -> Result<(), mbv_subsonic::SubsonicError>;
}

impl ScrobbleSink for mbv_subsonic::SubsonicClient {
    fn scrobble(
        &self,
        track_id: &str,
        submission: bool,
    ) -> Result<(), mbv_subsonic::SubsonicError> {
        mbv_subsonic::SubsonicClient::scrobble(self, track_id, submission)
    }
}

/// One track's scrobble reporting (design D11): a now-playing report when the
/// track starts, and a submission when it closes having completed. The reports
/// leave on one short-lived worker thread per track, in the order they were
/// dispatched, each bounded by the client's own 5 second request bound. A
/// failed report is logged and changes nothing about playback.
///
/// Public because the Cast output drives the same reporter through the same
/// verdict; the local run builds it through `ActiveItemLifecycle`.
pub struct ScrobbleReporter {
    /// The worker's inbox; dropping it lets the worker send what is queued and
    /// end.
    reports: Option<std::sync::mpsc::Sender<bool>>,
    track_id: String,
    duration_seconds: f64,
    closed: bool,
}

impl std::fmt::Debug for ScrobbleReporter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ScrobbleReporter")
            .field("track_id", &self.track_id)
            .field("duration_seconds", &self.duration_seconds)
            .field("closed", &self.closed)
            .finish_non_exhaustive()
    }
}

impl ScrobbleReporter {
    /// The reporter of one track, reported through `client`. `None` when the
    /// worker thread cannot start: the track then plays with no scrobble
    /// report, exactly as a failed report leaves it.
    #[must_use]
    pub fn new(client: mbv_subsonic::SubsonicClient, track: &SubsonicQueueItem) -> Option<Self> {
        Self::with_sink(Arc::new(client), track, None)
    }

    /// The reporter of one track whose rejected credential `hook` hears about.
    #[must_use]
    pub fn with_rejection_hook(
        client: mbv_subsonic::SubsonicClient,
        track: &SubsonicQueueItem,
        hook: ScrobbleRejectionHook,
    ) -> Option<Self> {
        Self::with_sink(Arc::new(client), track, Some(hook))
    }

    fn with_sink(
        sink: Arc<dyn ScrobbleSink>,
        track: &SubsonicQueueItem,
        hook: Option<ScrobbleRejectionHook>,
    ) -> Option<Self> {
        let (reports, inbox) = std::sync::mpsc::channel::<bool>();
        let track_id = track.track_id.clone();
        let worker_track = track_id.clone();
        match thread::Builder::new()
            .name("mbv-subsonic-scrobble".to_owned())
            .spawn(move || run_scrobble_worker(sink.as_ref(), &worker_track, inbox, hook.as_ref()))
        {
            Ok(_handle) => Some(Self {
                reports: Some(reports),
                track_id,
                duration_seconds: mbv_emby_model::ticks_to_seconds(track.duration_ticks()),
                closed: false,
            }),
            Err(error) => {
                tracing::warn!(name: "player.subsonic_scrobble.worker_failed", target: "player", track = %track_id, error = %error, "Subsonic scrobble worker could not start; the track reports nothing");
                None
            }
        }
    }

    /// The now-playing report of a track that starts now. Sent once, when the
    /// track becomes the active item.
    pub fn start(&mut self) {
        self.report(false);
    }

    /// The report of a track that closed at `position_ticks` after `end`: one
    /// submission, and only when [`subsonic_occurrence_completed`] says the
    /// occurrence completed. Idempotent — a second close reports nothing,
    /// whichever exit path reaches it.
    pub fn close(&mut self, position_ticks: i64, end: PlaybackEnd) {
        if self.closed {
            return;
        }
        self.closed = true;
        let position_seconds = mbv_emby_model::ticks_to_seconds(position_ticks.max(0));
        if subsonic_occurrence_completed(end, position_seconds, self.duration_seconds) {
            self.report(true);
        }
    }

    /// Hand one report to the worker. A worker that is already gone is logged
    /// and never turns into a playback error.
    fn report(&mut self, submission: bool) {
        let Some(reports) = self.reports.as_ref() else {
            return;
        };
        if reports.send(submission).is_err() {
            tracing::warn!(name: "player.subsonic_scrobble.unreported", target: "player", track = %self.track_id, submission, "Subsonic scrobble report reached no worker");
            self.reports = None;
        }
    }
}

/// The worker of one track's reporter: every dispatched report in order, and
/// a failure logged. A rejected credential also reaches the rejection hook,
/// which the caller uses to report it once.
fn run_scrobble_worker(
    sink: &dyn ScrobbleSink,
    track_id: &str,
    reports: std::sync::mpsc::Receiver<bool>,
    hook: Option<&ScrobbleRejectionHook>,
) {
    for submission in reports {
        if let Err(error) = sink.scrobble(track_id, submission) {
            tracing::warn!(name: "player.subsonic_scrobble.failed", target: "player", track = %track_id, submission, error = %error, "Subsonic scrobble report failed");
            if error == mbv_subsonic::SubsonicError::CredentialRejected
                && let Some(hook) = hook
            {
                hook();
            }
        }
    }
}

#[cfg(test)]
mod tests;
