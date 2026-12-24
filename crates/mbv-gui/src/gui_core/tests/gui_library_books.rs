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
use mbv_opds::{OpdsBook, OpdsFeed, OpdsNavEntry};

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
