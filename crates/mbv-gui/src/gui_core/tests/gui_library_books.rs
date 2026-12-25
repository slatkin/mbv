//! The Books destination's contract tests (change `add-opds-ebook-reader`,
//! task 6.2a, design D4): the destination's strip order and icon, its absence
//! from Home, the browse band's mode pills, the Back control, the pagination
//! the rows-in-view report asks for, and the placeholder a catalog that cannot
//! present paints.
//!
//! The core's browse session is seeded through the core's own `test` seams, so
//! no request leaves the process: the feed a test asserts on is the feed the
//! core holds.

use super::*;
use crate::bridge::intent::GuiListAct;
use crate::gui_core::gui_library::opds_section_for_test;
use crate::gui_core::gui_library::presented_destinations_for_test;
use mbv_core::service_runtime::ServiceState;
use mbv_net::mock_http::MockHttp;
use mbv_opds::{OpdsBook, OpdsClient, OpdsFeed, OpdsNavEntry};

/// A URL that never leaves the process: the mock transport ignores it, but it
/// must remain an IP literal so the default resolver never attempts DNS.
const TEST_URL: &str = "http://127.0.0.1:1";

/// One root navigation entry: a browse mode of the catalog.
fn mode(id: &str, title: &str) -> OpdsNavEntry {
    OpdsNavEntry {
        id: id.to_owned(),
        title: title.to_owned(),
        href: format!("https://example.test/opds/{id}"),
        subtitle: None,
    }
}

/// One acquisition entry: a book of the catalog.
fn book(id: &str, title: &str, author: &str) -> OpdsBook {
    OpdsBook {
        id: id.to_owned(),
        title: title.to_owned(),
        authors: vec![author.to_owned()],
        summary: None,
        published: None,
        categories: Vec::new(),
        cover_href: None,
        acquisitions: Vec::new(),
    }
}

/// The three modes and four books every test browses.
fn modes() -> Vec<OpdsNavEntry> {
    vec![
        mode("new", "New"),
        mode("all", "All Books"),
        mode("authors", "Authors"),
    ]
}

/// A feed of four books that reported a next page.
fn feed() -> OpdsFeed {
    OpdsFeed {
        nav_entries: Vec::new(),
        books: vec![
            book("book-1", "Dune", "Frank Herbert"),
            book("book-2", "Emma", "Jane Austen"),
            book("book-3", "Middlemarch", "George Eliot"),
            book("book-4", "Ulysses", "James Joyce"),
        ],
        next_href: Some("https://example.test/opds/new?page=2".to_owned()),
        search_href: None,
    }
}

/// The ready catalog's app: OPDS Ready, the three modes, the feed on display,
/// and the Books tab active.
fn books_app() -> App {
    let mut app = make_app_stub();
    app.seed_opds_service_state_for_test(ServiceState::Ready);
    app.seed_opds_browse_for_test(modes(), 0, feed(), Vec::new());
    app.seed_active_tab_for_test(TabSelection::OpdsBooks);
    app
}

/// The contract of the strip order (design D4): the Books destination stands
/// after every Service library and directly before Feeds, so its tab position
/// is the last library's plus one and Feeds' is its plus one.
#[test]
fn books_stands_after_every_library_and_before_feeds() {
    let mut app = books_app();
    app.seed_gui_feeds_for_test(&[("Feed A", "https://example.test/a")]);
    let presented = presented_destinations_for_test(&app);
    let books = presented
        .iter()
        .position(|kind| *kind == GuiDestinationKind::Books)
        .expect("the Books destination presents while OPDS is Ready");
    let feeds = presented
        .iter()
        .position(|kind| *kind == GuiDestinationKind::Feeds)
        .expect("the Feeds destination presents while a subscription exists");
    assert_eq!(books + 1, feeds, "Books stands directly before Feeds");
    assert!(
        presented[..books]
            .iter()
            .all(|kind| !matches!(kind, GuiDestinationKind::Books)),
        "Books presents once"
    );
    let tabs = crate::gui_core::gui_library::library_tabs_for_test(&app);
    let labels: Vec<&str> = tabs.tabs.iter().map(|tab| tab.label.as_str()).collect();
    assert_eq!(labels.last(), Some(&"Feeds"), "Feeds is the last tab");
    assert_eq!(
        labels.get(labels.len().saturating_sub(2)),
        Some(&"Books"),
        "Books is the tab before Feeds"
    );
}

/// The icon contract (design D4): the Books destination paints the Books
/// library icon.
#[test]
fn books_destination_paints_the_books_icon() {
    let app = books_app();
    assert_eq!(
        GuiLibraryIcon::for_destination(&app, GuiDestinationKind::Books),
        Some(GuiLibraryIcon::Books)
    );
    let tabs = crate::gui_core::gui_library::library_tabs_for_test(&app);
    let books = tabs
        .tabs
        .iter()
        .find(|tab| tab.identity == mbv_config::TabIdentity::OpdsBooks)
        .expect("the Books tab carries the OPDS identity");
    assert_eq!(books.icon, GuiLibraryIcon::Books);
}

/// The Home exclusion (design D4): Home paints none of the catalog's rows, so
/// no OPDS book reaches it.
#[test]
fn home_paints_no_opds_book() {
    let mut app = books_app();
    app.seed_active_tab_for_test(TabSelection::Home);
    let section = with_stub_gui(&mut app, GuiCore::gui_library_section)
        .expect("the Home destination presents");
    let keys: Vec<&str> = section
        .list
        .rows
        .iter()
        .map(|row| row.key.as_str())
        .collect();
    for id in ["book-1", "book-2", "book-3", "book-4"] {
        assert!(!keys.contains(&id), "Home paints no OPDS book {id}");
    }
    assert!(
        keys.iter().all(|key| !key.starts_with("nav:")),
        "Home paints no OPDS navigation row"
    );
}

/// The mode-pill contract (design D4): every root entry paints one pill, and
/// exactly the mode the browse sits on is marked.
#[test]
fn root_entries_paint_one_pill_each_with_the_active_mode_marked() {
    let mut app = books_app();
    let section = with_stub_gui(&mut app, GuiCore::gui_library_section)
        .expect("the Books destination presents");
    let band = section.opds.expect("the Books section carries its band");
    assert_eq!(band.modes.len(), 3, "one pill per root entry");
    let labels: Vec<&str> = band.modes.iter().map(|pill| pill.label.as_str()).collect();
    assert_eq!(labels, vec!["New", "All Books", "Authors"]);
    let active: Vec<usize> = band
        .modes
        .iter()
        .filter(|pill| pill.active)
        .map(|pill| pill.index)
        .collect();
    assert_eq!(active, vec![0], "exactly the selected mode is marked");
    assert_eq!(section.list.id.to_string(), "library:opds");
}

/// The Back contract (design D4): a drilled-down browse paints the parent
/// feed's title on a Back control, and pressing it pops one feed.
#[test]
fn breadcrumb_paints_a_back_control_that_pops_one_feed() {
    let mut app = make_app_stub();
    app.seed_opds_service_state_for_test(ServiceState::Ready);
    app.seed_opds_browse_for_test(
        modes(),
        0,
        feed(),
        vec![("New".to_owned(), "https://example.test/opds/new".to_owned())],
    );
    app.seed_active_tab_for_test(TabSelection::OpdsBooks);
    let section = with_stub_gui(&mut app, GuiCore::gui_library_section)
        .expect("the Books destination presents");
    assert_eq!(
        section.opds.expect("the band paints").back,
        Some("New".to_owned()),
        "the Back control names the feed it restores"
    );
    with_stub_gui(&mut app, |core| {
        core.apply_gui_library_command(GuiLibraryCommand::OpdsBack);
    });
    assert_eq!(
        app.opds_browse_back_title(),
        None,
        "the press popped the trail's one feed"
    );
}

/// The pagination contract (design D4): the rows-in-view report asks for the
/// feed's next page once the last painted row stands near the end of the
/// loaded rows, and asks for nothing when the feed reported no next page.
#[test]
fn rows_in_view_near_the_end_asks_for_the_next_page() {
    let mut app = books_app();
    let keys: Vec<crate::bridge::frame::list::GuiRowKey> = ["book-2", "book-3", "book-4"]
        .iter()
        .map(|key| crate::bridge::frame::list::GuiRowKey::new(*key))
        .collect();
    let command = with_stub_gui(&mut app, |core| {
        core.resolve_library_list(&GuiListAct::RowsInView(keys.clone()))
    });
    assert_eq!(
        command,
        Some(GuiLibraryCommand::OpdsNextPage),
        "a viewport near the loaded end asks for the next page"
    );
    // A viewport at the top of the same feed asks for nothing.
    let top: Vec<crate::bridge::frame::list::GuiRowKey> = ["book-1"]
        .iter()
        .map(|key| crate::bridge::frame::list::GuiRowKey::new(*key))
        .collect();
    let command = with_stub_gui(&mut app, |core| {
        core.resolve_library_list(&GuiListAct::RowsInView(top))
    });
    assert_eq!(command, None, "a viewport at the top asks for nothing");
    // A feed with no `rel="next"` asks for nothing however far the list
    // scrolls.
    let mut last_page = OpdsFeed {
        next_href: None,
        ..feed()
    };
    last_page.next_href = None;
    app.seed_opds_browse_for_test(modes(), 0, last_page, Vec::new());
    let command = with_stub_gui(&mut app, |core| {
        core.resolve_library_list(&GuiListAct::RowsInView(keys))
    });
    assert_eq!(command, None, "a feed with no next link asks for nothing");
}

/// The placeholder contract (design D4): a catalog whose Service is not Ready
/// paints a placeholder instead of a book list.
#[test]
fn a_catalog_that_cannot_present_paints_a_placeholder() {
    let mut app = make_app_stub();
    app.seed_opds_service_state_for_test(ServiceState::NotConfigured);
    app.seed_opds_browse_for_test(modes(), 0, feed(), Vec::new());
    app.seed_active_tab_for_test(TabSelection::OpdsBooks);
    let section = with_stub_gui(&mut app, opds_section_for_test);
    let band = section.opds.expect("the Books section carries its band");
    assert_eq!(
        band.placeholder.as_deref(),
        Some("OPDS is not configured"),
        "the band names what the catalog is missing"
    );
    assert!(
        section.list.rows.is_empty(),
        "no book list paints while the catalog cannot present one"
    );
    assert!(
        band.modes.iter().all(|pill| !pill.active),
        "no pill marks itself while the catalog cannot present"
    );
}

/// One acquisition link of a book: the URL, the media type, and no declared
/// length.
fn link(mime: &str) -> mbv_opds::OpdsAcquisitionLink {
    mbv_opds::OpdsAcquisitionLink {
        href: format!("https://example.test/opds/download?type={mime}"),
        mime_type: mime.to_owned(),
        length_bytes: None,
    }
}

/// A book that offers `mimes` in the entry's own order, with the cover the feed
/// resolved.
fn offering(id: &str, title: &str, mimes: &[&str]) -> OpdsBook {
    OpdsBook {
        id: id.to_owned(),
        title: title.to_owned(),
        authors: vec!["Frank Herbert".to_owned()],
        summary: Some("A desert planet, a spice, and a dynasty.".to_owned()),
        published: Some("1965-08-01".to_owned()),
        categories: vec!["Science Fiction".to_owned()],
        cover_href: Some(format!("https://example.test/covers/{id}.jpg")),
        acquisitions: mimes.iter().map(|mime| link(mime)).collect(),
    }
}

/// A feed of `books` with no next page and no navigation entry.
fn feed_of(books: Vec<OpdsBook>) -> OpdsFeed {
    OpdsFeed {
        nav_entries: Vec::new(),
        books,
        next_href: None,
        search_href: None,
    }
}

/// A feed of the one book `book`, with no next page.
fn one_book(book: OpdsBook) -> OpdsFeed {
    feed_of(vec![book])
}

/// The ready catalog's app showing `book`, with `book` picked as the Hero's.
fn picked_app(book: OpdsBook) -> App {
    let mut app = make_app_stub();
    app.seed_opds_service_state_for_test(ServiceState::Ready);
    let id = book.id.clone();
    app.seed_opds_browse_for_test(modes(), 0, one_book(book), Vec::new());
    app.seed_active_tab_for_test(TabSelection::OpdsBooks);
    app.opds_select_book(&id);
    app
}

/// The Hero of the section the Books destination mints now.
fn hero_of(app: &mut App) -> crate::bridge::frame::hero::GuiHeroFrame {
    with_stub_gui(app, GuiCore::gui_library_section)
        .expect("the Books destination presents")
        .hero
        .expect("a picked book paints its Hero")
}

/// The labels of the Hero's actions, in paint order.
fn action_labels(hero: &crate::bridge::frame::hero::GuiHeroFrame) -> Vec<&str> {
    hero.actions
        .iter()
        .map(|action| action.label.as_str())
        .collect()
}

/// Contract (design D4, *Book Hero & Format Selection*): the format selector
/// lists every acquisition this build opens in `EPUB > CBZ > PDF` order,
/// whatever order the entry offered them in, and preselects the
/// highest-priority format.
#[test]
fn the_format_selector_orders_epub_before_cbz_before_pdf() {
    let mut app = picked_app(offering(
        "book-1",
        "Dune",
        &[
            "application/pdf",
            "application/epub+zip",
            "application/vnd.comicbook+zip",
        ],
    ));
    let hero = hero_of(&mut app);

    assert_eq!(
        action_labels(&hero),
        vec!["EPUB", "CBZ", "PDF", "Read"],
        "the selector paints the formats in preference order, then Read"
    );
    let active: Vec<&str> = hero
        .actions
        .iter()
        .filter(|action| action.active)
        .map(|action| action.label.as_str())
        .collect();
    assert_eq!(
        active,
        vec!["EPUB"],
        "the highest-priority format is picked"
    );
    assert!(
        hero.actions.iter().all(|action| !action.disabled),
        "a book with formats to read disables no action"
    );
}

/// Contract (design D4): a book that offers only one format preselects it.
#[test]
fn a_book_that_offers_only_pdf_preselects_pdf() {
    let mut app = picked_app(offering("book-1", "Dune", &["application/pdf"]));
    let hero = hero_of(&mut app);

    assert_eq!(action_labels(&hero), vec!["PDF", "Read"]);
    let active: Vec<&str> = hero
        .actions
        .iter()
        .filter(|action| action.active)
        .map(|action| action.label.as_str())
        .collect();
    assert_eq!(active, vec!["PDF"], "the only format is the pick");
}

/// Contract (design D4): a book whose acquisitions this build cannot open
/// paints its Read action disabled, so no press opens a book that cannot open.
#[test]
fn a_book_with_no_supported_format_disables_read() {
    let mut app = picked_app(offering("book-1", "Dune", &["text/plain", "image/jpeg"]));
    let hero = hero_of(&mut app);

    assert_eq!(action_labels(&hero), vec!["Read"], "no format pill paints");
    let read = hero
        .actions
        .iter()
        .find(|action| action.label == "Read")
        .expect("the Hero always paints its Read action");
    assert!(read.disabled, "Read is disabled while no format can open");
    assert!(!read.active, "a disabled Read marks no format");

    // A press runs nothing: no command names a book no format opens.
    let command = with_stub_gui(&mut app, |core| {
        core.resolve_library_hero(&crate::bridge::intent::GuiHeroAct::Action(read.id.clone()))
    });
    assert_eq!(command, None, "Read names no command without a format");
}

/// Contract (design D4): a press on a format pill picks that format, so the
/// selector and the Read action follow it, and Read names the book and the
/// picked format.
#[test]
fn a_format_press_picks_the_format_read_opens() {
    let mut app = picked_app(offering(
        "book-1",
        "Dune",
        &["application/epub+zip", "application/pdf"],
    ));
    let hero = hero_of(&mut app);
    let pdf = hero
        .actions
        .iter()
        .find(|action| action.label == "PDF")
        .expect("the PDF acquisition paints a pill");

    let command = with_stub_gui(&mut app, |core| {
        core.resolve_library_hero(&crate::bridge::intent::GuiHeroAct::Action(pdf.id.clone()))
    });
    assert_eq!(command, None, "picking a format opens nothing yet");

    let hero = hero_of(&mut app);
    let active: Vec<&str> = hero
        .actions
        .iter()
        .filter(|action| action.active)
        .map(|action| action.label.as_str())
        .collect();
    assert_eq!(active, vec!["PDF"], "the pressed format is the pick");

    let read = hero
        .actions
        .iter()
        .find(|action| action.label == "Read")
        .expect("the Hero paints its Read action");
    let command = with_stub_gui(&mut app, |core| {
        core.resolve_library_hero(&crate::bridge::intent::GuiHeroAct::Action(read.id.clone()))
    });
    assert_eq!(
        command,
        Some(GuiLibraryCommand::OpdsReadBook {
            id: "book-1".to_owned(),
            format: mbv_opds::BookFormat::Pdf,
        }),
        "Read names the book and the format the selector marked"
    );
}

/// Contract (design D4): a double press on a book row opens it in the format
/// its selector preselects, so Enter never needs the Hero first.
#[test]
fn a_book_row_opens_in_its_preferred_format() {
    let mut app = picked_app(offering(
        "book-1",
        "Dune",
        &["application/pdf", "application/epub+zip"],
    ));
    let command = with_stub_gui(&mut app, |core| {
        core.resolve_library_list(&GuiListAct::Activate(
            crate::bridge::frame::list::GuiRowKey::new("book-1"),
        ))
    });
    assert_eq!(
        command,
        Some(GuiLibraryCommand::OpdsReadBook {
            id: "book-1".to_owned(),
            format: mbv_opds::BookFormat::Epub,
        }),
        "the double press opens the highest-priority format"
    );
}

/// Contract (design D4): a book row with a cover paints the cover's own cache
/// key as an `mbv-art` image, and a book the feed resolved no cover for paints
/// no art — the core's `ImageSource::Opds` request lands the bytes under that
/// same key.
#[test]
fn a_book_row_paints_its_cover_under_the_opds_cache_key() {
    let mut app = books_app();
    let covered = offering("book-1", "Dune", &["application/epub+zip"]);
    let cover_href = covered
        .cover_href
        .clone()
        .expect("the fixture resolves a cover");
    let mut bare = book("book-2", "Emma", "Jane Austen");
    bare.cover_href = None;
    app.seed_opds_browse_for_test(modes(), 0, feed_of(vec![covered, bare]), Vec::new());
    // The entry the core's authenticated fetch lands under the cover's key.
    app.insert_derived_image(
        mbv_images::opds_cover_cache_key(&cover_href),
        mbv_images::CachedImage {
            img: None,
            source: None,
            cover_box: None,
            applied_logo_key: None,
        },
    );

    let section = with_stub_gui(&mut app, GuiCore::gui_library_section)
        .expect("the Books destination presents");
    let row = section
        .list
        .rows
        .iter()
        .find(|row| row.key.as_str() == "book-1")
        .expect("the covered book paints a row");
    let expected = crate::art::art_url(&crate::art::card_path(&mbv_images::opds_cover_cache_key(
        &cover_href,
    )));
    let painted = match row.art.as_ref().expect("the row paints a cover thumb") {
        crate::bridge::frame::list::GuiRowThumbFrame::Image { art, .. } => {
            art.src().expect("the thumb names its image").to_owned()
        }
        other => panic!("the cover paints an image, not {other:?}"),
    };
    assert_eq!(painted, expected, "the cover paints its own cache key");

    let bare_row = section
        .list
        .rows
        .iter()
        .find(|row| row.key.as_str() == "book-2")
        .expect("the bare book paints a row");
    assert!(bare_row.art.is_none(), "a book with no cover paints no art");
}

/// Contract (design D4, *Inline search*): the search field submits its text to
/// the catalog and asks for the feed it searched away when it is cleared; the
/// list carries a server-backed field so the window narrows nothing itself.
#[test]
fn the_search_field_commits_its_text_and_clears_it() {
    let mut app = books_app();
    app.seed_opds_search_for_test("https://example.test/opds/search?q={searchTerms}", None);

    let section = with_stub_gui(&mut app, GuiCore::gui_library_section)
        .expect("the Books destination presents");
    let filter = section
        .list
        .header
        .filter
        .expect("the catalog paints its search field");
    assert!(filter.search, "the field searches the catalog");
    assert_eq!(
        filter.value, None,
        "an unsearched catalog shows an empty box"
    );

    let command = with_stub_gui(&mut app, |core| {
        core.resolve_library_list(&GuiListAct::Search(Some("dune".to_owned())))
    });
    assert_eq!(
        command,
        Some(GuiLibraryCommand::OpdsSearch {
            query: "dune".to_owned(),
        }),
        "a commit searches the catalog"
    );
    let command = with_stub_gui(&mut app, |core| {
        core.resolve_library_list(&GuiListAct::Search(None))
    });
    assert_eq!(
        command,
        Some(GuiLibraryCommand::OpdsClearSearch),
        "an emptied box restores the feed it searched away"
    );

    // A catalog that advertises no search endpoint paints no field at all.
    let mut silent = books_app();
    let section = with_stub_gui(&mut silent, GuiCore::gui_library_section)
        .expect("the Books destination presents");
    assert!(
        section.list.header.filter.is_none(),
        "a catalog that cannot search paints no field"
    );
}

/// Contract (design D4): the list answers a search with the catalog's own rows,
/// so its field carries the query and a repaint shows it back.
#[test]
fn a_searched_catalog_shows_its_query_in_the_field() {
    let mut app = books_app();
    app.seed_opds_search_for_test(
        "https://example.test/opds/search?q={searchTerms}",
        Some("dune"),
    );
    let section = with_stub_gui(&mut app, GuiCore::gui_library_section)
        .expect("the Books destination presents");
    let filter = section
        .list
        .header
        .filter
        .expect("the catalog paints its search field");
    assert_eq!(filter.value.as_deref(), Some("dune"), "the box shows it");
}

/// Contract (design D4, stale destination normalization): a catalog that stops
/// presenting while the Books destination is active normalizes away from it, so
/// no book list paints for a Service that is not Ready.
#[test]
fn a_catalog_that_stops_presenting_normalizes_away_from_books() {
    let mut app = books_app();
    app.seed_opds_service_state_for_test(ServiceState::Unavailable);

    let destination = with_stub_gui(&mut app, GuiCore::ensure_gui_active_destination);
    assert_ne!(
        destination,
        Some(GuiDestinationKind::Books),
        "the Books destination neither presents nor stays active"
    );
    let section = with_stub_gui(&mut app, GuiCore::gui_library_section);
    assert!(
        section
            .as_ref()
            .is_none_or(|section| section.list.id.to_string() != "library:opds"),
        "no book list paints for a catalog that cannot present"
    );
}

/// One Atom feed document carrying `entries`.
fn feed_doc(entries: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
         <feed xmlns=\"http://www.w3.org/2005/Atom\">\
         <id>urn:feed</id><title>Catalog</title><updated>2024-01-01T00:00:00Z</updated>\
         {entries}</feed>"
    )
}

/// One navigation entry of a feed: a browse section leading to `href`.
fn nav_doc(title: &str, href: &str) -> String {
    format!(
        "<entry><title>{title}</title><id>urn:nav{href}</id>\
         <link rel=\"subsection\" type=\"application/atom+xml;profile=opds-catalog\" \
         href=\"{href}\"/></entry>"
    )
}

/// One acquisition entry of a feed: an EPUB book.
fn book_doc(id: &str, title: &str) -> String {
    format!(
        "<entry><title>{title}</title><id>{id}</id>\
         <link rel=\"http://opds-spec.org/acquisition\" type=\"application/epub+zip\" \
         href=\"/books/{id}.epub\"/></entry>"
    )
}

/// A stub whose OPDS Service is Ready over `http`, with the Books tab active and
/// no root load asked for yet: the state a launch that fetched nothing holds.
fn app_with_mock_catalog(http: &MockHttp) -> App {
    let mut app = make_app_stub();
    let client = OpdsClient::new(TEST_URL, "ada", "secret").with_test_agent(http.agent());
    app.install_opds_catalog_for_test(client);
    app.seed_active_tab_for_test(TabSelection::OpdsBooks);
    app
}

/// Run one GUI Library load pass over the Books destination.
fn run_books_pass(app: &mut App) {
    with_stub_gui(app, |core| {
        core.ensure_gui_destination(GuiDestinationKind::Books);
    });
}

/// Regression (review fix): a root fetch that FAILED leaves no browse mode while
/// the Service stays Ready, so the session's spent ask — not the empty mode list
/// — is what keeps every repaint from firing the blocking `/opds` request again.
#[test]
fn a_failed_root_load_is_not_retried_by_a_later_pass() {
    let http = MockHttp::new();
    http.respond_repeated(500, "", 4);
    let mut app = app_with_mock_catalog(&http);

    run_books_pass(&mut app);
    assert_eq!(http.request_count(), 1, "the first pass asks for `/opds`");
    assert!(
        app.opds_browse_modes().is_empty(),
        "a failed fetch loads no browse mode"
    );
    assert!(!app.opds_catalog_load_needed(), "the session spent its ask");

    run_books_pass(&mut app);
    assert_eq!(
        http.request_count(),
        1,
        "a later pass does not retry the failed fetch"
    );
}

/// Regression (review fix): a root feed that SUCCEEDED with no navigation entry
/// still leaves the mode list empty, so the spent ask also keeps its full
/// download from repeating on every repaint.
#[test]
fn a_root_feed_without_a_navigation_entry_is_not_fetched_twice() {
    let http = MockHttp::new();
    http.respond_repeated(200, &feed_doc(&book_doc("book-1", "Dune")), 4);
    let mut app = app_with_mock_catalog(&http);

    run_books_pass(&mut app);
    assert_eq!(http.request_count(), 1, "the one root fetch answered");
    assert!(
        app.opds_browse_modes().is_empty(),
        "an acquisition root feed names no browse mode"
    );

    run_books_pass(&mut app);
    assert_eq!(
        http.request_count(),
        1,
        "the answered root feed is not downloaded again"
    );
}

/// Regression (review fix): the header's Refresh is the user's own ask, so it
/// clears the spent mark and the next pass fetches a catalog that could not
/// load; the refresh's own ask is spent again.
#[test]
fn the_header_refresh_clears_the_spent_root_ask() {
    let http = MockHttp::new();
    http.respond_repeated(500, "", 4);
    let mut app = app_with_mock_catalog(&http);
    run_books_pass(&mut app);
    assert_eq!(http.request_count(), 1);
    assert!(!app.opds_catalog_load_needed());

    with_stub_gui(&mut app, |core| core.refresh_gui_destination(&[]));

    assert_eq!(
        http.request_count(),
        2,
        "the press loads the catalog from its root again"
    );
    assert!(
        !app.opds_catalog_load_needed(),
        "the refresh's own ask is spent too"
    );
    run_books_pass(&mut app);
    assert_eq!(http.request_count(), 2, "a later pass adds no fetch");
}

/// Regression (review fix): a root feed that names browse modes loads once, and
/// the modes it named are the destination's.
#[test]
fn a_root_feed_with_navigation_entries_loads_once() {
    let http = MockHttp::new();
    http.respond_when(
        "GET /opds ",
        200,
        &feed_doc(&format!(
            "{}{}",
            nav_doc("New", "/opds/new"),
            nav_doc("All Books", "/opds/all")
        )),
    );
    http.respond_when(
        "GET /opds/new ",
        200,
        &feed_doc(&book_doc("book-1", "Dune")),
    );
    let mut app = app_with_mock_catalog(&http);

    run_books_pass(&mut app);

    let titles: Vec<&str> = app
        .opds_browse_modes()
        .iter()
        .map(|entry| entry.title.as_str())
        .collect();
    assert_eq!(
        titles,
        ["New", "All Books"],
        "the root feed supplies the modes"
    );
    assert_eq!(
        http.request_count(),
        2,
        "the root feed and the first mode's own feed"
    );
    assert_eq!(app.opds_browse_active_mode(), 0);

    run_books_pass(&mut app);
    assert_eq!(http.request_count(), 2, "a repaint loads nothing more");
}
