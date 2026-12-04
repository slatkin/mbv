//! Task 6.1: `Snapcast` artwork is keyed by the absolute URL the stream
//! reports, so a new track's cover never reuses another URL's bytes.

use mbv_images::snapcast_art_cache_key;

#[test]
fn a_snapcast_key_names_the_art_url_and_changes_with_it() {
    let url = "http://coverartarchive.org/release/abc/16940576164-250.jpg";
    let key = snapcast_art_cache_key(url);

    assert_eq!(key, snapcast_art_cache_key(url));
    assert_ne!(
        key,
        snapcast_art_cache_key(&url.replace("250.jpg", "500.jpg"))
    );
    assert!(key.starts_with("snapcast:"));
    let hash = key.trim_start_matches("snapcast:");
    assert_eq!(hash.len(), 16, "the key holds a compact URL identity");
    assert!(
        !hash.contains([':', '/', '?']),
        "the URL's separators stay out of the key"
    );
}
