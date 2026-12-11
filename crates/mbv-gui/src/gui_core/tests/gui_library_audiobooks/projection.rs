//! The GUI Library Audiobooks projection's tests (add-gui-library-panel
//! design D12, row 9.1): the book list's rows, letters, and default pick,
//! the book Hero's facts and its chapter Workspace (the `Part N` fallback
//! and the chapter spans), and the play, chapter, select,
//! and queue commands through the Owner's Audiobookshelf admission. The
//! row, hero, and activation rules are the TUI's own. The Audiobookshelf
//! boundary is the lib event channel, so no request leaves the process.

use super::*;
use mbv_ui_msg::QueueInsertAt;

/// A book with its author facts, as the projection's helper seeds them:
/// `(id, title, author display, author sort key, duration seconds, cover)`.
fn authored_book<'a>(
    id: &'a str,
    title: &'a str,
    author_display: Option<&'a str>,
    author_sort_key: &'a str,
    duration: f64,
) -> (
    &'a str,
    &'a str,
    Option<&'a str>,
    &'a str,
    f64,
    Option<&'a str>,
) {
    (id, title, author_display, author_sort_key, duration, None)
}

/// A stub `App` whose book library 0 holds `books` already in the TUI's
/// author-sort order, with `chapters` and `files` cached for the first book
/// and `progress` seeded when `progress_seconds` is some. The first book is
/// picked, because the Hero paints only for a picked book.
fn projection_app(
    books: &[mbv_client_core::SeededAbsBook<'_>],
    chapters: &[(usize, f64, f64, &str)],
    files: &[(usize, f64)],
    progress_seconds: Option<f64>,
) -> App {
    let mut app = abs_app();
    app.seed_gui_abs_books_for_test(0, books);
    if !chapters.is_empty() || !files.is_empty() {
        app.seed_gui_abs_book_detail_for_test(0, books[0].0, chapters, files);
    }
    if let Some(seconds) = progress_seconds {
        app.seed_gui_abs_book_progress_for_test(0, books[0].0, seconds, false);
    }
    let first = books[0].0.to_owned();
    crate::gui_core::test_support::stub_gui_state(|gui| {
        gui.abs_libs.entry(0).or_default().picked_book = Some(first);
    });
    app
}

/// The projection carries the book rows in the TUI's author-sort order with
/// their rail letters and the pick (row 9.1, contract a): the rows
/// are the catalog's in its stored order, the letter is the author sort
/// key's first letter (`#` for a digit-led surname), the author credit is
/// the row's subtitle, the duration gutter rides, and the picked book is the
/// Hero's.
#[test]
fn the_projection_carries_the_rows_letters_and_the_pick() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = projection_app(
        &[
            authored_book(
                "book-a",
                "Austen's End",
                Some("Jane Austen"),
                "austen",
                7200.0,
            ),
            authored_book(
                "book-b",
                "Bovary",
                Some("Gustave Flaubert"),
                "flaubert",
                5400.0,
            ),
            authored_book("book-c", "99 Stories", Some("9 Tales"), "9th street", 600.0),
        ],
        &[],
        &[],
        None,
    );

    let projection = crate::gui_core::test_support::gui_audiobooks_projection(&mut app, 0);

    let ids: Vec<&str> = projection.rows.iter().map(|row| row.id.as_str()).collect();
    assert_eq!(
        ids,
        ["book-a", "book-b", "book-c"],
        "the rows are the catalog"
    );
    let letters: Vec<char> = projection
        .rows
        .iter()
        .filter_map(|row| row.sort_letter)
        .collect();
    assert_eq!(
        letters,
        ['A', 'F', '#'],
        "the rail letters read the author sort keys"
    );
    assert_eq!(
        projection.rows[0].subtitle.as_deref(),
        Some("Jane Austen"),
        "the author credit rides the row's subtitle"
    );
    assert_eq!(
        projection.rows[0].duration, "2:00",
        "the duration gutter rides"
    );
    assert!(!projection.loading && !projection.failed);
    assert_eq!(
        projection.selected.as_deref(),
        Some("book-a"),
        "the picked book is the Hero's"
    );
}

/// The book Hero projects the D1 builder's facts and the chapter Workspace
/// (row 9.1, contract a; gui-hero-design-polish design D1): the duration
/// pill over the Author row, the portrait art shape, and the chapter rows
/// in the TUI's order with their durations. No progress row rides — the
/// Hero paints no playback progress.
#[test]
fn the_book_hero_projects_the_d1_facts_and_the_chapter_workspace() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = projection_app(
        &[authored_book(
            "book-a",
            "Austen's End",
            Some("Jane Austen"),
            "austen",
            7200.0,
        )],
        &[
            (1, 0.0, 1800.0, "Chapter One"),
            (2, 1800.0, 3600.0, "Chapter Two"),
        ],
        &[],
        Some(1800.0),
    );

    let projection = crate::gui_core::test_support::gui_audiobooks_projection(&mut app, 0);

    let hero = projection.hero.expect("the Hero paints");
    assert_eq!(hero.title, "Austen's End");
    assert_eq!(
        pill_texts(&hero.facts),
        vec!["01:00:00"],
        "the chapters' span is the one pill"
    );
    assert_eq!(
        row_texts(&hero.facts),
        vec![(GuiHeroFactLabel::Author, "Jane Austen".to_owned())],
        "the author is the one row"
    );
    assert_eq!(
        hero.art_shape,
        GuiArtShape::Portrait,
        "the cover is portrait"
    );
    assert!(hero.art.is_none(), "no cover path declares no art source");
    assert!(
        !projection.workspace_loading,
        "the seeded detail has landed"
    );
    let workspace = hero
        .workspace
        .expect("the seeded detail holds the Workspace");
    let titles: Vec<&str> = workspace
        .rows
        .iter()
        .map(|row| row.title.as_str())
        .collect();
    assert_eq!(titles, ["Chapter One", "Chapter Two"]);
    assert_eq!(
        workspace.rows[0].chapter, 1,
        "the discriminator is the chapter id"
    );
    assert_eq!(workspace.rows[0].duration, "30:00");
    // The span rides in ticks (design D5): the window marks the row whose
    // span holds the playhead position.
    assert_eq!(workspace.rows[0].start_ticks, 0);
    assert_eq!(
        workspace.rows[0].end_ticks,
        1800 * mbv_emby_model::TICKS_PER_SECOND
    );
    assert_eq!(
        workspace.rows[1].start_ticks,
        1800 * mbv_emby_model::TICKS_PER_SECOND
    );
    assert_eq!(
        workspace.rows[1].end_ticks,
        3600 * mbv_emby_model::TICKS_PER_SECOND
    );
}

/// A chapter's row duration is the chapter's own span, not its absolute end
/// on the merged timeline (row 9.1, contract a; review of unit 9.1): the
/// TUI's chapter row paints `end - start`, so a chapter that starts after
/// zero paints its 20-minute span, not the 2h20m end position.
#[test]
fn a_chapter_row_paints_its_own_span_not_its_absolute_end() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = projection_app(
        &[authored_book(
            "book-a",
            "Austen's End",
            None,
            "austen",
            8400.0,
        )],
        &[
            (1, 0.0, 7200.0, "Chapter One"),
            (2, 7200.0, 8400.0, "Chapter Two"),
        ],
        &[],
        None,
    );

    let projection = crate::gui_core::test_support::gui_audiobooks_projection(&mut app, 0);

    let workspace = projection
        .hero
        .and_then(|hero| hero.workspace)
        .expect("the seeded detail holds the Workspace");
    assert_eq!(
        workspace.rows[1].duration, "20:00",
        "the chapter row paints end - start, not the absolute end"
    );
}

/// The Workspace falls back to the `Part N` rows over the audio files when
/// the book holds no chapters (row 9.1, contract a), and no `Part N` row
/// ever carries the current mark.
#[test]
fn the_workspace_falls_back_to_part_rows_without_chapters() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = projection_app(
        &[authored_book(
            "book-a",
            "Austen's End",
            None,
            "austen",
            7200.0,
        )],
        &[],
        &[(0, 3600.0), (1, 3600.0)],
        None,
    );

    let projection = crate::gui_core::test_support::gui_audiobooks_projection(&mut app, 0);

    let workspace = projection
        .hero
        .and_then(|hero| hero.workspace)
        .expect("the seeded detail holds the Workspace");
    let titles: Vec<&str> = workspace
        .rows
        .iter()
        .map(|row| row.title.as_str())
        .collect();
    assert_eq!(
        titles,
        ["Part 0", "Part 1"],
        "the audio files are the fallback rows"
    );
    assert_eq!(
        workspace.rows[0].chapter, 0,
        "the discriminator is the file index"
    );
    assert_eq!(workspace.rows[0].duration, "1:00");
    // An audio-part row carries no span (design D5): the window marks the
    // row whose span holds the position, and an empty span never holds one —
    // the TUI's part rows never light either.
    assert_eq!(workspace.rows[0].start_ticks, 0);
    assert_eq!(workspace.rows[0].end_ticks, 0);
}

/// The playing book rides the projection (design D5, D3 rule 4): the
/// Owner's active item is the book, so the projection's `playing_book_id`
/// names it, and the window marks the chapter row whose span holds the
/// position while the Hero's book is that one.
#[test]
fn the_playing_book_rides_the_projection() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = projection_app(
        &[authored_book(
            "book-a",
            "Austen's End",
            None,
            "austen",
            7200.0,
        )],
        &[
            (1, 0.0, 1800.0, "Chapter One"),
            (2, 1800.0, 3600.0, "Chapter Two"),
        ],
        &[],
        None,
    );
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
    app.edit_player_status_for_test(|status| {
        status.active = true;
        status.current_idx = 0;
        status.position_ticks = mbv_emby_model::seconds_to_ticks(2000.0);
    });

    let projection = crate::gui_core::test_support::gui_audiobooks_projection(&mut app, 0);

    assert_eq!(
        projection.playing_book_id.as_deref(),
        Some("book-a"),
        "the playing book's id rides the projection"
    );
}

/// The play command replaces the queue with the book at its saved position
/// (row 9.1, contract b): the TUI's book play path resolves the book's
/// queue item with the cached progress as the resume position, and the
/// Owner's admission is honoured.
#[test]
fn the_play_command_replaces_the_queue_with_the_book_at_its_saved_position() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = abs_app();
    app.seed_gui_abs_books_for_test(
        0,
        &[authored_book(
            "book-a",
            "Austen's End",
            None,
            "austen",
            7200.0,
        )],
    );
    app.seed_gui_abs_book_progress_for_test(0, "book-a", 300.0, false);
    let cmd_rx = super::live_owner_channel(&mut app);

    apply_gui_library_command(
        &mut app,
        crate::gui_core::gui_library::GuiLibraryCommand::Row {
            dest: crate::gui_core::gui_library::GuiRowDestination::Abs { lib_idx: 0 },
            verb: crate::gui_core::gui_library::GuiRowVerb::Play,
            id: "book-a".into(),
        },
    );

    let replaced = cmd_rx.try_iter().find_map(|command| match command {
        mbv_ctrl::CtrlCmd::UnifiedQueueReplace { items, .. } => match &*items {
            [mbv_queue::QueueItem::Audiobookshelf(mbv_queue::AudiobookshelfItem::Book(book))] => {
                Some((book.library_item_id.clone(), book.position_ticks))
            }
            _ => None,
        },
        _ => None,
    });
    let (id, position_ticks) = replaced.expect("the Owner received a queue replacement");
    assert_eq!(id, "book-a");
    assert_eq!(
        position_ticks, 3_000_000_000,
        "the saved position is the resume position"
    );
}

/// The queue command appends the book at the tail (row 9.1, contract b).
#[test]
fn the_queue_command_appends_the_book() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = abs_app();
    app.seed_gui_abs_books_for_test(
        0,
        &[authored_book(
            "book-a",
            "Austen's End",
            None,
            "austen",
            7200.0,
        )],
    );
    let cmd_rx = super::live_owner_channel(&mut app);

    apply_gui_library_command(
        &mut app,
        crate::gui_core::gui_library::GuiLibraryCommand::Row {
            dest: crate::gui_core::gui_library::GuiRowDestination::Abs { lib_idx: 0 },
            verb: crate::gui_core::gui_library::GuiRowVerb::Queue(QueueInsertAt::Tail),
            id: "book-a".into(),
        },
    );

    let appended: Vec<String> = cmd_rx
        .try_iter()
        .filter_map(|command| match command {
            mbv_ctrl::CtrlCmd::UnifiedQueueAppend { items, .. } => match &*items {
                [
                    mbv_queue::QueueItem::Audiobookshelf(mbv_queue::AudiobookshelfItem::Book(book)),
                ] => Some(book.library_item_id.clone()),
                _ => None,
            },
            _ => None,
        })
        .collect();
    assert_eq!(appended, vec!["book-a".to_string()]);
}

/// The chapter command runs the TUI's `ActivateChapter` rule (row 9.1,
/// contract b): on the active book it is one absolute seek to the chapter's
/// start on the merged timeline, and no queue replacement is submitted.
#[test]
fn the_chapter_command_seeks_on_the_active_book() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = abs_app();
    app.seed_gui_abs_books_for_test(
        0,
        &[authored_book(
            "book-a",
            "Austen's End",
            None,
            "austen",
            7200.0,
        )],
    );
    app.seed_gui_abs_book_detail_for_test(
        0,
        "book-a",
        &[
            (1, 0.0, 100.0, "Chapter One"),
            (2, 200.0, 300.0, "Chapter Two"),
        ],
        &[],
    );
    let cmd_rx = super::live_owner_channel(&mut app);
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
    app.edit_player_status_for_test(|status| {
        status.active = true;
        status.current_idx = 0;
    });
    while cmd_rx.try_recv().is_ok() {}

    apply_gui_library_command(
        &mut app,
        crate::gui_core::gui_library::GuiLibraryCommand::AbsPlayChapter {
            lib_idx: 0,
            book_id: "book-a".into(),
            chapter: 2,
        },
    );

    assert!(
        matches!(
            cmd_rx.try_recv().unwrap(),
            mbv_ctrl::CtrlCmd::PlayerCmd(mbv_ctrl::WireCommand::SeekAbsolute(200.0))
        ),
        "the active book's chapter activation is one absolute seek"
    );
    assert!(
        cmd_rx.try_recv().is_err(),
        "no queue replacement is submitted"
    );
}

/// A refusal of the Owner's Audiobookshelf admission flashes the TUI's
/// owner-unavailable toast and submits nothing (row 9.1): both the play and
/// the queue command gate on the admission, so a denied owner gets no queue
/// change and the same toast the TUI paints.
#[test]
fn a_denied_owner_flashes_the_owner_unavailable_toast_and_submits_nothing() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = abs_app();
    app.seed_gui_abs_books_for_test(
        0,
        &[authored_book(
            "book-a",
            "Austen's End",
            None,
            "austen",
            7200.0,
        )],
    );
    let cmd_rx = super::live_owner_channel(&mut app);
    app.set_abs_admission_for_test(false);

    apply_gui_library_command(
        &mut app,
        crate::gui_core::gui_library::GuiLibraryCommand::Row {
            dest: crate::gui_core::gui_library::GuiRowDestination::Abs { lib_idx: 0 },
            verb: crate::gui_core::gui_library::GuiRowVerb::Play,
            id: "book-a".into(),
        },
    );
    assert_eq!(
        app.newest_toast_text(),
        "Audiobookshelf playback owner is unavailable",
        "the play's refusal flashes the owner-unavailable toast"
    );
    apply_gui_library_command(
        &mut app,
        crate::gui_core::gui_library::GuiLibraryCommand::Row {
            dest: crate::gui_core::gui_library::GuiRowDestination::Abs { lib_idx: 0 },
            verb: crate::gui_core::gui_library::GuiRowVerb::Queue(QueueInsertAt::Tail),
            id: "book-a".into(),
        },
    );
    assert!(
        cmd_rx.try_recv().is_err(),
        "a denied owner receives no queue change"
    );
}

/// Stale ids change nothing (row 9.1): a play or a queue command whose book
/// the published catalog does not carry submits nothing and flashes no
/// toast, and a chapter command whose discriminator the detail no longer
/// holds resolves through the TUI's activation rule's own refusal arm.
#[test]
fn stale_book_and_chapter_ids_change_nothing() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = abs_app();
    app.seed_gui_abs_books_for_test(
        0,
        &[authored_book(
            "book-a",
            "Austen's End",
            None,
            "austen",
            7200.0,
        )],
    );
    app.seed_gui_abs_book_detail_for_test(0, "book-a", &[(1, 0.0, 100.0, "One")], &[]);
    let cmd_rx = super::live_owner_channel(&mut app);

    apply_gui_library_command(
        &mut app,
        crate::gui_core::gui_library::GuiLibraryCommand::Row {
            dest: crate::gui_core::gui_library::GuiRowDestination::Abs { lib_idx: 0 },
            verb: crate::gui_core::gui_library::GuiRowVerb::Play,
            id: "gone".into(),
        },
    );
    apply_gui_library_command(
        &mut app,
        crate::gui_core::gui_library::GuiLibraryCommand::Row {
            dest: crate::gui_core::gui_library::GuiRowDestination::Abs { lib_idx: 0 },
            verb: crate::gui_core::gui_library::GuiRowVerb::Queue(QueueInsertAt::Tail),
            id: "gone".into(),
        },
    );
    assert!(cmd_rx.try_recv().is_err(), "a stale id submits nothing");
    assert!(
        app.newest_toast_text().is_empty(),
        "a stale id flashes no toast"
    );

    apply_gui_library_command(
        &mut app,
        crate::gui_core::gui_library::GuiLibraryCommand::AbsPlayChapter {
            lib_idx: 0,
            book_id: "book-a".into(),
            chapter: 9,
        },
    );
    assert_eq!(
        app.newest_toast_text(),
        "That chapter is no longer available",
        "the activation rule's refusal arm resolves the stale chapter"
    );
    assert!(
        cmd_rx.try_recv().is_err(),
        "a stale chapter submits nothing"
    );
}

/// The select command stores the pick the Hero shows (row 9.1): the command
/// arm routes through the App's own select entry, whose stale arm the data
/// path's test owns.
#[test]
fn the_select_command_stores_the_pick() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = abs_app();
    app.seed_gui_abs_books_for_test(
        0,
        &[authored_book(
            "book-a",
            "Austen's End",
            None,
            "austen",
            7200.0,
        )],
    );

    apply_gui_library_command(
        &mut app,
        crate::gui_core::gui_library::GuiLibraryCommand::Row {
            dest: crate::gui_core::gui_library::GuiRowDestination::Abs { lib_idx: 0 },
            verb: crate::gui_core::gui_library::GuiRowVerb::Select,
            id: "book-a".into(),
        },
    );

    assert_eq!(
        app.gui_abs_picked_book_for_test(0),
        Some("book-a".to_string()),
        "the select command stored the pick"
    );
}

/// The book Hero keeps the catalog's description as the overview, and its
/// facts stay the D1 builder's (gui-hero-design-polish design D1): the
/// narrator and the published year the TUI's Hero restores ride in no GUI
/// pill or row. The narrator, the genres, and the cleaned description reach the
/// row instead, as its Fact columns' and description-line facts
/// (gui-library-first-layout design D8).
#[test]
fn the_book_hero_keeps_the_description_and_no_restored_rows() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = projection_app(
        &[authored_book(
            "book-a",
            "Austen's End",
            Some("Jane Austen"),
            "austen",
            7200.0,
        )],
        &[(1, 0.0, 1800.0, "Chapter One")],
        &[],
        None,
    );
    app.edit_audiobookshelf_book_state_for_test(0, |state| {
        let book = &mut state.books[0];
        book.narrator = Some("Anna Fields".into());
        book.published_year = Some("1999".into());
        book.genres = vec!["Classics".into(), "Fiction".into()];
        book.description = Some("A novel of manners. https://example.test/x".into());
    });

    let projection = crate::gui_core::test_support::gui_audiobooks_projection(&mut app, 0);

    let hero = projection.hero.expect("the Hero paints");
    assert_eq!(
        pill_texts(&hero.facts),
        vec!["30:00"],
        "the chapters' span is the one pill, with no narrator or year pill"
    );
    assert_eq!(
        row_texts(&hero.facts),
        vec![(GuiHeroFactLabel::Author, "Jane Austen".to_owned())],
        "the author is the one row, with no narrator or year row"
    );
    assert_eq!(
        hero.overview.as_deref(),
        Some("A novel of manners."),
        "the description rides as the overview, with its URL stripped"
    );
    let row = &projection.rows[0];
    assert_eq!(
        (row.narrator.as_deref(), row.genre.as_deref()),
        (Some("Anna Fields"), Some("Classics/Fiction")),
        "the narrator and the joined genres ride the row for their columns"
    );
    assert_eq!(
        row.description.as_deref(),
        Some("A novel of manners."),
        "the cleaned description rides the row's description line"
    );
}

/// A book row shows the cover the book artwork policy names (gui-delineated-
/// rows design D4, D5), under the Service-scoped row key that holds the
/// catalog record's last update time, and paints the audio media kind.
#[test]
fn a_book_row_shows_its_cover() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = projection_app(
        &[(
            "book-a",
            "Austen's End",
            Some("Jane Austen"),
            "austen",
            7200.0,
            Some("cover.jpg"),
        )],
        &[],
        &[],
        None,
    );
    let server = app
        .audiobookshelf_server_url()
        .expect("the app names its Audiobookshelf server");
    let key = mbv_images::abs_row_cache_key(&server, "book-a", 0, mbv_images::RowSize::Compact);
    let cover = image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(
        128,
        192,
        image::Rgba([20, 40, 60, 255]),
    ));
    app.seed_card_image_for_test(key.clone(), cover);

    let projection = crate::gui_core::test_support::gui_audiobooks_projection(&mut app, 0);

    assert_eq!(
        projection.rows[0].art,
        GuiRowArt::Image {
            key: key.clone(),
            square: true
        },
        "the row shows the cached book cover under its row key"
    );
    assert_eq!(projection.rows[0].media, GuiRowMediaKind::Audio);
}

/// One pill's text of `facts`, in paint order.
fn pill_texts(facts: &GuiHeroFacts) -> Vec<String> {
    facts
        .pills
        .iter()
        .map(|pill| pill.segments.iter().map(|s| s.text.as_str()).collect())
        .collect()
}

/// One row of `facts` as `(label, text)`, in paint order.
fn row_texts(facts: &GuiHeroFacts) -> Vec<(GuiHeroFactLabel, String)> {
    facts
        .rows
        .iter()
        .map(|row| {
            (
                row.label,
                row.value.iter().map(|s| s.text.as_str()).collect(),
            )
        })
        .collect()
}
