//! The Books destination's OPDS browse session (change `add-opds-ebook-reader`,
//! task 5.2, design D4): the browse modes the root navigation feed supplies, the
//! trail of feeds a drilled-down browse walked, the feed on display, and the
//! inline search the session runs.
//!
//! The session owns no client and no channel: the fetches that fill it go
//! through the runtime's committed `OpdsClient`, and
//! [`crate::app::dispatch::opds::browse`] holds the intents and appliers that
//! move it.

use mbv_opds::{OpdsFeed, OpdsNavEntry};

/// The query parameter an OPDS search URI template carries.
pub(in crate::app) const OPDS_SEARCH_TERMS: &str = "{searchTerms}";

/// One feed of the browse session: the title it is displayed under and the URL
/// it is fetched from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::app) struct OpdsFeedCrumb {
    /// The title the feed shows: a root entry's title, a navigation entry's
    /// title, or the search query.
    pub(in crate::app) title: String,
    /// The absolute URL the feed is fetched from.
    pub(in crate::app) href: String,
}

impl OpdsFeedCrumb {
    /// The crumb naming the feed at `href`, displayed as `title`.
    #[must_use]
    pub(in crate::app) fn new(title: String, href: String) -> Self {
        Self { title, href }
    }
}

/// How far the session's one root catalog fetch got (change
/// `add-opds-ebook-reader`, review fix): the fact that makes the Books root
/// load `NotAttempted` once per session. A fetch that failed, and a root feed
/// that named no browse mode, leave `root_entries` empty while the Service
/// stays Ready, so without the fact every repaint would fire the blocking
/// `/opds` request again — as the Audiobookshelf catalog's failed mark keeps a
/// failed chain from retrying every frame.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(in crate::app) enum OpdsRootLoad {
    /// No root load has been asked for yet: the session's root step may start
    /// one.
    #[default]
    NotAttempted,
    /// A root load is out: the root step waits for it.
    InFlight,
    /// A root load was asked for and answered, whether it succeeded or failed.
    Attempted,
}

/// One OPDS browse session.
#[derive(Debug, Clone, Default)]
pub(in crate::app) struct OpdsBrowseState {
    /// How far the one root catalog fetch got. A user's own ask — the header's
    /// Refresh, a new Service, or a reconnected one — returns it to
    /// [`OpdsRootLoad::NotAttempted`], so a later root step loads again.
    pub(in crate::app) root_load: OpdsRootLoad,
    /// The root navigation entries of `/opds`, one browse mode each.
    pub(in crate::app) root_entries: Vec<OpdsNavEntry>,
    /// The selected browse mode, as an index into `root_entries`.
    pub(in crate::app) active_mode_idx: usize,
    /// The feeds the browse drilled through, outermost first: the crumb a
    /// Back control restores is the last one.
    pub(in crate::app) breadcrumb: Vec<OpdsFeedCrumb>,
    /// The feed on display.
    pub(in crate::app) current_feed: Option<OpdsFeed>,
    /// The book the destination picked, by its stable entry id: the row the
    /// Book Hero paints. `None` while no row is picked, and cleared whenever
    /// another feed takes the display.
    pub(in crate::app) selected: Option<String>,
    /// The displayed feed's own identity, which a drill-down pushes onto
    /// `breadcrumb` before the child replaces it. It stays put while a search
    /// answers into `current_feed`, so clearing the search restores the feed
    /// the session was browsing.
    pub(in crate::app) current: Option<OpdsFeedCrumb>,
    /// The `rel="search"` link the root feed advertised: a URI template, or
    /// the URL of an `OpenSearch` description.
    pub(in crate::app) search_link: Option<String>,
    /// The search URI template resolved from `search_link`, cached until the
    /// root feed advertises a different link.
    pub(in crate::app) search_template: Option<String>,
    /// The query the displayed feed answers, or `None` while browsing.
    pub(in crate::app) search_query: Option<String>,
}

impl OpdsBrowseState {
    /// Whether `link` is a search URI template rather than an `OpenSearch`
    /// description to fetch.
    #[must_use]
    pub(in crate::app) fn is_search_template(link: &str) -> bool {
        link.contains(OPDS_SEARCH_TERMS)
    }
}

impl crate::app::App {
    /// Whether the Books destination may still start its root catalog load
    /// (change `add-opds-ebook-reader`, review fix): true only until the session
    /// asked for `/opds` once. A failed fetch, and a root feed that names no
    /// browse mode, leave the ask spent, so a repaint retries neither; the
    /// header's Refresh and a new or reconnected Service spend nothing, so a
    /// later root step loads the catalog again.
    #[must_use]
    pub fn opds_catalog_load_needed(&self) -> bool {
        self.opds_browse.root_load == OpdsRootLoad::NotAttempted
    }

    /// The query the displayed feed answers, or `None` while the browse sits on
    /// a feed of its own (change `add-opds-ebook-reader`, design D4): the Books
    /// destination's search field shows it, and a list the catalog answered
    /// paints every row it sent.
    #[must_use]
    pub fn opds_browse_search_query(&self) -> Option<&str> {
        self.opds_browse.search_query.as_deref()
    }

    /// Whether the catalog advertised a search endpoint (change
    /// `add-opds-ebook-reader`, design D4): the root feed's `rel="search"` link,
    /// or the template an `OpenSearch` description answered. A catalog that
    /// searches paints its field; one that cannot paints none.
    #[must_use]
    pub fn opds_browse_can_search(&self) -> bool {
        self.opds_browse.search_link.is_some() || self.opds_browse.search_template.is_some()
    }
}
