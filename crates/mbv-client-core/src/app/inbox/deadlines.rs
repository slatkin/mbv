//! The App's time-driven work (design D4 of `event-driven-core-mailbox`): the
//! instant of each armed timer, the pass that runs the due ones, and the
//! blocking waits the Client thread uses between them.
//!
//! A timer stays armed from `next_deadline` until `run_due_deadlines` handles
//! it. An instant that has passed is still reported, so the caller does not
//! sleep; the pass then moves or clears that timer.

use crate::app::App;
use crate::app::infra::image_fetch::NAV_IDLE_DELAY;
use std::time::{Duration, Instant};

/// How often the Emby session re-states its capabilities while the socket is up.
const CAPABILITY_REFRESH: Duration = Duration::from_secs(600);

/// What one pass of due deadlines handled that the caller acts on.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct DeadlineReport {
    /// The navigation-idle gate opened in this pass. Reported once per opening.
    pub navigation_idle_opened: bool,
    /// An interrupted art retry came due since the previous pass.
    pub art_retry_due: bool,
    /// The pass removed at least one toast whose duration had run out.
    pub toast_expired: bool,
}

impl App {
    /// The earliest instant one of the App's timers needs the Client at. A
    /// passed instant is returned until [`App::run_due_deadlines`] handles it.
    #[must_use]
    pub fn next_deadline(&self) -> Option<Instant> {
        [
            self.settings_save_at,
            self.toasts.next_expiry(),
            self.opds_upload_deadline(),
            self.navigation_idle_deadline(),
            self.images.next_retry_after(self.last_art_retry_checked),
            self.capability_deadline(),
        ]
        .into_iter()
        .flatten()
        .min()
    }

    /// Runs every timer that is due at `now`: the settings save, toast expiry,
    /// the OPDS upload flush, the window video route offer, the navigation-idle
    /// opening, the art retry check, and the capability refresh.
    ///
    /// # Panics
    ///
    /// Panics while saving when the configuration lock is poisoned: a writer
    /// panicked holding it, and the cached configuration cannot be trusted.
    pub fn run_due_deadlines(&mut self, now: Instant) -> DeadlineReport {
        // A re-attached Owner link holds no route offer, so the state this
        // Client last sent is re-stated here (`add-gui-inline-video` design D7).
        self.sync_window_video_route_offer();
        if self.settings_save_at.is_some_and(|at| now >= at) {
            let cfg = self.config.lock().unwrap().clone();
            crate::app::config::save_config_with_ui(&cfg, &self.ui_config_snapshot());
            self.settings_save_at = None;
        }
        // `expire` drops the entries whose end is not after `now`, so a toast
        // is removed exactly when the earliest end has passed.
        let toast_expired = self.toasts.next_expiry().is_some_and(|at| at <= now);
        self.toasts.expire(now);
        self.flush_due_opds_kosync_uploads(now);
        let navigation_idle_opened = self.open_navigation_idle_gate(now);
        let art_retry_due = self
            .images
            .retry_passed_between(self.last_art_retry_checked, now);
        self.last_art_retry_checked = self.last_art_retry_checked.max(now);
        self.refresh_capabilities(now);
        DeadlineReport {
            navigation_idle_opened,
            art_retry_due,
            toast_expired,
        }
    }

    /// Waits for one event until `at`, then queues it at the back of the
    /// deferred events. Returns at once when `at` has passed.
    pub fn wait_until(&mut self, at: Instant) {
        let timeout = at.saturating_duration_since(Instant::now());
        // The inbox owns a sender, so the channel cannot disconnect. A timeout
        // delivers nothing.
        if let Ok(event) = self.inbox.rx.recv_timeout(timeout) {
            self.inbox.push_back(event);
        }
    }

    /// Waits until one event arrives, then queues it at the back of the
    /// deferred events.
    pub fn wait_blocking(&mut self) {
        // The inbox owns a sender, so `recv` cannot fail while the App lives.
        if let Ok(event) = self.inbox.rx.recv() {
            self.inbox.push_back(event);
        }
    }

    /// Whether events already moved from the mailbox wait for a reader.
    #[must_use]
    pub fn has_deferred_events(&self) -> bool {
        self.inbox.deferred_len() > 0
    }

    /// The OPDS upload's due instant. It counts only while an OPDS client is
    /// committed: with none, a flush puts the body back, so an armed instant
    /// would make the thread loop without a sleep.
    fn opds_upload_deadline(&self) -> Option<Instant> {
        if self.opds_runtime.gate.committed.is_some() {
            self.opds_library.uploads.next_due()
        } else {
            None
        }
    }

    /// The navigation gate's opening instant, until a pass has reported it.
    fn navigation_idle_deadline(&self) -> Option<Instant> {
        (!self.navigation_idle_reported).then(|| self.last_nav_at + NAV_IDLE_DELAY)
    }

    /// The capability refresh instant, while the Emby socket is up.
    fn capability_deadline(&self) -> Option<Instant> {
        self.ws_send_tx
            .as_ref()
            .map(|_| self.last_capabilities + CAPABILITY_REFRESH)
    }

    /// Reports the navigation-idle opening once: the gate's instant has passed
    /// and no pass has reported this opening yet.
    fn open_navigation_idle_gate(&mut self, now: Instant) -> bool {
        if self.navigation_idle_reported || now < self.last_nav_at + NAV_IDLE_DELAY {
            return false;
        }
        self.navigation_idle_reported = true;
        true
    }

    /// Re-states the Emby capabilities once the refresh interval has passed. A
    /// pass with no Emby client still moves the instant forward, so the
    /// deadline does not stay armed.
    fn refresh_capabilities(&mut self, now: Instant) {
        if self.ws_send_tx.is_none()
            || now.saturating_duration_since(self.last_capabilities) < CAPABILITY_REFRESH
        {
            return;
        }
        if let Some(client) = self.emby_snapshot() {
            std::thread::spawn(move || client.register_capabilities());
        }
        self.last_capabilities = now;
    }
}

#[cfg(test)]
mod tests;
