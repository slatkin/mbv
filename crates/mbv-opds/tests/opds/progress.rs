//! Contract tests for the local reading-progress store: the JSON round trip, the
//! atomic replacement a crash depends on, purging, and the timestamp rule that
//! settles a local position against `KOSync`'s. Every test works in its own temp
//! directory.

use mbv_opds::{BookFormat, KosyncProgress, LocalProgress, ReadingProgressStore, ReconcileResult};
use rstest::rstest;

use super::{remove_dir, temp_dir};

/// One recorded position, dated `updated_at_unix`.
fn local(percentage: f64, updated_at_unix: i64) -> LocalProgress {
    LocalProgress {
        partial_md5: "9e107d9d372bb6826bd81d3542a419d6".to_owned(),
        percentage,
        epub_spine_idx: Some(5),
        epub_scroll_fraction: Some(0.35),
        page_index: None,
        updated_at_unix,
    }
}

/// One server record, written at `timestamp`.
fn remote(percentage: f64, timestamp: i64) -> KosyncProgress {
    KosyncProgress {
        document: "9e107d9d372bb6826bd81d3542a419d6".to_owned(),
        progress: "mbv:epub:5:3500".to_owned(),
        percentage,
        device: "koreader".to_owned(),
        device_id: "device-1".to_owned(),
        timestamp,
    }
}

/// What one reconciliation settled on: which side wins, and at what percentage.
fn outcome(result: &ReconcileResult) -> (&'static str, f64) {
    match result {
        ReconcileResult::UseLocal(progress) => ("use local", progress.percentage),
        ReconcileResult::UseRemote(progress) => ("use remote", progress.percentage),
        ReconcileResult::PushLocal(progress) => ("push local", progress.percentage),
        ReconcileResult::Default => ("default", 0.0),
    }
}

#[test]
fn a_written_position_reads_back_from_a_valid_document() {
    let dir = temp_dir("progress-roundtrip");
    let store = ReadingProgressStore::new(&dir).expect("the store opens");
    let progress = local(0.42, 1_798_034_400);

    store
        .put("book-1", BookFormat::Epub, &progress)
        .expect("the position is stored");

    assert_eq!(store.get("book-1", BookFormat::Epub), Some(progress));
    assert_eq!(store.get("book-1", BookFormat::Pdf), None);

    let document = std::fs::read_to_string(store.path()).expect("the document is readable");
    let json: serde_json::Value = serde_json::from_str(&document).expect("the document is JSON");
    assert_eq!(json["version"], 1);
    assert_eq!(json["books"]["book-1::epub"]["percentage"], 0.42);
    assert_eq!(json["books"]["book-1::epub"]["epub_spine_idx"], 5);
    assert_eq!(
        json["books"]["book-1::epub"]["page_index"],
        serde_json::Value::Null
    );
    assert_eq!(
        json["books"]["book-1::epub"]["updated_at_unix"],
        1_798_034_400
    );

    remove_dir(&dir);
}

#[test]
fn a_written_position_survives_a_reopened_store() {
    let dir = temp_dir("progress-reopen");
    let progress = local(0.42, 1_798_034_400);
    {
        let store = ReadingProgressStore::new(&dir).expect("the store opens");
        store
            .put("book-1", BookFormat::Cbz, &progress)
            .expect("the position is stored");
    };

    let reopened = ReadingProgressStore::new(&dir).expect("the store reopens");

    assert_eq!(reopened.get("book-1", BookFormat::Cbz), Some(progress));

    remove_dir(&dir);
}

#[test]
fn a_write_replaces_the_document_and_leaves_no_temporary_behind() {
    let dir = temp_dir("progress-atomic");
    let store = ReadingProgressStore::new(&dir).expect("the store opens");

    store
        .put("book-1", BookFormat::Epub, &local(0.1, 1_798_034_400))
        .expect("the first position is stored");
    store
        .put("book-1", BookFormat::Epub, &local(0.42, 1_798_034_500))
        .expect("the second position is stored");

    let mut names: Vec<String> =
        std::fs::read_dir(store.path().parent().expect("the document has a directory"))
            .expect("the state directory is readable")
            .map(|entry| {
                entry
                    .expect("the directory entry is readable")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
    names.sort();

    assert_eq!(names, vec!["progress.json".to_owned()]);
    assert_eq!(
        store
            .get("book-1", BookFormat::Epub)
            .map(|progress| progress.percentage),
        Some(0.42)
    );

    remove_dir(&dir);
}

#[test]
fn removing_one_position_keeps_the_others() {
    let dir = temp_dir("progress-remove");
    let store = ReadingProgressStore::new(&dir).expect("the store opens");
    store
        .put("book-1", BookFormat::Epub, &local(0.1, 1_798_034_400))
        .expect("the first position is stored");
    store
        .put("book-2", BookFormat::Pdf, &local(0.5, 1_798_034_400))
        .expect("the second position is stored");

    store
        .remove("book-1", BookFormat::Epub)
        .expect("the position is removed");
    store
        .remove("book-1", BookFormat::Epub)
        .expect("removing an absent position is not an error");

    assert_eq!(store.get("book-1", BookFormat::Epub), None);
    assert!(store.get("book-2", BookFormat::Pdf).is_some());
    let reopened = ReadingProgressStore::new(&dir).expect("the store reopens");
    assert_eq!(reopened.get("book-1", BookFormat::Epub), None);

    remove_dir(&dir);
}

#[test]
fn purging_removes_the_document() {
    let dir = temp_dir("progress-purge");
    let store = ReadingProgressStore::new(&dir).expect("the store opens");
    store
        .put("book-1", BookFormat::Epub, &local(0.42, 1_798_034_400))
        .expect("the position is stored");

    store.purge().expect("the store purges");
    store
        .purge()
        .expect("purging an absent store is not an error");

    assert!(!store.path().exists());
    assert_eq!(store.get("book-1", BookFormat::Epub), None);

    remove_dir(&dir);
}

#[rstest]
#[case::local_newer(Some((0.5, 2_000)), Some((0.4, 1_000)), ("push local", 0.5))]
#[case::remote_newer(Some((0.5, 1_000)), Some((0.4, 2_000)), ("use remote", 0.4))]
#[case::same_instant(Some((0.5, 2_000)), Some((0.4, 2_000)), ("use local", 0.5))]
#[case::only_local(Some((0.5, 2_000)), None, ("push local", 0.5))]
#[case::only_remote(None, Some((0.4, 2_000)), ("use remote", 0.4))]
#[case::neither(None, None, ("default", 0.0))]
fn reconciliation_settles_two_positions_by_timestamp(
    #[case] local_record: Option<(f64, i64)>,
    #[case] remote_record: Option<(f64, i64)>,
    #[case] expected: (&str, f64),
) {
    let local_record = local_record.map(|(percentage, timestamp)| local(percentage, timestamp));
    let remote_record = remote_record.map(|(percentage, timestamp)| remote(percentage, timestamp));

    let result = ReadingProgressStore::reconcile(local_record.as_ref(), remote_record.as_ref());

    assert_eq!(outcome(&result), expected);
}

#[test]
fn a_remote_position_maps_to_a_local_record() {
    let remote = remote(0.42, 1_798_034_400);

    let result = ReadingProgressStore::reconcile(None, Some(&remote));

    let ReconcileResult::UseRemote(mapped) = result else {
        panic!("a position only the server holds wins");
    };
    assert!((mapped.percentage - 0.42).abs() < f64::EPSILON);
    assert_eq!(mapped.partial_md5, remote.document);
    assert_eq!(mapped.updated_at_unix, remote.timestamp);
    assert_eq!(mapped.epub_spine_idx, None);
    assert_eq!(mapped.epub_scroll_fraction, None);
    assert_eq!(mapped.page_index, None);
}

#[test]
fn a_pushed_local_position_keeps_the_reader_hints() {
    let local = local(0.35, 2_000);

    let result = ReadingProgressStore::reconcile(Some(&local), None);

    assert_eq!(result, ReconcileResult::PushLocal(local));
}
