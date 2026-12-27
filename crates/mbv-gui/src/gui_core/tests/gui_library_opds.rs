//! The Books destination's tree (change `add-opds-ebook-reader`, design D4;
//! PR #1166): the catalog painted as the app's standard library tree — a letter
//! band for each three-letter group of author surnames, one branch for each
//! author under its band, and that author's books as leaves — and the launch
//! file that reopens the band, the author row, and the book a restart left
//! behind. The fixtures seed the Ready catalog through the core's test seams, so
//! no worker runs and no transport opens: the projection reads the seeded `App`
//! alone.

use super::*;

use crate::bridge::frame::list::{GuiListFrame, GuiListRowFrame, GuiRowKey, GuiRowRole};
use crate::bridge::intent::GuiListAct;
use mbv_client_core::config::TestStateDirGuard;
use mbv_opds::OpdsBook;

/// The Books row the window opens in the restart test: the `G-I` band.
const BAND_ROW: &str = "books-section:group-g-i";

/// The band's own key, which the launch file saves in place of the row id.
const BAND_KEY: &str = "group-g-i";

/// The author row the window opens in the restart test.
const AUTHOR_ROW: &str = "opds-author:Guin:Ursula K. Le Guin";

/// The book the window picks in the restart test.
const BOOK_ROW: &str = "opds-book:book-dispossessed";

/// The catalog both tests paint: three authors across two letter bands, one
/// unknown author, and one author whose books the walk landed out of title
/// order.
fn catalog() -> Vec<OpdsBook> {
    vec![
        book("book-pride", "Pride and Prejudice", &["Jane Austen"]),
        book("book-dune", "Dune", &["Frank Herbert"]),
        book("book-emma", "Emma", &["Jane Austen"]),
        book("book-anon", "Anonymous Tales", &[]),
        book(
            "book-dispossessed",
            "The Dispossessed",
            &["Ursula K. Le Guin"],
        ),
        book("book-persuasion", "Persuasion", &["Jane Austen"]),
    ]
}

/// One catalog book offering no acquisition.
fn book(id: &str, title: &str, authors: &[&str]) -> OpdsBook {
    OpdsBook {
        id: id.to_owned(),
        title: title.to_owned(),
        authors: authors.iter().map(|author| (*author).to_owned()).collect(),
        summary: None,
        published: None,
        categories: Vec::new(),
        cover_href: None,
        acquisitions: Vec::new(),
    }
}

/// A stub `App` whose Books destination is presented, with the Service Ready and
/// no transport behind it: the state a start restores the launch file into
/// before the walk lands its first page.
fn ready_books_app() -> App {
    let mut app = make_app_stub();
    app.seed_opds_service_state_for_test(mbv_core::service_runtime::ServiceState::Ready);
    app.seed_active_tab_for_test(TabSelection::OpdsBooks);
    app
}

/// A stub `App` whose Books destination is active over the seeded catalog: the
/// tree paints the catalog and no walk starts.
fn books_app() -> App {
    let mut app = ready_books_app();
    app.seed_opds_catalog_for_test(catalog());
    app
}

/// The list frame the window paints for the active destination.
fn painted_list(app: &mut App) -> GuiListFrame {
    with_stub_gui(app, GuiCore::gui_library_section)
        .expect("the Books destination paints a section")
        .list
}

/// One painted row as the outline the reader sees: its part, its depth, its
/// title, and the count it trails.
fn outline(rows: &[GuiListRowFrame]) -> Vec<(GuiRowRole, usize, &str, Option<&str>)> {
    rows.iter()
        .map(|row| {
            (
                row.role,
                row.depth,
                row.cells.title.as_str(),
                row.cells.trailing.as_ref().map(|cell| cell.text.as_str()),
            )
        })
        .collect()
}

/// The row `key` names.
fn row<'a>(rows: &'a [GuiListRowFrame], key: &str) -> &'a GuiListRowFrame {
    rows.iter()
        .find(|row| row.key.as_str() == key)
        .expect("the tree paints the row")
}

/// Contract (PR #1166, change `add-opds-ebook-reader`, design D4): the tree
/// bands the catalog's authors by the letter their surname falls in, paints one
/// branch per author under its band, and lists each author's books under it by
/// title — and a book that names no author goes under one `Unknown author` row
/// in `#`, the last band, carrying no author credit.
#[test]
fn the_books_tree_bands_authors_by_surname_and_lists_their_books_by_title() {
    let _guard = TestStateDirGuard::new();
    let mut app = books_app();

    let list = painted_list(&mut app);

    assert_eq!(
        outline(&list.rows),
        [
            (GuiRowRole::Collection, 0, "A-C", Some("1 author")),
            (GuiRowRole::Branch, 1, "Jane Austen", Some("3 books")),
            (GuiRowRole::Root, 2, "Emma", None),
            (GuiRowRole::Root, 2, "Persuasion", None),
            (GuiRowRole::Root, 2, "Pride and Prejudice", None),
            (GuiRowRole::Collection, 0, "G-I", Some("2 authors")),
            (GuiRowRole::Branch, 1, "Ursula K. Le Guin", Some("1 book")),
            (GuiRowRole::Root, 2, "The Dispossessed", None),
            (GuiRowRole::Branch, 1, "Frank Herbert", Some("1 book")),
            (GuiRowRole::Root, 2, "Dune", None),
            (GuiRowRole::Collection, 0, "#", Some("1 author")),
            (
                GuiRowRole::Branch,
                1,
                mbv_ui_model::author_group::UNKNOWN_AUTHOR,
                Some("1 book")
            ),
            (GuiRowRole::Root, 2, "Anonymous Tales", None),
        ],
        "the bands hold their authors by surname, and each author's books follow by title"
    );
    let keys: Vec<&str> = list.rows.iter().map(|row| row.key.as_str()).collect();
    assert_eq!(
        keys,
        [
            "books-section:group-a-c",
            "opds-author:Austen:Jane Austen",
            "opds-book:book-emma",
            "opds-book:book-persuasion",
            "opds-book:book-pride",
            "books-section:group-g-i",
            "opds-author:Guin:Ursula K. Le Guin",
            "opds-book:book-dispossessed",
            "opds-author:Herbert:Frank Herbert",
            "opds-book:book-dune",
            "books-section:group-other",
            "opds-author::Unknown author",
            "opds-book:book-anon",
        ],
        "every band, author, and book row carries the key the launch file and the pick save"
    );
    assert_eq!(
        row(&list.rows, "opds-book:book-emma")
            .cells
            .subtitle
            .as_deref(),
        Some("Jane Austen"),
        "a book leaf paints its author credit"
    );
    assert_eq!(
        row(&list.rows, "opds-book:book-anon").cells.subtitle,
        None,
        "a book that names no author paints no credit"
    );
}

/// Open the `G-I` band, the Le Guin row, and pick the book, as the window's own
/// acts report them to the destination's resolver.
fn open_and_pick(app: &mut App) {
    with_stub_gui(app, |core| {
        core.resolve_library_list(&GuiListAct::OpenCollection(Some(GuiRowKey::new(BAND_ROW))));
        core.resolve_library_list(&GuiListAct::Toggle(GuiRowKey::new(AUTHOR_ROW), true));
        core.resolve_library_list(&GuiListAct::Press(GuiRowKey::new(BOOK_ROW)));
    });
}

/// Restore `state` over `app`: the two launch phases a start runs, as a client
/// runs them.
fn restore_location(app: &mut App, state: &mbv_config::GuiLaunchState) -> bool {
    let GuiLaunchOpen::Opened(destination) = open_launch_destination(app, state) else {
        panic!("the presented destination opens");
    };
    restore_launch_collections(app, state, &destination)
}

/// Contract (PR #1166, change `add-opds-ebook-reader`, design D4; review fix,
/// finding 1): the band the tree has open saves under the launch file's `Books`
/// target with the author row as its one pick, and the picked book saves as its
/// row key — so a restart that restores the file before its catalog lands
/// reopens the band and the author row and fills the book with the page that
/// lands it.
#[test]
fn a_saved_band_author_and_book_come_back_after_a_restart() {
    let _guard = TestStateDirGuard::new();
    let mut source = books_app();
    open_and_pick(&mut source);

    let saved = with_stub_gui(&mut source, |core| core.gui_launch_state());
    let entry = saved
        .collections
        .iter()
        .find(|entry| entry.target == mbv_config::GuiLaunchCollectionTarget::Books)
        .expect("the open band and author row save");
    assert_eq!(entry.destination, mbv_config::TabIdentity::OpdsBooks);
    assert_eq!(entry.group_ids, [BAND_KEY]);
    assert_eq!(
        entry
            .picks
            .iter()
            .map(|pick| (pick.group_id.as_str(), pick.album_id.as_str()))
            .collect::<Vec<_>>(),
        [(BAND_KEY, AUTHOR_ROW)],
        "the author row saves as the band's one pick"
    );
    assert_eq!(
        saved
            .picks
            .iter()
            .find(|pick| pick.destination == mbv_config::TabIdentity::OpdsBooks)
            .map(|pick| pick.item_key.as_str()),
        Some(BOOK_ROW),
        "the picked book saves as the row key it paints"
    );

    mbv_config::save_gui_launch_state(&saved).expect("the snapshot is written");
    let loaded = mbv_config::load_gui_launch_state().expect("the snapshot is read");

    // The Client state belongs to one Client, so the fresh start begins with a
    // fresh one: every value must come from the file.
    stub_gui_state(|state| *state = crate::gui_core::GuiClientState::new(false));
    // A start restores the file before the walk lands a page, so the book pick
    // waits for the page that holds its book (change `add-opds-ebook-reader`,
    // review fix for PR #1166, finding 1).
    let mut restored = ready_books_app();
    assert!(
        restore_location(&mut restored, &loaded),
        "the saved location settles"
    );
    assert_eq!(
        restored.opds_catalog_selected(),
        Some("book-dispossessed"),
        "the saved book pick waits for the page that lands it"
    );
    restored.seed_opds_catalog_for_test(catalog());

    assert_eq!(
        stub_gui_state(|gui| gui.opds_open.saved_group()),
        Some(BAND_KEY.to_owned()),
        "the saved band reopens"
    );
    assert_eq!(
        stub_gui_state(|gui| gui.opds_open.saved_author().map(ToOwned::to_owned)),
        Some(AUTHOR_ROW.to_owned()),
        "the saved author row reopens"
    );
    assert_eq!(
        restored.opds_catalog_selected(),
        Some("book-dispossessed"),
        "the landed page keeps the pick it holds"
    );
    let list = painted_list(&mut restored);
    assert_eq!(
        list.open_seed.as_ref().map(GuiRowKey::as_str),
        Some(AUTHOR_ROW),
        "the frame seeds the deepest row the launch saved"
    );
    assert_eq!(
        list.selected.as_ref().map(GuiRowKey::as_str),
        Some(BOOK_ROW),
        "the frame fills the book the launch saved"
    );
}

/// Contract (PR #1166 review, finding 3: the load line belongs to a walk that
/// has landed no row): the Refresh that reloads the catalog in place keeps
/// painting the books it holds, with no load line over them, while the header's
/// refresh control still reports the walk in flight.
#[test]
fn a_refresh_paints_the_landed_books_and_no_load_line() {
    let _guard = TestStateDirGuard::new();
    let mut app = books_app();
    app.seed_opds_walk_page_out_for_test(true);

    let list = painted_list(&mut app);

    assert!(
        !list.rows.is_empty(),
        "the tree still paints the books the catalog holds"
    );
    assert_eq!(
        list.notice, None,
        "the landed rows cover the load line, which only an empty list paints"
    );
    assert!(
        with_stub_gui(&mut app, |core| core.gui_destination_refreshing()),
        "the header's refresh control reports the walk in flight"
    );
}
