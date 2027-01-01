//! The `App`'s Client-waker and Owner-start handles (design D7 and D9 of
//! `extract-client-core`): the shared wake handle the Client installs, and the
//! Owner program the Client starts.
//!
//! The group is cohesive — one waker value and the place that decides who
//! starts the Owner — so it sits in its own child module of `app_struct` and
//! keeps that file within its line ceiling.

use super::App;
use crate::app::AppEventSender;

impl App {
    /// The shared wake handle this `App` hands to the Client core
    /// (design D7 of `extract-client-core`). The Client core shares it, so the
    /// waker the Client installs is the one this `App` holds.
    #[must_use]
    pub fn client_waker(&self) -> crate::app::ClientWaker {
        self.client_waker.clone()
    }

    /// A clone of the mailbox sender a Client's input queue wakes the core
    /// thread through (design D3 of `event-driven-core-mailbox`). The wake
    /// lands on this `App`'s mailbox, the channel the core thread waits on.
    #[must_use]
    pub fn client_input_sender(&self) -> AppEventSender {
        self.inbox.sender()
    }

    /// The sender a GUI Library fetch worker clones (design D5 of
    /// `decouple-client-core`): the worker sends its result here instead of
    /// the shared library event channel, and the GUI Client's core drains it
    /// in `ClientTickHost::drain_client_events`. A TUI Client never starts one
    /// of these fetches.
    #[must_use]
    pub fn library_fetch_event_sender(
        &self,
    ) -> crate::app::state::library_fetch_events::LibraryFetchEventSender {
        crate::app::state::library_fetch_events::LibraryFetchEventSender::new(
            self.inbox.client_library_fetch_sender(),
        )
    }

    /// Take one queued Client-only fetch result (design D5 of
    /// `decouple-client-core`), for the GUI's `GuiCore::drain_client_event`
    /// and for a test that drains over the `App` it holds.
    pub fn take_one_library_fetch_event(
        &mut self,
    ) -> Option<crate::app::state::library_fetch_events::LibraryFetchEvent> {
        self.inbox.next_client_library_fetch()
    }

    /// Land one Client-only fetch result on this `App`'s channel, as a fetch
    /// worker would (design D5 of `decouple-client-core`): a dependent Client's
    /// test scripts the result instead of starting a worker, so the next tick's
    /// `drain_client_events` takes it from the same channel production fills.
    #[cfg(any(test, feature = "test"))]
    #[doc(hidden)]
    pub fn send_library_fetch_event_for_test(
        &self,
        event: crate::app::state::library_fetch_events::LibraryFetchEvent,
    ) {
        self.library_fetch_event_sender().send(event);
    }

    /// Wait up to `timeout` for one queued Client-only fetch result (task 8.3
    /// of `decouple-client-core`), for a test drain that has no tick to wake
    /// it.
    #[cfg(any(test, feature = "test"))]
    pub fn wait_for_one_library_fetch_event_for_test(
        &mut self,
        timeout: std::time::Duration,
    ) -> Option<crate::app::state::library_fetch_events::LibraryFetchEvent> {
        self.inbox.recv_client_library_fetch_within(timeout)
    }

    /// Record the Owner program this Client starts (design D9 of
    /// `extract-client-core`). The Owner link sets it at attach time; `None`
    /// starts [`crate::app::owner_link::owner_program`]: the `mbv-owner`
    /// program beside the running Client, else `mbv-owner` on `PATH`.
    pub(in crate::app) fn set_owner_exe(&mut self, owner_exe: Option<std::path::PathBuf>) {
        self.owner_exe = owner_exe;
    }

    /// Record the capabilities of this process's Client (design D6a of
    /// `decouple-client-core`). The Owner link sets them at attach time,
    /// before `App` exists, so the core reads them before the first step.
    pub(in crate::app) fn set_client_capabilities(
        &mut self,
        capabilities: crate::app::state::client_capabilities::ClientCapabilities,
    ) {
        self.client_capabilities = capabilities;
    }

    /// Record a Client's capabilities from a dependent crate's tests
    /// (`decouple-client-core` design D6a): the GUI Client's headless tests
    /// drive an `App` without an Owner attach, so they set the set the
    /// attach would record.
    #[cfg(any(test, feature = "test"))]
    #[doc(hidden)]
    pub fn set_client_capabilities_for_test(
        &mut self,
        capabilities: crate::app::state::client_capabilities::ClientCapabilities,
    ) {
        self.client_capabilities = capabilities;
    }

    /// Start this machine's Owner process from the Owner program this Client
    /// starts — [`crate::app::owner_link::owner_program`] unless this `App`
    /// records another — and wait until its control socket accepts
    /// connections. Every App-side Owner start goes through here so a GUI
    /// Client never starts itself as the Owner (design D9 of
    /// `extract-client-core`).
    pub(in crate::app) fn start_local_daemon(
        &self,
    ) -> Result<(), mbv_remote_player::RemotePlayerError> {
        crate::app::owner_link::start_owner(&crate::app::owner_link::OwnerStartOptions {
            owner_exe: self.owner_exe.as_deref(),
            log_level: None,
        })
    }
}
