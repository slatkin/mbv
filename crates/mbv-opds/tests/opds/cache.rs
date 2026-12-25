//! Contract tests for the local book cache: the round trip a download depends
//! on, least-recently-used eviction under a small budget, purging, and key
//! sanitization. Every test works in its own temp directory.

use std::path::PathBuf;
use std::sync::{Arc, Barrier};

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
        Some("book-1-834feba16ee53314277b995adfd0538c.epub")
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

    assert_eq!(
        path,
        cache.root().join("_-d41d8cd98f00b204e9800998ecf8427e.pdf")
    );
    assert!(cache.contains("", BookFormat::Pdf));

    remove_dir(&dir);
}

/// PR #1166 review: the file name sanitized every other character to `_` and
/// cut the key at `MAX_KEY_CHARS`, so two book ids that only differed there
/// shared one file and Read opened one book in the other's place.
#[test]
fn book_ids_that_sanitize_alike_are_two_cache_entries() {
    let dir = temp_dir("cache-collision");
    let cache = BookCache::new(&dir, 1024).expect("the cache opens");

    let slash = cache
        .put("urn:uuid/1", BookFormat::Epub, b"SLASH")
        .expect("the first book is cached");
    let colon = cache
        .put("urn:uuid:1", BookFormat::Epub, b"COLON")
        .expect("the second book is cached");

    assert_ne!(slash, colon);
    assert_eq!(
        std::fs::read(&slash).expect("the first book is readable"),
        b"SLASH"
    );
    assert_eq!(
        std::fs::read(&colon).expect("the second book is readable"),
        b"COLON"
    );

    remove_dir(&dir);
}

#[test]
fn a_cached_book_is_published_without_leaving_a_temp_file() {
    let dir = temp_dir("cache-atomic");
    let cache = BookCache::new(&dir, 1024).expect("the cache opens");

    let path = cache
        .put("book-1", BookFormat::Epub, b"EPUB BYTES")
        .expect("the book is cached");

    let leftovers: Vec<PathBuf> = std::fs::read_dir(cache.root())
        .expect("the books directory lists")
        .map(|entry| entry.expect("the entry reads").path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == std::ffi::OsStr::new("tmp"))
        })
        .collect();
    assert!(leftovers.is_empty(), "the write left {leftovers:?} behind");
    assert_eq!(
        std::fs::read(&path).expect("the book is readable"),
        b"EPUB BYTES"
    );

    remove_dir(&dir);
}

#[test]
fn a_file_already_on_disk_is_moved_into_the_cache() {
    let dir = temp_dir("cache-put-file");
    let cache = BookCache::new(&dir, 1024).expect("the cache opens");
    let source = dir.join("opds").join("books").join("download-dune.pdf.tmp");
    std::fs::write(&source, b"PDF BYTES").expect("the downloaded file is written");

    let path = cache
        .put_file("book-1", BookFormat::Pdf, &source)
        .expect("the downloaded file is cached");

    assert_eq!(
        path,
        cache
            .root()
            .join("book-1-834feba16ee53314277b995adfd0538c.pdf")
    );
    assert_eq!(
        std::fs::read(&path).expect("the book is readable"),
        b"PDF BYTES"
    );
    assert!(!source.exists(), "the source file moved into the cache");
    assert_eq!(cache.get("book-1", BookFormat::Pdf), Some(path));
    assert!(cache.contains("book-1", BookFormat::Pdf));
    assert_eq!(cache.get("book-1", BookFormat::Epub), None);
    assert_eq!(cache.total_bytes(), 9);

    remove_dir(&dir);
}

#[test]
fn a_file_moved_into_the_cache_leaves_no_temp_file_behind() {
    let dir = temp_dir("cache-put-file-atomic");
    let cache = BookCache::new(&dir, 1024).expect("the cache opens");
    let source = dir
        .join("opds")
        .join("books")
        .join("download-dune.epub.tmp");
    std::fs::write(&source, b"EPUB BYTES").expect("the downloaded file is written");

    let path = cache
        .put_file("book-1", BookFormat::Epub, &source)
        .expect("the downloaded file is cached");

    let leftovers: Vec<PathBuf> = std::fs::read_dir(cache.root())
        .expect("the books directory lists")
        .map(|entry| entry.expect("the entry reads").path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == std::ffi::OsStr::new("tmp"))
        })
        .collect();
    assert!(leftovers.is_empty(), "the move left {leftovers:?} behind");
    assert_eq!(
        std::fs::read(&path).expect("the book is readable"),
        b"EPUB BYTES"
    );

    remove_dir(&dir);
}

#[test]
fn two_concurrent_writes_over_the_budget_each_keep_their_book() {
    let dir = temp_dir("cache-concurrent");
    // Room for both books below, never for the two of them and these three.
    let cache = Arc::new(BookCache::new(&dir, 200).expect("the cache opens"));
    for key in ["old-1", "old-2", "old-3"] {
        cache
            .put(key, BookFormat::Epub, &[b'o'; 50])
            .expect("the old book is cached");
    }
    let barrier = Arc::new(Barrier::new(2));

    let writes: Vec<_> = [("first", BookFormat::Epub), ("second", BookFormat::Pdf)]
        .into_iter()
        .map(|(key, format)| {
            let cache = Arc::clone(&cache);
            let barrier = Arc::clone(&barrier);
            std::thread::spawn(move || {
                barrier.wait();
                cache.put(key, format, &[b'n'; 100])
            })
        })
        .collect();
    let paths: Vec<PathBuf> = writes
        .into_iter()
        .map(|write| {
            write
                .join()
                .expect("the writing thread does not panic")
                .expect("the book is cached")
        })
        .collect();

    for path in &paths {
        assert!(
            path.is_file(),
            "a concurrent write evicted {path:?} after returning it"
        );
        assert_eq!(
            std::fs::read(path).expect("the book is readable"),
            [b'n'; 100]
        );
    }

    remove_dir(&dir);
}
