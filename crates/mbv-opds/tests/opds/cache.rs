//! Contract tests for the local book cache: the round trip a download depends
//! on, least-recently-used eviction under a small budget, purging, and key
//! sanitization. Every test works in its own temp directory.

use mbv_opds::{BookCache, BookFormat};

use super::{remove_dir, temp_dir};

#[test]
fn a_written_book_reads_back_from_the_books_directory() {
    let dir = temp_dir("cache-roundtrip");
    let cache = BookCache::new(&dir, 1024).expect("the cache opens");

    let path = cache
        .put("book-1", BookFormat::Epub, b"EPUB BYTES")
        .expect("the book is cached");

    assert_eq!(path.parent(), Some(cache.root()));
    assert!(path.starts_with(dir.join("opds").join("books")));
    assert_eq!(
        path.file_name().and_then(std::ffi::OsStr::to_str),
        Some("book-1.epub")
    );
    assert_eq!(
        std::fs::read(&path).expect("the book is readable"),
        b"EPUB BYTES"
    );
    assert_eq!(cache.get("book-1", BookFormat::Epub), Some(path));
    assert!(cache.contains("book-1", BookFormat::Epub));
    assert_eq!(cache.get("book-1", BookFormat::Pdf), None);
    assert_eq!(cache.total_bytes(), 10);

    remove_dir(&dir);
}

#[test]
fn the_least_recently_used_book_is_evicted_first() {
    let dir = temp_dir("cache-lru");
    let cache = BookCache::new(&dir, 100).expect("the cache opens");
    let first = [b'a'; 50];
    let second = [b'b'; 50];
    let third = [b'c'; 50];

    cache
        .put("first", BookFormat::Epub, &first)
        .expect("the first book is cached");
    cache
        .put("second", BookFormat::Epub, &second)
        .expect("the second book is cached");
    // Reading the first book again makes the second the one eviction takes.
    assert!(cache.get("first", BookFormat::Epub).is_some());
    assert_eq!(cache.total_bytes(), 100);

    cache
        .put("third", BookFormat::Epub, &third)
        .expect("the third book is cached");

    assert!(cache.contains("first", BookFormat::Epub));
    assert!(!cache.contains("second", BookFormat::Epub));
    assert!(cache.contains("third", BookFormat::Epub));
    assert_eq!(cache.total_bytes(), 100);

    remove_dir(&dir);
}

#[test]
fn a_book_larger_than_the_budget_is_kept_by_its_own_write() {
    let dir = temp_dir("cache-oversized");
    let cache = BookCache::new(&dir, 10).expect("the cache opens");
    let book = [b'x'; 50];

    let path = cache
        .put("oversized", BookFormat::Pdf, &book)
        .expect("the book is cached");

    assert!(path.is_file());
    assert!(cache.contains("oversized", BookFormat::Pdf));
    assert_eq!(cache.total_bytes(), 50);

    remove_dir(&dir);
}

#[test]
fn purging_removes_the_books_directory() {
    let dir = temp_dir("cache-purge");
    let cache = BookCache::new(&dir, 1024).expect("the cache opens");
    cache
        .put("book-1", BookFormat::Cbz, b"CBR BYTES")
        .expect("the book is cached");
    let books = dir.join("opds").join("books");
    assert!(books.is_dir());

    cache.purge().expect("the cache purges");
    cache
        .purge()
        .expect("purging an absent cache is not an error");

    assert!(!books.exists());
    assert_eq!(cache.total_bytes(), 0);
    assert!(!cache.contains("book-1", BookFormat::Cbz));

    remove_dir(&dir);
}

#[test]
fn a_hostile_key_names_one_file_inside_the_cache() {
    let dir = temp_dir("cache-key");
    let cache = BookCache::new(&dir, 1024).expect("the cache opens");

    let path = cache
        .put("../../etc/passwd", BookFormat::Epub, b"BYTES")
        .expect("the book is cached");

    assert_eq!(path.parent(), Some(cache.root()));
    let name = path
        .file_name()
        .and_then(std::ffi::OsStr::to_str)
        .expect("the cache names the file");
    assert!(!name.contains('/'));
    assert!(!name.contains(".."));
    assert_eq!(
        path.extension().and_then(std::ffi::OsStr::to_str),
        Some("epub")
    );
    assert!(path.is_file());
    assert_eq!(cache.get("../../etc/passwd", BookFormat::Epub), Some(path));

    remove_dir(&dir);
}

#[test]
fn an_empty_key_still_names_one_file() {
    let dir = temp_dir("cache-empty-key");
    let cache = BookCache::new(&dir, 1024).expect("the cache opens");

    let path = cache
        .put("", BookFormat::Pdf, b"BYTES")
        .expect("the book is cached");

    assert_eq!(path, cache.root().join("_.pdf"));
    assert!(cache.contains("", BookFormat::Pdf));

    remove_dir(&dir);
}
