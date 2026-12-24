//! The Books destination's catalog browse (change `add-opds-ebook-reader`, task
//! 5.2, design D4): the root navigation feed read as browse modes, a mode's
//! feed loaded, a navigation feed drilled into and back out of, an acquisition
//! feed paginated, and inline search run and cleared.
//!
//! Each intent fetches through the runtime's committed `OpdsClient` and hands
//! what the request answered to the applier beside it, so a fetch moved onto a
//! worker later needs no change to what the answer commits. A failed request
//! reports itself and leaves the feed on display, as a failed Refresh must
//! (spec `opds-book-browsing` *Refresh reloads the active OPDS feed in place*).

use crate::app::App;
use crate::app::dispatch::notify::ToastSeverity;
use crate::app::state::opds_browse::{OpdsBrowseState, OpdsFeedCrumb, OpdsRootLoad};
use mbv_opds::{OpdsError, OpdsFeed, OpenSearchTemplate};

impl App {
    /// Load the catalog from the top: fetch `/opds`, take its navigation entries
    /// as the browse modes, select the first, and load that mode's own feed.
    /// The ask is recorded before the fetch and spent by the applier either way,
    /// so the destination's root step fires it once (change
    /// `add-opds-ebook-reader`, review fix).
    pub fn opds_load_catalog(&mut self) {
        let Some(client) = self.opds_runtime.gate.committed.as_ref() else {
            return;
        };
        self.opds_browse.root_load = OpdsRootLoad::InFlight;
        let result = client.fetch_root_feed();
        self.apply_opds_root_feed(result);
    }

    /// Load the catalog from the top again, as the header's Refresh asks
    /// (change `add-opds-ebook-reader`, design D4): the user's own ask forgets
    /// the session's earlier one, so a load that failed or found no browse mode
    /// is tried again.
    pub fn opds_refresh_catalog(&mut self) {
        self.reopen_opds_catalog();
        self.opds_load_catalog();
    }

    /// Forget that the session asked for its root feed, so the next load pass
    /// asks again (change `add-opds-ebook-reader`, review fix): a load that
    /// failed, and a root feed that named no browse mode, spend the ask, and
    /// only a user's own ask or a fresh connection restores it.
    pub(in crate::app) fn reopen_opds_catalog(&mut self) {
        self.opds_browse.root_load = OpdsRootLoad::NotAttempted;
    }

    /// Select the browse mode at `index`: clear the breadcrumb trail, because a
    /// mode is a root of its own, and load the entry's feed.
    pub fn opds_select_mode(&mut self, index: usize) {
        let Some(entry) = self.opds_browse.root_entries.get(index) else {
            return;
        };
        let crumb = OpdsFeedCrumb::new(entry.title.clone(), entry.href.clone());
        self.opds_browse.active_mode_idx = index;
        self.opds_browse.breadcrumb.clear();
        self.opds_browse.search_query = None;
        self.load_opds_feed(None, crumb);
    }

    /// Drill into the navigation entry at `index` of the displayed feed: the
    /// feed on display joins the breadcrumb trail and the entry's feed replaces
    /// it.
    pub fn opds_navigate_into(&mut self, index: usize) {
        let Some(entry) = self
            .opds_browse
            .current_feed
            .as_ref()
            .and_then(|feed| feed.nav_entries.get(index))
        else {
            return;
        };
        let child = OpdsFeedCrumb::new(entry.title.clone(), entry.href.clone());
        let parent = self.opds_browse.current.clone();
        self.load_opds_feed(parent, child);
    }

    /// Pop the breadcrumb trail and restore the feed before the drill-down. The
    /// popped crumb is gone even when its feed cannot be reloaded: the feed on
    /// display stays, so a Back on an unreachable server blanks nothing.
    pub fn opds_navigate_back(&mut self) {
        let Some(parent) = self.opds_browse.breadcrumb.pop() else {
            return;
        };
        self.opds_browse.search_query = None;
        self.load_opds_feed(None, parent);
    }

    /// Load the next page of the displayed feed, when it reported a
    /// `rel="next"` link, and append what it answered.
    pub fn opds_load_next_page(&mut self) {
        let Some(next) = self
            .opds_browse
            .current_feed
            .as_ref()
            .and_then(|feed| feed.next_href.clone())
        else {
            return;
        };
        let Some(client) = self.opds_runtime.gate.committed.as_ref() else {
            return;
        };
        let result = client.fetch_feed(&next);
        self.apply_opds_next_page(result);
    }

    /// Search the catalog for `query`: the search endpoint the root feed
    /// advertises answers, and the answer replaces the feed on display while the
    /// browse trail behind it stays.
    pub fn opds_search(&mut self, query: &str) {
        let query = query.trim();
        if query.is_empty() {
            return;
        }
        let Some(template) = self.opds_search_template() else {
            return;
        };
        let Some(client) = self.opds_runtime.gate.committed.as_ref() else {
            return;
        };
        let result = client.search(&template, query);
        self.apply_opds_search(query.to_owned(), result);
    }

    /// Dismiss inline search: the browse trail's feed is loaded again, so the
    /// mode or the drilled-down feed the search replaced comes back.
    pub fn opds_clear_search(&mut self) {
        if self.opds_browse.search_query.take().is_none() {
            return;
        }
        let Some(crumb) = self.opds_browse.current.clone() else {
            self.opds_browse.current_feed = None;
            return;
        };
        self.load_opds_feed(None, crumb);
    }

    /// The session's search URI template, resolved from the root feed's
    /// `rel="search"` link: a template is taken as it is, and an `OpenSearch`
    /// description is fetched once and cached for the session.
    fn opds_search_template(&mut self) -> Option<String> {
        if let Some(template) = self.opds_browse.search_template.clone() {
            return Some(template);
        }
        let link = self.opds_browse.search_link.clone()?;
        if OpdsBrowseState::is_search_template(&link) {
            self.opds_browse.search_template = Some(link.clone());
            return Some(link);
        }
        let result = {
            let client = self.opds_runtime.gate.committed.as_ref()?;
            client.fetch_search_template(&link)
        };
        self.apply_opds_search_template(result)
    }

    /// Fetch `crumb`'s feed and apply it, pushing `parent` onto the breadcrumb
    /// trail first when the load drilled into a child feed.
    fn load_opds_feed(&mut self, parent: Option<OpdsFeedCrumb>, crumb: OpdsFeedCrumb) {
        let Some(client) = self.opds_runtime.gate.committed.as_ref() else {
            return;
        };
        let result = client.fetch_feed(&crumb.href);
        self.apply_opds_feed(parent, crumb, result);
    }

    /// Apply the root feed a load answered: its navigation entries become the
    /// modes, the browse trail starts over, and the first mode's feed is
    /// requested. A search template resolved from a different link does not
    /// survive, because it names an endpoint the new root did not advertise.
    /// The session's ask is spent whatever the answer was (change
    /// `add-opds-ebook-reader`, review fix): a feed that failed, and one that
    /// named no browse mode, leave the root list empty, so a repaint must not
    /// fetch it again.
    pub(in crate::app) fn apply_opds_root_feed(&mut self, result: Result<OpdsFeed, OpdsError>) {
        self.opds_browse.root_load = OpdsRootLoad::Attempted;
        let feed = match result {
            Ok(feed) => feed,
            Err(error) => return self.report_opds_browse_failure(&error),
        };
        if self.opds_browse.search_link.as_deref() != feed.search_href.as_deref() {
            self.opds_browse.search_template = None;
        }
        self.opds_browse.search_link = feed.search_href;
        self.opds_browse.root_entries = feed.nav_entries;
        self.opds_browse.active_mode_idx = 0;
        self.opds_browse.breadcrumb.clear();
        self.opds_browse.current = None;
        self.opds_browse.current_feed = None;
        self.opds_browse.selected = None;
        self.opds_browse.search_query = None;
        self.opds_select_mode(0);
    }

    /// Apply the feed one request answered for `crumb`, pushing `parent` onto
    /// the breadcrumb trail first when the load drilled into a child feed. A
    /// failed request keeps the feed on display and reports the failure.
    pub(in crate::app) fn apply_opds_feed(
        &mut self,
        parent: Option<OpdsFeedCrumb>,
        crumb: OpdsFeedCrumb,
        result: Result<OpdsFeed, OpdsError>,
    ) {
        match result {
            Ok(feed) => {
                if let Some(parent) = parent {
                    self.opds_browse.breadcrumb.push(parent);
                }
                self.opds_browse.search_query = None;
                self.opds_browse.current = Some(crumb);
                self.opds_browse.current_feed = Some(feed);
                self.opds_browse.selected = None;
            }
            Err(error) => self.report_opds_browse_failure(&error),
        }
    }

    /// Append the page one request answered to the feed on display: every book
    /// and navigation entry the feed does not hold yet, in the page's order, and
    /// the page's own `rel="next"` link, which `None` ends the pagination with.
    pub(in crate::app) fn apply_opds_next_page(&mut self, result: Result<OpdsFeed, OpdsError>) {
        let page = match result {
            Ok(page) => page,
            Err(error) => return self.report_opds_browse_failure(&error),
        };
        let Some(feed) = self.opds_browse.current_feed.as_mut() else {
            return;
        };
        for book in page.books {
            if !feed.books.iter().any(|held| held.id == book.id) {
                feed.books.push(book);
            }
        }
        for entry in page.nav_entries {
            if !feed.nav_entries.iter().any(|held| held.id == entry.id) {
                feed.nav_entries.push(entry);
            }
        }
        feed.next_href = page.next_href;
    }

    /// Apply the search feed one request answered: the query names the feed on
    /// display until the search is cleared. A failed search keeps the feed on
    /// display and the session browsing.
    pub(in crate::app) fn apply_opds_search(
        &mut self,
        query: String,
        result: Result<OpdsFeed, OpdsError>,
    ) {
        match result {
            Ok(feed) => {
                self.opds_browse.search_query = Some(query);
                self.opds_browse.current_feed = Some(feed);
                self.opds_browse.selected = None;
            }
            Err(error) => self.report_opds_browse_failure(&error),
        }
    }

    /// Cache the search template one `OpenSearch` description advertised. A
    /// description that cannot be read is reported and caches nothing, so the
    /// next search asks for it again.
    fn apply_opds_search_template(
        &mut self,
        result: Result<OpenSearchTemplate, OpdsError>,
    ) -> Option<String> {
        match result {
            Ok(template) => {
                self.opds_browse.search_template = Some(template.url_template.clone());
                Some(template.url_template)
            }
            Err(error) => {
                self.report_opds_browse_failure(&error);
                None
            }
        }
    }

    /// Report a catalog request that failed. The feed on display stays, so a
    /// refresh or a page that cannot be fetched blanks nothing (spec
    /// `opds-book-browsing` *Refresh reloads the active OPDS feed in place*).
    fn report_opds_browse_failure(&mut self, error: &OpdsError) {
        self.flash(
            format!("Could not load the OPDS catalog: {error}"),
            ToastSeverity::Warning,
        );
    }
}
