//! The Audiobooks destination's neutral frames (`gui-component-architecture`
//! task 13.5, design D6 and D5): the flat book list with its letter headings
//! and A to Z rail, the book row's cells and controls, the book Hero with its
//! facts and actions, and the Chapters Workspace body with the chapter spans
//! the window marks by playhead position. The fixtures seed a stub `App`
//! alone, so no Service, worker, or mock transport runs.

use super::*;
use crate::bridge::frame::hero::{GuiHeroFactLabelFrame, GuiHeroFactRowFrame};
use crate::gui_core::test_support::with_stub_gui;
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

/// The first row key the rail anchors `letter` on, if any painted row carries
/// it.
fn rail_anchor(list: &GuiListFrame, letter: char) -> Option<&str> {
    list.letters
        .as_ref()?
        .letters
        .iter()
        .find(|entry| entry.letter == letter)
        .and_then(|entry| entry.first.as_ref())
        .map(GuiRowKey::as_str)
}

/// The book Hero's body as its Chapters Workspace list.
fn chapters_body(hero: GuiHeroFrame) -> GuiListFrame {
    let GuiHeroBodyFrame::Workspace(body) = hero.body else {
        panic!("the book Hero paints its Chapters body");
    };
    body
}

/// Contract (design D6): the book list is flat and emits a `Heading` row before
/// the first book of each letter, then that letter's book `Leaf` rows at depth
/// zero, each keyed by the book's stable `library_item_id`.
#[test]
fn the_book_list_emits_a_letter_heading_before_each_letters_first_book() {
    let _guard = TestStateDirGuard::new();
    let mut app = books_app(&lettered_books(), &[]);

    let list = section_of(&mut app).list;

    assert_eq!(list.shape, GuiListShape::Flat);
    assert_eq!(list.id.to_string(), "audiobooks:0");
    let rows: Vec<(&str, GuiRowRole, usize)> = list
        .rows
        .iter()
        .map(|row| (row.key.as_str(), row.role, row.depth))
        .collect();
    assert_eq!(
        rows,
        [
            ("abs-letter:A", GuiRowRole::Heading, 0),
            ("book-a", GuiRowRole::Leaf, 0),
            ("abs-letter:F", GuiRowRole::Heading, 0),
            ("book-b", GuiRowRole::Leaf, 0),
            ("abs-letter:#", GuiRowRole::Heading, 0),
            ("book-c", GuiRowRole::Leaf, 0),
        ],
        "one heading per letter group, then its books in catalog order"
    );
}

/// Contract (design D6): a book row carries the author credit as its subtitle
/// and its duration as a time-typed trailing cell.
#[test]
fn a_book_row_carries_the_author_credit_and_the_duration_as_a_time() {
    let _guard = TestStateDirGuard::new();
    let mut app = books_app(&lettered_books(), &[]);

    let list = section_of(&mut app).list;

    let row = &list.rows[1];
    assert_eq!(row.cells.title, "Austen's End");
    assert_eq!(
        row.cells.subtitle.as_deref(),
        Some("Jane Austen"),
        "the author credit is the row's subtitle"
    );
    assert_eq!(
        row.cells.trailing,
        Some(GuiMetaSegmentFrame {
            text: "2:00".to_owned(),
            kind: GuiMetaKindFrame::Time,
        }),
        "the duration paints as a time-typed trailing cell"
    );
    assert_eq!(row.cells.number, None, "a book row paints no number cell");
}

/// Contract (design D6): a book row offers Play and Enqueue alone — a book is
/// no collection — and carries no play state, no span, and no open control.
#[test]
fn a_book_row_offers_play_and_enqueue_and_paints_no_play_state() {
    let _guard = TestStateDirGuard::new();
    let mut app = books_app(&lettered_books(), &[]);

    let list = section_of(&mut app).list;

    let row = &list.rows[1];
    assert_eq!(
        row.hover_actions.actions,
        vec![GuiRowActionId::Play, GuiRowActionId::Enqueue],
        "a book offers play and enqueue, never shuffle or a toggle"
    );
    assert!(!row.hover_actions.toggle, "a book opens no children");
    assert_eq!(row.play, None, "a book row carries no play state");
    assert!(!row.playing, "a book row is never the playing row");
    assert_eq!(row.span, None, "a book row carries no timeline span");
    assert!(!row.expandable, "a book is a flat leaf");
    assert!(row.art.is_some(), "a book row carries its cover thumb");
}

/// Contract (design D6): the list paints the A to Z rail and anchors each
/// letter on the first book under it; a `#` group stays off the rail.
#[test]
fn the_book_list_anchors_each_rail_letter_on_its_first_book() {
    let _guard = TestStateDirGuard::new();
    let mut app = books_app(&lettered_books(), &[]);

    let list = section_of(&mut app).list;

    let letters = list.letters.as_ref().expect("the books paint a rail");
    assert_eq!(letters.letters.len(), 26, "the rail spans A to Z");
    assert_eq!(rail_anchor(&list, 'A'), Some("book-a"));
    assert_eq!(rail_anchor(&list, 'F'), Some("book-b"));
    assert_eq!(rail_anchor(&list, 'B'), None, "no book starts with B");
}

/// Contract (design D5): the book Hero's header carries the book's title and
/// its fact pills, its detail block carries the labelled fact rows, its art box
/// is the portrait cover, and its action row is Play then Enqueue. Audiobooks
/// has no cast and no favourite heart.
#[test]
fn the_book_hero_frame_carries_its_facts_and_its_actions() {
    let _guard = TestStateDirGuard::new();
    let mut app = books_app(&lettered_books(), &chapters());

    let hero = section_of(&mut app).hero.expect("the book Hero paints");

    assert_eq!(hero.header.title, "Austen's End");
    let pills: Vec<String> = hero
        .header
        .pills
        .iter()
        .map(|pill| pill.segments.iter().map(|s| s.text.as_str()).collect())
        .collect();
    assert_eq!(pills, ["01:00:00"], "the book's duration is its one pill");
    assert_eq!(hero.detail.label, "Austen's End");
    assert_eq!(
        hero.detail.name, None,
        "a book is its own largest unit, so no name line paints"
    );
    assert_eq!(
        hero.detail.rows,
        vec![GuiHeroFactRowFrame {
            label: GuiHeroFactLabelFrame::Author,
            value: vec![GuiMetaSegmentFrame {
                text: "Jane Austen".to_owned(),
                kind: GuiMetaKindFrame::Plain,
            }],
        }],
        "the author is the Hero's one labelled fact row"
    );
    assert_eq!(
        hero.art_shape,
        GuiArtShapeFrame::Portrait,
        "a book cover is the portrait box"
    );
    let actions: Vec<&str> = hero.actions.iter().map(|a| a.id.as_str()).collect();
    assert_eq!(actions, ["play", "enqueue"]);
    assert!(hero.cast.is_empty(), "no Audiobooks item carries a cast");
    assert_eq!(hero.favourite, None, "a book has no favourite heart");
}

/// Contract (design D5, D6): the book Hero's body is one Chapters Workspace
/// whose rows are the book's chapters at depth zero, keyed and numbered by the
/// stable Service discriminator, with their durations as time-typed trailing
/// cells and Play alone as their hover control.
#[test]
fn the_book_hero_body_is_the_chapters_workspace() {
    let _guard = TestStateDirGuard::new();
    let mut app = books_app(&lettered_books(), &chapters());

    let hero = section_of(&mut app).hero.expect("the book Hero paints");

    let body = chapters_body(hero);
    assert_eq!(
        body.id.to_string(),
        "abs-hero:book-a",
        "the Chapters list is one instance per book"
    );
    assert_eq!(body.shape, GuiListShape::Flat);
    assert_eq!(
        body.header.heading,
        GuiListHeadingFrame::Title("Chapters".to_owned())
    );
    let keys: Vec<&str> = body.rows.iter().map(|row| row.key.as_str()).collect();
    assert_eq!(
        keys,
        ["1", "2"],
        "the body keys its rows by the chapter's Service discriminator"
    );
    let numbers: Vec<Option<&str>> = body
        .rows
        .iter()
        .map(|row| row.cells.number.as_deref())
        .collect();
    assert_eq!(numbers, [Some("1"), Some("2")]);
    assert_eq!(body.rows[0].cells.title, "Chapter One");
    assert_eq!(
        body.rows[1].cells.trailing,
        Some(GuiMetaSegmentFrame {
            text: "30:00".to_owned(),
            kind: GuiMetaKindFrame::Time,
        })
    );
    assert_eq!(
        body.rows[0].hover_actions.actions,
        vec![GuiRowActionId::Play],
        "a chapter plays and enqueues nothing"
    );
    assert!(
        body.notice.is_none(),
        "a landed detail paints no loading notice"
    );
}

/// Contract (design D5): while the Hero's book plays at the playhead, every
/// chapter row carries its span and no row carries the playing mark — the
/// window marks the row whose span holds the position.
#[test]
fn the_chapter_rows_carry_their_spans_while_the_hero_book_plays() {
    let _guard = TestStateDirGuard::new();
    let mut app = books_app(&lettered_books(), &chapters());
    adopt_playing_book(&mut app, "book-a");

    let hero = section_of(&mut app).hero.expect("the book Hero paints");

    let body = chapters_body(hero);
    assert_eq!(
        body.rows[0].span,
        Some(GuiRowSpanFrame {
            start_ticks: 0,
            end_ticks: 1800 * mbv_emby_model::TICKS_PER_SECOND,
        })
    );
    assert_eq!(
        body.rows[1].span,
        Some(GuiRowSpanFrame {
            start_ticks: 1800 * mbv_emby_model::TICKS_PER_SECOND,
            end_ticks: 3600 * mbv_emby_model::TICKS_PER_SECOND,
        })
    );
    assert!(
        !body.rows[0].playing && !body.rows[1].playing,
        "the position picks the mark, so no chapter row carries the playing flag"
    );
}

/// Contract (design D5): a playhead on another book leaves the Hero's chapter
/// spans empty, because the mark names the Hero's book alone.
#[test]
fn another_books_playhead_leaves_the_chapter_spans_empty() {
    let _guard = TestStateDirGuard::new();
    let mut app = books_app(&lettered_books(), &chapters());
    adopt_playing_book(&mut app, "book-b");

    let hero = section_of(&mut app).hero.expect("the book Hero paints");

    let body = chapters_body(hero);
    assert!(
        body.rows.iter().all(|row| row.span.is_none()),
        "a chapter carries a span only while the Hero's own book plays"
    );
}
