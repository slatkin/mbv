//! The Audiobooks destination's neutral frames (`gui-component-architecture`
//! task 13.5, design D6 and D5): the identity a row keeps, the acts its
//! controls send back, and the chapter spans the window marks by playhead
//! position. The fixtures seed a stub `App` alone, so no Service, worker, or
//! mock transport runs.

use super::*;
use crate::bridge::frame::hero::{GuiHeroFactLabelFrame, GuiHeroMetaFrame};
use crate::gui_core::test_support::{gui_abs_select, with_stub_gui};
use mbv_client_core::App;
use mbv_client_core::SeededAbsBook;
use mbv_client_core::config::TestStateDirGuard;
use mbv_client_core::make_app_stub;

/// One seeded book of the catalog: `(id, title, author display, author sort
/// key, duration seconds)`, with no cover path.
fn book<'a>(
    id: &'a str,
    title: &'a str,
    author_display: Option<&'a str>,
    author_sort_key: &'a str,
    duration: f64,
) -> SeededAbsBook<'a> {
    (id, title, author_display, author_sort_key, duration, None)
}

/// The three-book catalog: two alphabetic surnames and one digit-led key, in
/// the catalog's own author-sort order.
fn lettered_books() -> [SeededAbsBook<'static>; 3] {
    [
        book(
            "book-a",
            "Austen's End",
            Some("Jane Austen"),
            "austen",
            7200.0,
        ),
        book(
            "book-b",
            "Bovary",
            Some("Gustave Flaubert"),
            "flaubert",
            5400.0,
        ),
        book("book-c", "99 Stories", Some("9 Tales"), "9th street", 600.0),
    ]
}

/// A stub `App` whose Audiobooks book library 0 holds `books`, with `chapters`
/// cached as the first book's detail.
fn books_app(books: &[SeededAbsBook<'_>], chapters: &[(usize, f64, f64, &str)]) -> App {
    let mut app = make_app_stub();
    app.seed_gui_abs_libraries_for_test();
    app.seed_gui_abs_books_for_test(0, books);
    if !chapters.is_empty() {
        app.seed_gui_abs_book_detail_for_test(0, books[0].0, chapters, &[]);
    }
    app
}

/// The Audiobooks section's neutral frames over `app`.
fn section_of(app: &mut App) -> GuiLibrarySection {
    with_stub_gui(app, |core| section(core, 0, Some("Audiobooks")))
}

/// The Audiobooks section's neutral frames once `book_id` is picked: no book is
/// picked on open, so the Hero paints only after a pick.
fn picked_section_of(app: &mut App, book_id: &str) -> GuiLibrarySection {
    gui_abs_select(app, 0, book_id);
    section_of(app)
}

/// The text of each Hero meta entry, in paint order: the entry's segments
/// joined.
fn meta_text(meta: &[GuiHeroMetaFrame]) -> Vec<String> {
    meta.iter()
        .map(|entry| {
            entry
                .segments
                .iter()
                .map(|segment| segment.text.as_str())
                .collect()
        })
        .collect()
}

/// The two-chapter detail every chapter fixture seeds.
fn chapters() -> [(usize, f64, f64, &'static str); 2] {
    [
        (1, 0.0, 1800.0, "Chapter One"),
        (2, 1800.0, 3600.0, "Chapter Two"),
    ]
}

/// One book playing at the playhead, as the Owner's active item leaves it.
fn adopt_playing_book(app: &mut App, book_id: &str) {
    app.adopt_playing_queue_items_with_active_for_test(
        vec![mbv_queue::QueueItem::Audiobookshelf(
            mbv_queue::AudiobookshelfItem::Book(mbv_queue::AudiobookshelfBookQueueItem {
                library_item_id: book_id.into(),
                title: book_id.into(),
                author: None,
                duration_ticks: None,
                position_ticks: 0,
                played: false,
                is_finished: false,
                cover_path: None,
            }),
        )],
        0,
        0,
    );
    app.edit_player_status_for_test(|status| {
        status.active = true;
        status.current_idx = 0;
    });
}

/// The book Hero's body as its Chapters Workspace list.
fn chapters_body(hero: GuiHeroFrame) -> GuiListFrame {
    let GuiHeroBodyFrame::Workspace(body) = hero.body else {
        panic!("the book Hero paints its Chapters body");
    };
    body
}

/// The chapter spans the Hero's body carries while `book_id` plays.
fn chapter_spans(book_id: &str) -> Vec<Option<GuiRowSpanFrame>> {
    let _guard = TestStateDirGuard::new();
    let mut app = books_app(&lettered_books(), &chapters());
    adopt_playing_book(&mut app, book_id);

    let hero = picked_section_of(&mut app, "book-a")
        .hero
        .expect("the book Hero paints");

    chapters_body(hero)
        .rows
        .iter()
        .map(|row| row.span)
        .collect()
}

/// The list's row keyed `key`.
fn row<'a>(list: &'a GuiListFrame, key: &str) -> &'a GuiListRowFrame {
    list.rows
        .iter()
        .find(|row| row.key.as_str() == key)
        .expect("the list paints the row")
}

/// The text of each Fact cell of `row`, in column order: `None` for an empty
/// cell.
fn column_texts(row: &GuiListRowFrame) -> Vec<Option<&str>> {
    row.columns
        .iter()
        .map(|cell| cell.as_ref().map(|cell| cell.text.as_str()))
        .collect()
}

/// Contract (gui-library-first-layout design D8): the book list names the
/// Duration, Narrator, and Genre columns and fills each from the catalog record
/// — the duration in the TUI's gutter form — while the author stays the
/// subtitle. A book that holds no fact keeps its cell empty without shifting
/// the others, no fact rides the trailing text, and the catalog's cleaned
/// description is the row's description line.
#[test]
fn the_book_rows_fill_the_duration_narrator_and_genre_columns() {
    let _guard = TestStateDirGuard::new();
    let mut app = books_app(&lettered_books(), &chapters());
    app.edit_audiobookshelf_book_state_for_test(0, |state| {
        let book = &mut state.books[0];
        book.narrator = Some("Anna Fields".into());
        book.genres = vec!["Classics".into(), String::new(), "Fiction".into()];
        book.description = Some("A novel of manners. https://example.test/x".into());
    });

    let list = section_of(&mut app).list;

    assert_eq!(
        list.header.columns,
        [
            GuiFactColumn::Duration,
            GuiFactColumn::Narrator,
            GuiFactColumn::Genre
        ],
        "the book list names the duration, narrator, and genre columns"
    );
    let filled = row(&list, "book-a");
    assert_eq!(
        column_texts(filled),
        [Some("2:00"), Some("Anna Fields"), Some("Classics/Fiction")],
        "the catalog's own facts fill one cell each"
    );
    assert_eq!(
        filled.columns[0].as_ref().map(|cell| cell.kind),
        Some(GuiMetaKindFrame::Time),
        "the duration cell keeps the gutter's time type"
    );
    assert_eq!(
        filled.cells.subtitle.as_deref(),
        Some("Jane Austen"),
        "the author stays the row's subtitle"
    );
    assert!(
        filled.cells.trailing.is_none(),
        "the duration no longer rides the trailing text"
    );
    assert_eq!(
        filled.description.as_deref(),
        Some("A novel of manners."),
        "the catalog's cleaned description is the row's description"
    );
    let sparse = row(&list, "book-b");
    assert_eq!(
        column_texts(sparse),
        [Some("1:30"), None, None],
        "a book with no narrator or genre keeps those cells empty"
    );
    assert!(
        sparse.description.is_none(),
        "a book with no description fills no description line"
    );
}

/// Contract (design D6, D5): a book row is keyed by the book's stable
/// `library_item_id`, and a chapter row by the chapter's stable Service
/// discriminator, the value a chapter command names.
#[test]
fn the_book_rows_are_keyed_by_the_book_and_the_chapter_rows_by_the_chapter() {
    let _guard = TestStateDirGuard::new();
    let mut app = books_app(&lettered_books(), &chapters());

    let section = picked_section_of(&mut app, "book-a");
    let book_keys: Vec<String> = section
        .list
        .rows
        .iter()
        .filter(|row| row.role == GuiRowRole::Leaf)
        .map(|row| row.key.as_str().to_owned())
        .collect();
    let hero = section.hero.expect("the book Hero paints");
    let chapter_keys: Vec<String> = chapters_body(hero)
        .rows
        .iter()
        .map(|row| row.key.as_str().to_owned())
        .collect();

    assert_eq!(book_keys, ["book-a", "book-b", "book-c"]);
    assert_eq!(chapter_keys, ["1", "2"]);
}

/// Contract (design D6, D5): a book row's controls send Play and Enqueue, and
/// a chapter row's control sends Play alone — the ids the core resolves.
#[test]
fn a_book_row_offers_play_and_enqueue_and_a_chapter_row_offers_play_alone() {
    let _guard = TestStateDirGuard::new();
    let mut app = books_app(&lettered_books(), &chapters());

    let section = picked_section_of(&mut app, "book-a");
    let book_row = &section.list.rows[1];
    let hero = section.hero.expect("the book Hero paints");
    let chapter_row = &chapters_body(hero).rows[0];

    assert_eq!(
        book_row.hover_actions.actions,
        vec![GuiRowActionId::Play, GuiRowActionId::Enqueue]
    );
    assert_eq!(
        chapter_row.hover_actions.actions,
        vec![GuiRowActionId::Play]
    );
}

/// Contract (design D5): a chapter row carries its span exactly while the
/// Hero's own book plays at the playhead; a playhead on another book leaves
/// every span empty, because the mark names the Hero's book alone.
#[test]
fn the_chapter_spans_follow_the_book_at_the_playhead() {
    let tick = mbv_emby_model::TICKS_PER_SECOND;

    assert_eq!(
        chapter_spans("book-a"),
        [
            Some(GuiRowSpanFrame {
                start_ticks: 0,
                end_ticks: 1800 * tick,
            }),
            Some(GuiRowSpanFrame {
                start_ticks: 1800 * tick,
                end_ticks: 3600 * tick,
            }),
        ]
    );
    assert_eq!(chapter_spans("book-b"), [None, None]);
}

/// Contract (design D3, D6): the selected book's Hero titles itself with the
/// book's own name, and its meta line carries the book's own short facts alone
/// — a book has no larger unit — while the author stays a labelled row.
#[test]
fn the_book_hero_titles_the_book_and_carries_no_larger_unit() {
    let _guard = TestStateDirGuard::new();
    let mut app = books_app(&lettered_books(), &chapters());

    let hero = picked_section_of(&mut app, "book-a")
        .hero
        .expect("the book Hero paints");

    assert_eq!(
        hero.title, "Austen's End",
        "the book's own name is the title"
    );
    assert!(
        !hero.title_link,
        "an Audiobooks Hero names no library place, so no title is a link"
    );
    // The pill reads the duration the book producer derives, which a landed
    // detail supplies: the seeded chapters end at 3600 s, so the catalog's own
    // 7200 s never reaches the Hero's facts.
    assert_eq!(
        meta_text(&hero.meta),
        ["01:00:00".to_owned()],
        "the book's own duration is its whole meta line"
    );
    assert_eq!(
        hero.rows
            .iter()
            .map(|row| row.label)
            .collect::<Vec<GuiHeroFactLabelFrame>>(),
        [GuiHeroFactLabelFrame::Author],
        "the author stays a label-and-value row, never a meta entry"
    );
}
