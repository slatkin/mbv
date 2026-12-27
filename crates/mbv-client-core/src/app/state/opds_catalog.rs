//! The Books destination's catalog (change `add-opds-ebook-reader`, design D4):
//! the whole book catalog the tree groups into letter bands, authors, and books,
//! the walk that fills it page by page, and the picked book.
//!
//! The walk is the one job shape the Service's workers run: one entry ask
//! resolves the feed that holds the whole catalog
//! ([`mbv_opds::books_feed::all_books_step`]), and every page after it follows
//! the feed's own `rel="next"` link, so no URL is ever built here. Pages publish
//! as they land, so a catalog of many pages shows its first rows while the rest
//! are still flying, and a refresh stages its pages beside the published list so
//! none of them moves while it reloads.
//!
//! The state owns no client and no channel: the fetches that fill it go through
//! the runtime's committed `OpdsClient`, and
//! [`crate::app::dispatch::opds::catalog`] holds the intents and appliers that
//! move it.

use std::collections::HashSet;

use mbv_opds::OpdsBook;

/// Where the catalog's walk stands: no walk, one page out, or one that failed.
/// A failed walk keeps every row that landed; only a catalog that holds no book
/// paints its failure notice.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(in crate::app) enum OpdsWalk {
    /// No page is out.
    #[default]
    Idle,
    /// A page is out, and its answer lands in the catalog. `refreshing` says the
    /// walk replaces a catalog that already landed, so its pages stage beside
    /// the published list instead of publishing page by page.
    Loading {
        /// Whether this walk is a Refresh.
        refreshing: bool,
    },
    /// The walk stopped on a failure.
    Failed,
}

impl OpdsWalk {
    /// Whether a page is out: the loading presentation the other Services'
    /// lists paint while their rows have not landed.
    #[must_use]
    pub(in crate::app) const fn loading(self) -> bool {
        matches!(self, Self::Loading { .. })
    }

    /// Whether this walk stages its pages beside the published catalog.
    #[must_use]
    pub(in crate::app) const fn refreshing(self) -> bool {
        matches!(self, Self::Loading { refreshing: true })
    }
}

/// Where one step of the walk leads (change `add-opds-ebook-reader`, design D4;
/// review fix for PR #1166, finding 2): the page to ask, the end of the walk, or
/// the repeated link that ends it as a failure.
#[derive(Debug)]
pub(in crate::app) enum NextStep {
    /// Ask the page this `rel="next"` link names.
    Ask(String),
    /// No page remains: the walk completes.
    End,
    /// The link names a page the walk already asked, so the feed never ends.
    Looped(String),
}

/// One OPDS catalog: the books the walk landed, the page it asks next, and the
/// picked book.
#[derive(Debug, Clone, Default)]
pub(in crate::app) struct OpdsCatalogState {
    /// The books the walk published, in catalog order, one per id.
    pub(in crate::app) books: Vec<OpdsBook>,
    /// The books a refresh has landed so far, while the published list keeps
    /// serving the tree: the walk publishes it whole when it ends, so a reload
    /// moves no row and drops the books the server no longer holds.
    pub(in crate::app) staged: Option<Vec<OpdsBook>>,
    /// The page the walk asks next: the last page's own `rel="next"` link,
    /// `None` while no page remains.
    pub(in crate::app) next_href: Option<String>,
    /// Every URL the walk asked, so a `rel="next"` link back into one of them
    /// ends the walk instead of looping for ever.
    pub(in crate::app) visited: HashSet<String>,
    /// The book ids the walk landed, so a server that lists one book on two
    /// pages lands it once.
    pub(in crate::app) seen: HashSet<String>,
    /// Whether the session already asked for its catalog once. The ask is
    /// recorded before the request goes out and stays spent whether it
    /// answered, failed, or found no book feed: a repaint retries none of
    /// them, and a user's own Refresh, a new Service, and a reconnected one
    /// clear it.
    pub(in crate::app) asked: bool,
    /// Where the walk stands.
    pub(in crate::app) walk: OpdsWalk,
    /// The serial of the request in flight, `None` while none is.
    pub(in crate::app) in_flight: Option<u64>,
    /// The serial the next request takes. It never resets, so a completion a
    /// Service clear outlived can never name a later request.
    pub(in crate::app) next_request: u64,
    /// The picked book, by its stable catalog id: the row the tree fills and
    /// the book the Hero describes. `None` while no book is picked. A pick may
    /// name a book whose page has not landed yet — the launch restore holds one
    /// before the walk brings it (review fix for PR #1166, finding 1), and the
    /// tree and the Hero resolve it once the page lands — and the walk's end
    /// clears a pick the catalog does not hold.
    pub(in crate::app) selected: Option<String>,
}

impl OpdsCatalogState {
    /// Start one walk at the feed `url` answered: the catalog keeps the books
    /// it has published while a refresh stages the walk beside them, and every
    /// loop guard starts over.
    ///
    /// The walk's own state says whether it is a Refresh; a first walk publishes
    /// its pages straight into `books`.
    pub(in crate::app) fn begin(&mut self, url: &str) {
        let refreshing = self.walk.refreshing();
        self.staged = refreshing.then(Vec::new);
        self.next_href = None;
        self.visited.clear();
        self.seen.clear();
        if !refreshing {
            self.books.clear();
        }
        self.visited.insert(url.to_owned());
    }

    /// Take one page of the walk: its books land in the list the walk publishes
    /// into, one per id, and its own `rel="next"` link names the page after it.
    /// Whether the walk continues is the caller's read of
    /// [`Self::next_page`].
    pub(in crate::app) fn land(&mut self, books: Vec<OpdsBook>, next_href: Option<String>) {
        let seen = &mut self.seen;
        let target = self.staged.as_mut().unwrap_or(&mut self.books);
        target.extend(
            books
                .into_iter()
                .filter(|book| seen.insert(book.id.clone())),
        );
        self.next_href = next_href;
    }

    /// End the walk: a staged refresh becomes the published catalog, and the
    /// pick survives only while the catalog still holds its book.
    pub(in crate::app) fn finish(&mut self) {
        if let Some(staged) = self.staged.take() {
            self.books = staged;
        }
        self.next_href = None;
        self.walk = OpdsWalk::Idle;
        self.selected = self
            .selected
            .take()
            .filter(|picked| self.books.iter().any(|book| book.id == *picked));
    }

    /// End the walk where it stopped: the books that landed stay, a staged
    /// refresh is dropped with the published catalog still serving the tree,
    /// and only a catalog that holds no book paints its failure notice.
    pub(in crate::app) fn fail(&mut self) {
        self.staged = None;
        self.next_href = None;
        self.walk = OpdsWalk::Failed;
    }

    /// End the walk its request outlived: the loading presentation belongs to
    /// the request's mark, so it retires with the mark rather than outliving it
    /// (change `add-opds-ebook-reader`, review fix for PR #1166, finding 4). The
    /// books that landed stay, and a staged refresh is dropped with the
    /// published catalog still serving the tree, so neither a disable nor a
    /// failed re-setup clears the rows or claims a failure.
    pub(in crate::app) fn retire(&mut self) {
        self.staged = None;
        self.next_href = None;
        self.walk = OpdsWalk::Idle;
    }

    /// The next page the walk asks, when the last page's link names one it did
    /// not ask yet: a link the walk already took ends the walk instead of
    /// looping, and the walk's caller treats that end as a failure (review fix
    /// for PR #1166, finding 2).
    pub(in crate::app) fn next_page(&mut self) -> NextStep {
        let Some(next) = self.next_href.clone() else {
            return NextStep::End;
        };
        if !self.visited.insert(next.clone()) {
            return NextStep::Looped(next);
        }
        NextStep::Ask(next)
    }

    /// The catalog's book with `id`, while the walk holds it.
    #[must_use]
    pub(in crate::app) fn book(&self, id: &str) -> Option<&OpdsBook> {
        self.books.iter().find(|book| book.id == id)
    }
}

impl crate::app::App {
    /// Whether the Books destination may still start its catalog load (change
    /// `add-opds-ebook-reader`, review fix): true only until the session asked
    /// for its catalog once. A failed fetch, and a root feed that named no book
    /// feed, spend the ask, so a repaint retries neither; the header's Refresh
    /// and a new or reconnected Service restore it.
    #[must_use]
    pub fn opds_catalog_load_needed(&self) -> bool {
        !self.opds_catalog.asked
    }

    /// The whole OPDS catalog the Books tree groups, in the order the pages
    /// landed it.
    #[must_use]
    pub fn opds_catalog_books(&self) -> &[OpdsBook] {
        &self.opds_catalog.books
    }

    /// The catalog's book with `id`, while the walk holds it.
    #[must_use]
    pub fn opds_catalog_book(&self, id: &str) -> Option<&OpdsBook> {
        self.opds_catalog.book(id)
    }

    /// Whether a catalog page is out (change `add-opds-ebook-reader`, review fix
    /// for PR #1166, finding 5): the loading presentation the other Services'
    /// lists paint while their rows have not landed.
    #[must_use]
    pub fn opds_catalog_loading(&self) -> bool {
        self.opds_catalog.walk.loading()
    }

    /// Whether the catalog's walk failed and holds no book: the list's failure
    /// notice. A walk that failed with rows landed reports itself through a
    /// toast and keeps the rows.
    #[must_use]
    pub fn opds_catalog_failed(&self) -> bool {
        self.opds_catalog.walk == OpdsWalk::Failed && self.opds_catalog.books.is_empty()
    }

    /// The picked book's stable catalog id, `None` while no book is picked.
    #[must_use]
    pub fn opds_catalog_selected(&self) -> Option<&str> {
        self.opds_catalog.selected.as_deref()
    }
}
