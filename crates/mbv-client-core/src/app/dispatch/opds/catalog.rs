//! The Books destination's catalog load (change `add-opds-ebook-reader`, design
//! D4): the entry ask that resolves the feed holding the whole catalog, and the
//! page-by-page walk that follows it, so the tree can group the whole catalog by
//! letter, author, and title.
//!
//! Every request runs on a worker (change `add-opds-ebook-reader`, review fix
//! for PR #1166, finding 5): the intent hands one job to
//! [`crate::app::dispatch::opds::worker`] and returns, so a catalog that is slow
//! or unreachable blocks no player, queue, or pointer command. The completion
//! lands on the Client's tick, fenced by the Service setup generation and by the
//! request serial the catalog holds, and a page appends what it answered without
//! moving a group, a row, or the pick the user made.
//!
//! Two rules hold every completion, and each lives in one place.
//! [`App::retire_opds_request`] retires the mark of every completion, refused or
//! not (review fix for PR #1166, finding 4), so a Service that was set up again,
//! disabled, replaced, or removed while a page was out never leaves a spinner
//! or an opening book behind. And the walk's own state
//! ([`OpdsCatalogState`]) owns the loop guards: a book id the walk already
//! landed lands no second row, and a page whose `rel="next"` link the walk
//! already asked fails the walk, so a feed that never ends publishes no partial
//! catalog of its own (review fix for PR #1166, finding 2).

use crate::app::App;
use crate::app::dispatch::notify::ToastSeverity;
use crate::app::dispatch::opds::worker::{
    OpdsCatalogStart, OpdsCompletion, OpdsJob, OpdsReply, OpdsRequest,
};
use crate::app::state::opds_catalog::{NextStep, OpdsWalk};
use mbv_opds::OpdsError;

impl App {
    /// Load the whole catalog from the top: one job resolves the feed that
    /// holds it and answers that feed's first page. The ask is recorded before
    /// the request, so the destination's root step fires it once whether the
    /// fetch answers, fails, or finds no book feed.
    pub fn opds_load_catalog(&mut self) {
        if self.opds_runtime.gate.committed.is_none() {
            return;
        }
        self.opds_catalog.asked = true;
        self.start_opds_catalog(false);
    }

    /// Reload the whole catalog in place, as the header's Refresh asks (spec
    /// `opds-book-browsing` *Refresh reloads the whole OPDS catalog in place*,
    /// design D4): the published list keeps serving the tree while the reloaded
    /// pages collect beside it, and the walk publishes them whole when it ends,
    /// so the groups and the pick the user made do not move and the books the
    /// server no longer holds go.
    pub fn opds_refresh_catalog(&mut self) {
        self.opds_catalog.asked = false;
        self.start_opds_catalog(true);
    }

    /// Forget that the session asked for its catalog, so the next load pass asks
    /// again (change `add-opds-ebook-reader`, review fix): a load that failed
    /// spends the ask, and only a user's own ask or a fresh connection restores
    /// it.
    pub(in crate::app) fn reopen_opds_catalog(&mut self) {
        self.opds_catalog.asked = false;
    }

    /// Ask a worker for the feed that holds the whole catalog.
    fn start_opds_catalog(&mut self, refreshing: bool) {
        self.opds_catalog.walk = OpdsWalk::Loading { refreshing };
        self.start_opds_request(OpdsRequest::Catalog);
    }

    /// Ask a worker for one page of the walk, after the loop guards cleared it.
    fn start_opds_page(&mut self, url: String) {
        let refreshing = self.opds_catalog.walk.refreshing();
        self.opds_catalog.walk = OpdsWalk::Loading { refreshing };
        self.start_opds_request(OpdsRequest::Page { url });
    }

    /// Hand one catalog request to a worker, with the serial the catalog holds
    /// in flight. A newer request replaces the mark, so an answer for a request
    /// the user has already left commits nothing.
    fn start_opds_request(&mut self, asked: OpdsRequest) {
        let Some(client) = self.opds_runtime.gate.committed.clone() else {
            self.opds_catalog.walk = OpdsWalk::Idle;
            return;
        };
        self.opds_catalog.next_request += 1;
        let request = self.opds_catalog.next_request;
        self.opds_catalog.in_flight = Some(request);
        (self.opds_runtime.worker)(
            OpdsJob {
                generation: self.opds_runtime.generation(),
                request,
                asked,
                client: Some(client),
            },
            self.channels.lib_tx.clone(),
        );
    }

    /// Apply one catalog completion (change `add-opds-ebook-reader`, review fix
    /// for PR #1166, finding 5). The mark its request holds retires first,
    /// whatever happens next (finding 4): a completion a superseded Service
    /// generation, a newer request, or a scan of another book outlived therefore
    /// leaves no spinner and no opening book behind. What is left then commits
    /// only when the generation and the request serial still name it, so a late
    /// answer never overwrites what the session shows now.
    pub(in crate::app) fn apply_opds_completion(&mut self, completion: OpdsCompletion) {
        let OpdsCompletion {
            generation,
            request,
            reply,
        } = completion;
        let current =
            self.opds_runtime.accepts(generation) && self.opds_request_is_current(request, &reply);
        self.retire_opds_request(request, &reply, current);
        if !current {
            tracing::debug!(
                name: "opds.request.stale_completion_ignored",
                target: "opds",
                request,
                "ignored an OPDS completion a newer request or Service generation replaced"
            );
            return;
        }
        match reply {
            OpdsReply::Catalog(start) => self.apply_opds_catalog_start(start),
            OpdsReply::Page(page) => self.apply_opds_page(page),
            OpdsReply::Read(book) => self.apply_opds_read(book),
            OpdsReply::Reconcile(answered) => self.apply_opds_reconcile(answered),
        }
    }

    /// Whether one completion still names the request the catalog holds: the
    /// mark the completion's own reply belongs to.
    fn opds_request_is_current(&self, request: u64, reply: &OpdsReply) -> bool {
        match reply {
            OpdsReply::Read(_) => self
                .opds_library
                .opening
                .as_ref()
                .is_some_and(|opening| opening.request == request),
            OpdsReply::Reconcile(_) => self
                .opds_library
                .reconciling
                .as_ref()
                .is_some_and(|reconciling| reconciling.request == request),
            OpdsReply::Catalog(_) | OpdsReply::Page(_) => {
                self.opds_catalog.in_flight == Some(request)
            }
        }
    }

    /// Retire the in-flight mark one completion answered, so the next request of
    /// its slot may start (change `add-opds-ebook-reader`, review fix for PR
    /// #1166, finding 4). It runs for every completion, refused or not, and it
    /// retires only a mark that still names this request: a second press on
    /// another book keeps its own. A catalog completion the session no longer
    /// owns ends the walk with the mark it retires, so the loading presentation
    /// outlives neither a disabled Service nor a failed re-setup; a current one
    /// leaves the walk to the applier its answer starts.
    fn retire_opds_request(&mut self, request: u64, reply: &OpdsReply, current: bool) {
        match reply {
            OpdsReply::Read(_) => {
                if self
                    .opds_library
                    .opening
                    .as_ref()
                    .is_some_and(|opening| opening.request == request)
                {
                    self.opds_library.opening = None;
                }
            }
            OpdsReply::Reconcile(_) => {
                if self
                    .opds_library
                    .reconciling
                    .as_ref()
                    .is_some_and(|reconciling| reconciling.request == request)
                {
                    self.opds_library.reconciling = None;
                }
            }
            OpdsReply::Catalog(_) | OpdsReply::Page(_) => {
                if self.opds_catalog.in_flight == Some(request) {
                    self.opds_catalog.in_flight = None;
                    if !current {
                        self.opds_catalog.retire();
                    }
                }
            }
        }
    }

    /// Apply the entry answer: the feed that holds the whole catalog starts the
    /// walk, and its first page lands with it, so a one-page catalog publishes
    /// no second request.
    pub(in crate::app) fn apply_opds_catalog_start(
        &mut self,
        start: Result<OpdsCatalogStart, OpdsError>,
    ) {
        let start = match start {
            Ok(start) => start,
            Err(error) => {
                self.opds_catalog.fail();
                return self.report_opds_catalog_failure(&error);
            }
        };
        let OpdsCatalogStart { url, feed } = start;
        self.opds_catalog.begin(&url);
        self.opds_catalog.land(feed.books, feed.next_href);
        self.continue_opds_walk();
    }

    /// Apply one page of the walk: its books land in the list the walk
    /// publishes into, and its own `rel="next"` link names the page after it. A
    /// page that failed keeps every row that landed and ends the walk, so the
    /// failure never blanks the tree.
    pub(in crate::app) fn apply_opds_page(&mut self, page: Result<mbv_opds::OpdsFeed, OpdsError>) {
        match page {
            Ok(page) => {
                self.opds_catalog.land(page.books, page.next_href);
                self.continue_opds_walk();
            }
            Err(error) => {
                self.opds_catalog.fail();
                self.report_opds_catalog_failure(&error);
            }
        }
    }

    /// Ask the page after the one that landed, or end the walk: no page remains
    /// when the walk completes, and a next link that names a page the walk
    /// already asked ends it as a failure, so a feed that never ends never
    /// publishes its partial pages over the catalog a Refresh still serves
    /// (review fix for PR #1166, finding 2).
    fn continue_opds_walk(&mut self) {
        match self.opds_catalog.next_page() {
            NextStep::Ask(url) => self.start_opds_page(url),
            NextStep::End => self.opds_catalog.finish(),
            NextStep::Looped(url) => {
                self.opds_catalog.fail();
                self.report_opds_catalog_failure(format!("the feed's next link repeats {url}"));
            }
        }
    }

    /// Report a catalog request, or the loop guard, that failed. The rows that
    /// landed stay, so a page that cannot be fetched blanks nothing; the list's
    /// own failure notice paints while the catalog holds no book at all.
    fn report_opds_catalog_failure(&mut self, reason: impl std::fmt::Display) {
        tracing::warn!(
            name: "opds.catalog.load_failed",
            target: "opds",
            error = %reason,
            "OPDS catalog load failed"
        );
        self.flash(
            format!("Could not load the OPDS catalog: {reason}"),
            ToastSeverity::Warning,
        );
    }
}
