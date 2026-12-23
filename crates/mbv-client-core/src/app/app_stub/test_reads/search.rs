//! Global Search's test seam (add-gui-library-panel row 12.1, widened by
//! `expand-global-search-services` task 3.2): one Service's answer to one
//! query, pushed onto the App's own unrelayed test channel, so a Client's test
//! owns every result its assertions see and no worker thread or network runs
//! behind it.
//!
//! Production spawns one worker per searchable Service, so a test that needs
//! a landed answer without waiting on a thread pushes it here. The App-side
//! drain (`App::drain_gui_search_results`, `mbv-gui`) is the code that applies
//! it, exactly as the GUI tick host runs it. The seam writes the direct pair,
//! not the production one: `App::try_recv_search_result` reads the production
//! channel through a waking relay thread, so only the direct pair makes a
//! send-then-drain assertion hold on the sending thread.

use super::super::App;
use mbv_ui_model::search_sidebar::{GlobalSearchHit, GlobalSearchResponse, SearchService};

impl App {
    /// Push one Service's answer onto the App's unrelayed test channel as the
    /// worker for `query_id` sends it, so the very next drain on this thread
    /// reads it. The drain fences it on the store's live `query_id`, which is
    /// the guard under test in the stale-response case.
    #[cfg(any(test, feature = "test"))]
    pub fn send_gui_search_response_for_test(&self, response: GlobalSearchResponse) {
        let _ = self.channels.search_test_tx.send(response);
    }

    /// Push one Service's hits onto the App's unrelayed test channel, as the
    /// worker spawned for `query_id` reports them.
    #[cfg(any(test, feature = "test"))]
    pub fn send_gui_search_result_for_test(
        &self,
        query_id: u64,
        service: SearchService,
        hits: Vec<GlobalSearchHit>,
    ) {
        self.send_gui_search_response_for_test(GlobalSearchResponse {
            query_id,
            service,
            result: Ok(hits),
        });
    }

    /// Push one Service's failure onto the App's unrelayed test channel, so a
    /// test owns the error the store records without a request behind it.
    #[cfg(any(test, feature = "test"))]
    pub fn send_gui_search_failure_for_test(
        &self,
        query_id: u64,
        service: SearchService,
        error: String,
    ) {
        self.send_gui_search_response_for_test(GlobalSearchResponse {
            query_id,
            service,
            result: Err(error),
        });
    }
}
