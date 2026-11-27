//! Tests of the Audiobooks destination's neutral frames
//! (`gui-component-architecture` design D6 and D5, task 2.7): the book list
//! becomes one `GuiListFrame` with a row per role it emits and its A to Z rail,
//! and the selected book becomes one `GuiHeroFrame` whose body is its chapters
//! Workspace. The tests read the frames the projection mints from `App` data,
//! so they guard the mapping and not a hand-built frame.

use super::*;
use crate::bridge::frame::hero::{GuiHeroBodyFrame, GuiHeroFrame};
use crate::bridge::frame::library::{
    GuiAudiobooksDetail, GuiAudiobooksList, GuiDestinationList, GuiLibraryDetail,
};
use crate::bridge::frame::list::{
    GuiListFrame, GuiListHeadingFrame, GuiListRowFrame, GuiMetaKindFrame, GuiMetaSegmentFrame,
    GuiRowActionId, GuiRowKey, GuiRowMediaKind, GuiRowRole, GuiRowSpanFrame, GuiRowThumbFrame,
};

/// The two books every list frame test reads, in the catalog's author-sort
/// order, each with no cover: `(id, title, author display, author sort key,
/// duration seconds, cover)`.
fn two_books() -> App {
    let mut app = abs_app();
    app.seed_gui_abs_books_for_test(
        0,
        &[
            (
                "book-a",
                "Austen's End",
                Some("Jane Austen"),
                "austen",
                7200.0,
                None,
            ),
            (
                "book-b",
                "Bovary",
                Some("Gustave Flaubert"),
                "flaubert",
                5400.0,
                None,
            ),
        ],
    );
    app
}

/// The two books with the first book's chapters cached: the detail a landed
/// chapter fetch leaves.
fn two_chapters() -> App {
    let mut app = two_books();
    app.seed_gui_abs_book_detail_for_test(
        0,
        "book-a",
        &[
            (1, 0.0, 1800.0, "Chapter One"),
            (2, 1800.0, 3600.0, "Chapter Two"),
        ],
        &[],
    );
    app
}

/// The book list's neutral frame over `app`'s projection, as the neutral
/// section carries it.
fn list_frame(app: &mut App) -> GuiListFrame {
    GuiAudiobooksList::from_projection(0, &gui_audiobooks_projection(app, 0)).list_frame()
}

/// The selected book's neutral Hero over `app`'s projection, as the neutral
/// section carries it.
fn hero_frame(app: &mut App) -> GuiHeroFrame {
    GuiAudiobooksDetail::from_projection(&gui_audiobooks_projection(app, 0))
        .hero_frame()
        .expect("the first book has a Hero")
}

/// The row `key` names, in paint order.
fn row<'a>(frame: &'a GuiListFrame, key: &str) -> &'a GuiListRowFrame {
    frame
        .rows
        .iter()
        .find(|row| row.key.as_str() == key)
        .unwrap_or_else(|| panic!("the list holds no row {key}"))
}

/// The body list of `hero`, which the book Hero always carries.
fn workspace_body(hero: &GuiHeroFrame) -> &GuiListFrame {
    let GuiHeroBodyFrame::Workspace(body) = &hero.body else {
        panic!("the book Hero paints a Workspace body");
    };
    body
}

/// A letter heading above the first book of its letter (design D6): a
/// `Heading` row that paints no press, and the rail's anchor for that letter.
#[test]
fn the_book_list_heads_each_letter_with_a_heading_row() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = two_books();

    let frame = list_frame(&mut app);

    let heading = row(&frame, "abs-letter:A");
    assert_eq!(heading.role, GuiRowRole::Heading);
    assert_eq!(heading.cells.title, "A");
    assert_eq!(heading.hover_actions.actions, Vec::new());
    assert!(!heading.expandable);
    let letters = frame.letters.as_ref().expect("the book list paints a rail");
    let anchored: Vec<(char, Option<&str>)> = letters
        .letters
        .iter()
        .filter(|letter| letter.letter == 'A' || letter.letter == 'F')
        .map(|letter| (letter.letter, letter.first.as_ref().map(GuiRowKey::as_str)))
        .collect();
    assert_eq!(
        anchored,
        [('A', Some("book-a")), ('F', Some("book-b"))],
        "each letter anchors on the first book under it, by the author sort key"
    );
}

/// A book row (design D6): a flat `Leaf` at depth zero, whose author credit
/// paints the subtitle, whose duration paints the trailing cell as a time, and
/// whose hover offers play and enqueue. A book carries no play state and is
/// never the playing row.
#[test]
fn the_book_list_leaves_each_book() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = two_books();

    let frame = list_frame(&mut app);

    let book = row(&frame, "book-a");
    assert_eq!(book.role, GuiRowRole::Leaf);
    assert_eq!(book.depth, 0);
    assert_eq!(book.cells.title, "Austen's End");
    assert_eq!(book.cells.subtitle.as_deref(), Some("Jane Austen"));
    assert_eq!(
        book.cells.trailing,
        Some(GuiMetaSegmentFrame {
            text: "2:00".to_owned(),
            kind: GuiMetaKindFrame::Time,
        })
    );
    assert_eq!(book.play, None, "a book carries no play state");
    assert!(!book.playing);
    assert_eq!(book.span, None);
    assert_eq!(
        book.art,
        Some(GuiRowThumbFrame::NoSource(GuiRowMediaKind::Audio)),
        "a book with no cover path declares no art source"
    );
    assert!(!book.expandable);
    assert_eq!(
        book.hover_actions.actions,
        vec![GuiRowActionId::Play, GuiRowActionId::Enqueue],
        "a book is no collection, so it offers no shuffle"
    );
}

/// The book Hero's body (design D5): the book's chapters as one Workspace
/// list, whose header names the table, whose rows carry the chapter
/// discriminator as their number and key, and whose hover offers play alone.
#[test]
fn the_book_hero_body_is_its_chapters() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = two_chapters();

    let hero = hero_frame(&mut app);

    let body = workspace_body(&hero);
    assert_eq!(
        body.header.heading,
        GuiListHeadingFrame::Title("Chapters".to_owned())
    );
    let rows: Vec<(Option<&str>, &str, Option<&str>)> = body
        .rows
        .iter()
        .map(|row| {
            (
                row.cells.number.as_deref(),
                row.cells.title.as_str(),
                row.cells.trailing.as_ref().map(|cell| cell.text.as_str()),
            )
        })
        .collect();
    assert_eq!(
        rows,
        [
            (Some("1"), "Chapter One", Some("30:00")),
            (Some("2"), "Chapter Two", Some("30:00")),
        ]
    );
    let chapter = row(body, "1");
    assert_eq!(chapter.role, GuiRowRole::Leaf);
    assert_eq!(chapter.play, None, "a chapter carries no play state");
    assert!(!chapter.playing);
    assert_eq!(
        chapter.span, None,
        "a book that does not play carries no span"
    );
    assert_eq!(
        chapter.hover_actions.actions,
        vec![GuiRowActionId::Play],
        "a chapter enqueues nothing"
    );
}

/// The chapter rows' spans (design D5): while the Hero's book plays at the
/// playhead, each chapter row carries the span the window compares its
/// predicted position against, and the projection leaves the mark to the
/// window.
#[test]
fn the_playing_books_chapters_carry_their_spans() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = two_chapters();
    app.adopt_playing_queue_items_with_active_for_test(
        vec![mbv_queue::QueueItem::Audiobookshelf(
            mbv_queue::AudiobookshelfItem::Book(mbv_queue::AudiobookshelfBookQueueItem {
                library_item_id: "book-a".into(),
                title: "Austen's End".into(),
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

    let hero = hero_frame(&mut app);

    let body = workspace_body(&hero);
    let second = mbv_emby_model::seconds_to_ticks(1800.0);
    let third = mbv_emby_model::seconds_to_ticks(3600.0);
    let spans: Vec<Option<GuiRowSpanFrame>> = body.rows.iter().map(|row| row.span).collect();
    assert_eq!(
        spans,
        [
            Some(GuiRowSpanFrame {
                start_ticks: 0,
                end_ticks: second,
            }),
            Some(GuiRowSpanFrame {
                start_ticks: second,
                end_ticks: third,
            }),
        ]
    );
    assert!(
        body.rows.iter().all(|row| !row.playing),
        "the window's position picks the playing chapter, not the projection"
    );
}

/// Switching to Audiobooks sends its list and Hero frames (task 2.12): the
/// neutral Library section carries the book list and the selected book's
/// chapters Hero.
#[test]
fn switching_to_audiobooks_sends_its_list_and_hero_frames() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = two_chapters();

    let (neutral, GuiDestinationList::Audiobooks(list), GuiLibraryDetail::Audiobooks(detail)) =
        neutral_library_pass(&mut app)
    else {
        panic!("the active destination is Audiobooks");
    };

    assert_eq!(neutral.list, list.list_frame());
    assert_eq!(neutral.hero, detail.hero_frame());
}
