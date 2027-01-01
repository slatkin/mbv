//! The phase methods of one App step (design D5 of `event-driven-core-mailbox`).
//!
//! A step reads the mailbox in a fixed order: it moves the ready events to
//! `deferred`, runs the Owner phase, runs the worker phase, and then acts on
//! the facts the [`EventReport`] holds. Each phase reads through the existing
//! take-by-kind drains, so the events of one kind keep their order.
//!
//! When a step ends, `deferred` holds no event that the next step cannot read.
//! The only exception is a second active-link Player event, which the next
//! step handles. The loop relies on this: a deferred event means "do not sleep".

use crate::app::client_drains::ClientLifecycle;
use crate::app::dispatch::library::stores::ClientLibraryStores;
use crate::app::inbox::LinkId;
use crate::app::{App, HomeEventDrain, PlayerEventDrain};
use mbv_ui_model::feeds_manage::FeedAddDrain;

/// Where a landed event came from (design D5). A step records the origin of
/// each event it reads; the GUI Client maps each origin to the sections it
/// marks (design D6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventOrigin {
    StartupWorkers,
    AudiobookshelfSetup,
    HomeLink,
    OwnerEvent,
    OwnerStatus,
    QueueTransfer,
    NotifActions,
    Library,
    ClientLibraryFetch,
    Search,
    Sessions,
    Cast,
    FeedTab,
    FeedAdd,
    CardImages,
    EmbySocket,
    AudiobookshelfSocket,
    Snapcast,
}

/// What one step's phases read. It holds the origins that landed, and the
/// facts the caller acts on after the phases.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct EventReport {
    origins: Vec<EventOrigin>,
    started_emby: bool,
    restart: bool,
    lifecycle: Vec<ClientLifecycle>,
}

impl EventReport {
    /// Records that an event of `origin` landed. A repeat adds nothing.
    pub fn record(&mut self, origin: EventOrigin) {
        if !self.contains(origin) {
            self.origins.push(origin);
        }
    }

    /// Whether an event of `origin` landed in this step.
    #[must_use]
    pub fn contains(&self, origin: EventOrigin) -> bool {
        self.origins.contains(&origin)
    }

    /// The origins that landed in this step, in the order they were recorded.
    #[must_use]
    pub fn origins(&self) -> &[EventOrigin] {
        &self.origins
    }

    /// Whether no event landed in this step.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.origins.is_empty()
    }

    /// Whether a successful Emby startup landed, so the GUI starts its
    /// playback-target discovery.
    #[must_use]
    pub fn emby_started(&self) -> bool {
        self.started_emby
    }

    /// Whether playback asked the loop to restart this step. The caller then
    /// skips the worker phase.
    #[must_use]
    pub fn restart_requested(&self) -> bool {
        self.restart
    }

    /// The Client-owned lifecycle events that landed, in arrival order.
    #[must_use]
    pub fn lifecycle_events(&self) -> &[ClientLifecycle] {
        &self.lifecycle
    }
}

impl App {
    /// Moves every ready event from the mailbox to the back of `deferred`, in
    /// arrival order, and drops each client-input wake (`ClientInput`): the
    /// input phase reads the Client queue in full. The phases read from
    /// `deferred`.
    pub fn collect_ready_events(&mut self) {
        self.inbox.collect_step_ready();
    }

    /// The Owner phase. It runs the `ServiceSetup` work (the startup workers and
    /// the Audiobookshelf setup), then every ready event of the suspended home
    /// link, then one event of the active link. Last, it discards the Owner
    /// events that no read delivers and reports the active link's status.
    pub fn run_owner_phase(&mut self, report: &mut EventReport) {
        let startup = self.drain_startup_workers();
        if startup.events {
            report.record(EventOrigin::StartupWorkers);
        }
        report.started_emby |= startup.emby_started;
        if self.drain_audiobookshelf_events() {
            report.record(EventOrigin::AudiobookshelfSetup);
        }
        self.run_home_link_events(report);
        self.run_active_link_event(report);
        if self.sweep_owner_deferred() {
            report.record(EventOrigin::OwnerStatus);
        }
    }

    /// Discards the deferred Owner events that no read delivers: each
    /// `StatusUpdated`, and the events of a link outside the kept set. Returns
    /// whether the active link's status landed. The Owner phase records that
    /// fact; the old loop ignores it, because it reads the status each tick.
    pub(in crate::app) fn sweep_owner_deferred(&mut self) -> bool {
        let kept = self.owner_phase_links();
        self.inbox.sweep_owner_events(self.player_link, &kept)
    }

    /// The links whose Owner events the owner phase keeps: the active link and
    /// the suspended home link. An open transfer probe link is not kept: no
    /// phase reads its events, so they would keep the loop awake.
    fn owner_phase_links(&self) -> Vec<LinkId> {
        let mut kept = vec![self.player_link];
        kept.extend(self.suspended_local.as_ref().map(|home| home.player_link));
        kept
    }

    /// Reads every pending event of the suspended home link. Each one records
    /// the home link's origin, and a Client-owned lifecycle event goes to the
    /// report.
    fn run_home_link_events(&mut self, report: &mut EventReport) {
        loop {
            match self.drain_home_event() {
                HomeEventDrain::Empty => break,
                HomeEventDrain::Consumed => report.record(EventOrigin::HomeLink),
                HomeEventDrain::Client(lifecycle) => {
                    report.record(EventOrigin::HomeLink);
                    report.lifecycle.push(lifecycle);
                }
            }
        }
    }

    /// Reads one event of the active link. A second one stays deferred for the
    /// next step.
    fn run_active_link_event(&mut self, report: &mut EventReport) {
        match self.drain_player_event() {
            PlayerEventDrain::Empty => {}
            PlayerEventDrain::Handled { restart } => {
                report.record(EventOrigin::OwnerEvent);
                report.restart |= restart;
            }
            PlayerEventDrain::Client(lifecycle) => {
                report.record(EventOrigin::OwnerEvent);
                report.lifecycle.push(lifecycle);
            }
        }
    }

    /// The worker phase, in the order of design D5: the queue-transfer
    /// settlement, the notification actions, the library events (through
    /// `stores`), the session and cast events, the pending playback-target
    /// refresh, the feed results, the card images, the image fetches, the Emby
    /// and Audiobookshelf socket events, and the Snapcast events.
    ///
    /// The Client-library fetch and search results are not read here: a Client
    /// reads them from the mailbox after this phase.
    pub fn run_worker_phase(
        &mut self,
        stores: &mut dyn ClientLibraryStores,
        report: &mut EventReport,
    ) {
        if self.settle_pending_queue_transfer() {
            report.record(EventOrigin::QueueTransfer);
        }
        if self.drain_notif_actions() {
            report.record(EventOrigin::NotifActions);
        }
        while self.drain_lib_event_with_stores(Some(&mut *stores)) {
            report.record(EventOrigin::Library);
        }
        if self.drain_session_events() {
            report.record(EventOrigin::Sessions);
        }
        if self.drain_cast_events() {
            report.record(EventOrigin::Cast);
        }
        self.start_pending_playback_target_refresh();
        if self.drain_feed_tab_results() {
            report.record(EventOrigin::FeedTab);
        }
        if !matches!(self.drain_feed_add_results(), FeedAddDrain::Idle) {
            report.record(EventOrigin::FeedAdd);
        }
        if self.drain_card_image_completions().drained {
            report.record(EventOrigin::CardImages);
        }
        self.drain_image_fetches();
        while self.drain_ws_event() {
            report.record(EventOrigin::EmbySocket);
        }
        while self.drain_audiobookshelf_socket_event() {
            report.record(EventOrigin::AudiobookshelfSocket);
        }
        if self.drain_snapcast_events() {
            report.record(EventOrigin::Snapcast);
        }
    }

    /// The last act of a step: it mirrors the player's volume into the UI when
    /// an Owner event or status landed, or when the input phase ran.
    pub fn finish_step(&mut self, report: &EventReport, input_ran: bool) {
        if input_ran
            || report.contains(EventOrigin::OwnerEvent)
            || report.contains(EventOrigin::OwnerStatus)
        {
            self.sync_volume_from_player();
        }
    }
}

#[cfg(test)]
mod tests;
