//! The Books destination's reading positions (change `add-opds-ebook-reader`,
//! task 5.2, design D8): the position a book opens at, the position a reader
//! reports, and the `KOSync` reconciliation that settles the two.
//!
//! Every request goes over `MockHttp`, so no test reaches a server, and every
//! open and reconcile runs on the test's own thread against its own temporary
//! cache and state directories.

use super::*;
use std::time::{SystemTime, UNIX_EPOCH};

/// One position this device recorded `updated_at_unix` at, `percentage`
/// through the book, in the middle of chapter 3.
fn local_position(document: &str, percentage: f64, updated_at_unix: i64) -> LocalProgress {
    LocalProgress {
        partial_md5: document.to_owned(),
        percentage,
        epub_spine_idx: Some(3),
        epub_scroll_fraction: Some(0.5),
        page_index: None,
        updated_at_unix,
    }
}

/// The JSON `KOSync` answers for one record: a `KOReader` device's own, older
/// or newer than the local record the test wrote.
fn remote_record(document: &str, percentage: f64, timestamp: i64) -> String {
    remote_record_at(document, "koreader:xpointer", percentage, timestamp)
}

/// The JSON `KOSync` answers for one record whose `progress` token is `token`.
fn remote_record_at(document: &str, token: &str, percentage: f64, timestamp: i64) -> String {
    format!(
        "{{\"document\":\"{document}\",\"progress\":\"{token}\",\
         \"percentage\":{percentage},\"device\":\"koreader\",\
         \"device_id\":\"koreader-1\",\"timestamp\":{timestamp}}}"
    )
}

/// Store `position` as this device's record for the book, as a previous run
/// left it: the store opens here rather than through the open under test.
fn record_position(app: &mut App, position: &LocalProgress) {
    app.opds_library.ensure_progress();
    app.opds_library
        .progress
        .as_ref()
        .expect("the test opened the progress store")
        .put(BOOK_ID, BookFormat::Epub, position)
        .expect("the position is stored");
}

/// The position the book's record holds now.
fn stored_position(app: &App) -> Option<LocalProgress> {
    app.opds_library
        .progress
        .as_ref()
        .and_then(|store| store.get(BOOK_ID, BookFormat::Epub))
}

/// Contract (design D8, `KOSync timestamp-reconciliation`; PR #1166): a server
/// record written after this device's is what the open settles on, and it is
/// saved locally so the next open finds both sides agreeing.
#[test]
fn a_newer_remote_position_wins_and_is_saved_locally() {
    let (mut app, http) = app_with_mock_catalog(KosyncStatus::Available);
    let document = cache_epub(&mut app, b"book-bytes");
    record_position(&mut app, &local_position(&document, 0.25, 1_000));
    http.respond(200, &remote_record(&document, 0.75, 2_000));

    open_book(&mut app, BookFormat::Epub);

    let stored = stored_position(&app).expect("the server's newer record is saved locally");
    assert_eq!(stored.percentage, 0.75);
    assert_eq!(stored.updated_at_unix, 2_000);
    assert_eq!(
        http.request_count(),
        1,
        "the cached book asks the server for its record alone"
    );
    assert!(
        http.requests()[0].contains(&document),
        "the book's partial MD5 keys the request: {}",
        http.requests()[0]
    );
}

/// Contract (design D8): a local record the server has not seen is the position
/// the book opens at, and it is queued for upload behind the idle window —
/// pushed only once the window passes, with the position token the reader's
/// place names.
#[test]
fn a_newer_local_position_wins_and_is_uploaded_after_the_idle_window() {
    let (mut app, http) = app_with_mock_catalog(KosyncStatus::Available);
    let document = cache_epub(&mut app, b"book-bytes");
    let position = local_position(&document, 0.5, 3_000);
    record_position(&mut app, &position);
    http.respond(200, &remote_record(&document, 0.2, 2_000));

    open_book(&mut app, BookFormat::Epub);

    assert_eq!(stored_position(&app), Some(position));
    // The position waits out the idle window the next tick checks.
    app.flush_due_opds_kosync_uploads(Instant::now());
    assert_eq!(
        http.request_count(),
        1,
        "the upload has not been pushed yet"
    );
    app.flush_opds_kosync_uploads();
    assert!(
        http.wait_for_requests(2, WORKER_WAIT),
        "the flush pushes the queued position"
    );
    let upload = &http.requests()[1];
    assert!(
        upload.starts_with("PUT /kosync/syncs/progress "),
        "{upload}"
    );
    assert!(upload.contains("mbv:epub:3:5000"), "{upload}");
    assert!(upload.contains("\"device\":\"mbv\""), "{upload}");
    assert!(upload.contains("\"document\":\""), "{upload}");
    assert!(upload.contains(&document), "{upload}");
}

/// Contract (design D8): a book the server holds no record of keeps this
/// device's position, which is pushed as the reading's only record.
#[test]
fn a_local_position_the_server_lacks_is_pushed() {
    let (mut app, http) = app_with_mock_catalog(KosyncStatus::Available);
    let document = cache_epub(&mut app, b"book-bytes");
    record_position(&mut app, &local_position(&document, 0.6, 4_000));
    http.respond(404, "");

    open_book(&mut app, BookFormat::Epub);

    app.flush_opds_kosync_uploads();
    assert!(http.wait_for_requests(2, WORKER_WAIT));
    assert_eq!(
        stored_position(&app)
            .expect("the local record stands")
            .percentage,
        0.6
    );
}

/// Contract (design D8): a book this device has no record of opens where the
/// server says, and that position is saved locally.
#[test]
fn a_remote_position_the_device_lacks_is_used() {
    let (mut app, http) = app_with_mock_catalog(KosyncStatus::Available);
    let document = cache_epub(&mut app, b"book-bytes");
    http.respond(200, &remote_record(&document, 0.4, 5_000));

    open_book(&mut app, BookFormat::Epub);

    let stored = stored_position(&app).expect("the server's only record is saved locally");
    assert_eq!(stored.percentage, 0.4);
    assert_eq!(stored.updated_at_unix, 5_000);
    assert_eq!(
        app.opds_reader_position(),
        OpdsReadingPosition::fraction(0.4),
        "a record that names no place keeps its percentage rather than opening at the start"
    );
}

/// Contract (change `add-opds-ebook-reader`, design D8; fix for PR #1166): a
/// newer record another app wrote opens the book at the chapter its token names,
/// counted from the spine's first document, rather than at the book's start.
#[test]
fn a_foreign_record_opens_at_the_chapter_its_token_names() {
    let (mut app, http) = app_with_mock_catalog(KosyncStatus::Available);
    let document = cache_epub(&mut app, b"book-bytes");
    http.respond(
        200,
        &remote_record_at(
            &document,
            "/body/DocFragment[4]/body/p[3]/text().0",
            0.35,
            5_000,
        ),
    );

    open_book(&mut app, BookFormat::Epub);

    assert_eq!(
        app.opds_reader_position(),
        OpdsReadingPosition::chapter(3),
        "the fourth document of the spine is the chapter the token names"
    );
    let stored = stored_position(&app).expect("the server's record is saved locally");
    assert_eq!(stored.epub_spine_idx, Some(3));
    assert_eq!(stored.percentage, 0.35);
}

/// Contract (change `add-opds-ebook-reader`, design D8; review fix for PR
/// #1166): a book this device left mid-chapter opens the reader where it left
/// it, and a `KOSync` read that fails settles nothing — the mount the window
/// builds carries the local position rather than the top of the book.
#[test]
fn a_book_opens_where_this_device_left_it() {
    let (mut app, http) = app_with_mock_catalog(KosyncStatus::Available);
    app.seed_opds_catalog_for_test(epub_feed().books);
    let document = cache_epub(&mut app, b"book-bytes");
    record_position(&mut app, &local_position(&document, 0.5, 3_000));
    http.respond(500, "");

    open_book(&mut app, BookFormat::Epub);

    assert!(app.opds_reader_book().is_some(), "the book stayed open");
    assert_eq!(
        app.opds_reader_position(),
        OpdsReadingPosition::Chapter {
            spine_idx: 3,
            scroll_fraction: 0.5
        },
        "the reader opens at the chapter the record names"
    );
}

/// Contract (change `add-opds-ebook-reader`, design D8; review fix for PR
/// #1166): the position a reader reports reaches the local document without
/// another step opening the store first, so a reading is written to disk even
/// when nothing settled a position before it.
#[test]
fn a_reported_position_is_written_to_the_local_document() {
    let _dir = TestStateDirGuard::new();
    let mut app = make_app_stub();
    app.opds_library.reader = Some(OpdsReaderBook {
        book_id: BOOK_ID.to_owned(),
        title: "Dune".to_owned(),
        format: BookFormat::Epub,
        bytes: Arc::new(Vec::new()),
        partial_md5: "document".to_owned(),
    });

    app.record_opds_reader_position(OpdsReadingPosition::chapter(2), 0.4);

    let stored = stored_position(&app).expect("the report reaches the local document");
    assert_eq!(stored.percentage, 0.4);
    assert_eq!(stored.epub_spine_idx, Some(2));
}

/// Contract (change `add-opds-ebook-reader`, design D8; fix for PR #1166): a
/// `KOSync` read answers as slowly as its server does, so the reader's first
/// movement reaches the core before the answer lands. The record the server
/// holds is newer than the one the book opened at, and it still settles
/// nothing: it neither moves the reader the user already moved nor overwrites
/// the place the reader reported.
#[test]
fn a_record_that_answers_after_the_reading_moved_settles_nothing() {
    let (mut app, http) = app_with_mock_catalog(KosyncStatus::Available);
    let document = cache_epub(&mut app, b"book-bytes");
    record_position(&mut app, &local_position(&document, 0.25, 1_000));
    http.respond(200, &remote_record(&document, 0.75, ahead_of_now()));
    let held = hold_opds_requests(&mut app);

    app.open_opds_reader_book(BOOK_ID, BookFormat::Epub);
    answer_opds_requests(&mut app, &held);
    assert_eq!(
        held_opds_requests(&held),
        1,
        "the book opens before its record is read"
    );
    app.record_opds_reader_position(OpdsReadingPosition::chapter(4), 0.6);
    answer_opds_requests(&mut app, &held);

    assert_eq!(
        app.opds_reader_position(),
        OpdsReadingPosition::Chapter {
            spine_idx: 3,
            scroll_fraction: 0.5
        },
        "the answer that landed late left the reader where the reading moved it"
    );
    let stored = stored_position(&app).expect("the reading's own place is recorded");
    assert_eq!(stored.percentage, 0.6, "{stored:?}");
    assert_eq!(stored.epub_spine_idx, Some(4), "{stored:?}");
}

/// The timestamp a `KOReader` device whose clock runs ahead writes: an hour
/// after this test's own record, so the server's record is the newer one and
/// only the reading having moved can refuse it.
fn ahead_of_now() -> i64 {
    let since = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("the clock reads after the epoch");
    i64::try_from(since.as_secs()).expect("the clock fits a position's stamp") + 3_600
}

/// Contract (change `add-opds-ebook-reader`, design D8; fix for PR #1166):
/// closing the book pushes the position that waited, so a position the reading
/// recorded moments before the close is not lost when the Client quits.
#[test]
fn closing_the_book_pushes_the_position_that_waited() {
    let _dir = TestStateDirGuard::new();
    let (mut app, http) = app_with_mock_catalog(KosyncStatus::Available);
    app.seed_opds_catalog_for_test(epub_feed().books);
    cache_epub(&mut app, b"book-bytes");
    http.respond(404, "");
    open_book(&mut app, BookFormat::Epub);
    app.record_opds_reader_position(OpdsReadingPosition::chapter(4), 0.6);

    app.close_opds_reader_book();

    assert!(
        http.wait_for_requests(2, WORKER_WAIT),
        "the close pushes the position that waited"
    );
    let upload = &http.requests()[1];
    assert!(
        upload.starts_with("PUT /kosync/syncs/progress "),
        "{upload}"
    );
    assert!(upload.contains("mbv:epub:4:0"), "{upload}");
}
