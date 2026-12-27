//! The OPDS Service's test seeds and its worker seam (change
//! `add-opds-ebook-reader`, design D3, D4): the Service state, the Ready catalog
//! a Client's test browses over a mock transport, the catalog the tree groups,
//! and the seam that answers a worker job at once instead of on a thread (review
//! fix for PR #1166, finding 5). They sit in their own child module so `home`
//! keeps within its line ceiling.

use super::super::App;

impl App {
    /// Hold `state` as the OPDS Service's state, as a startup or a setup
    /// attempt leaves it.
    #[cfg(any(test, feature = "test"))]
    pub fn seed_opds_service_state_for_test(
        &mut self,
        state: mbv_core::service_runtime::ServiceState,
    ) {
        self.opds_runtime.gate.state = state;
    }

    /// Install a Ready OPDS Service over `client`, as a startup that validated
    /// its setup leaves it: a Client's test drives the Books destination's
    /// catalog with no request leaving the process, over the mock transport the
    /// caller built the client with (change `add-opds-ebook-reader`, review fix).
    #[cfg(any(test, feature = "test"))]
    pub fn install_opds_catalog_for_test(&mut self, client: mbv_opds::OpdsClient) {
        self.opds_runtime.gate.state = mbv_core::service_runtime::ServiceState::Ready;
        self.opds_runtime.gate.committed = Some(client);
    }

    /// Seed the Books destination's catalog with `books`, as a walk that landed
    /// them leaves it: the tree groups the whole list, and a row press picks one
    /// by the id it carries.
    #[cfg(any(test, feature = "test"))]
    pub fn seed_opds_catalog_for_test(&mut self, books: Vec<mbv_opds::OpdsBook>) {
        self.opds_catalog.asked = true;
        self.opds_catalog.books = books;
        self.opds_catalog.staged = None;
        self.opds_catalog.next_href = None;
        self.opds_catalog.walk = crate::app::state::opds_catalog::OpdsWalk::Idle;
    }

    /// Leave the catalog's walk one page out, as a load or a Refresh leaves it
    /// before its answer lands (change `add-opds-ebook-reader`, review fix for
    /// PR #1166, finding 3): the books that landed keep serving the tree.
    #[cfg(any(test, feature = "test"))]
    pub fn seed_opds_walk_page_out_for_test(&mut self, refreshing: bool) {
        self.opds_catalog.walk = crate::app::state::opds_catalog::OpdsWalk::Loading { refreshing };
    }

    /// Answer every OPDS worker job here, at once, instead of on a thread
    /// (change `add-opds-ebook-reader`, review fix for PR #1166, finding 5):
    /// [`crate::app::dispatch::opds::worker::run_opds_job`] is the whole of a
    /// worker, so a job runs the production body and its one completion rides
    /// the lib channel for the Client's next drain. A test that asserts at once
    /// installs this and drains, so no test starts a thread or waits for one.
    #[cfg(any(test, feature = "test"))]
    pub fn answer_opds_requests_inline_for_test(&mut self) {
        self.opds_runtime.worker = Box::new(|job, tx| {
            let completion = crate::app::dispatch::opds::worker::run_opds_job(&job);
            let _ = tx.send(crate::app::LibEvent::Opds(Box::new(completion)));
        });
    }
}
