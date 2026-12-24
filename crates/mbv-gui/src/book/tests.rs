//! Unit tests of the book host's own arithmetic and bounds: the scale
//! quantization, the pixel cap, the resource cache, and the URL vocabulary.
//! The host's contract with the window — a hit, a miss, a stale session, a
//! page, and the prefetch — lives in `window/net/tests.rs`, where the provider
//! that raises the requests runs.

use mbv_ebook::PdfPageInfo;

use super::{BookRoute, Lru, page_scale, page_url, quantize_scale_bp, resource_url};

/// The natural size of a US Letter page, in points.
fn letter() -> PdfPageInfo {
    PdfPageInfo {
        width_points: 612.0,
        height_points: 792.0,
    }
}

/// A scale within half a step of a step quantizes to that step, so a resize
/// that moves the zoom by a few percent keeps the pages already rendered (D6).
#[test]
fn a_scale_within_half_a_step_quantizes_to_the_step() {
    assert_eq!(quantize_scale_bp(10_000), 10_000);
    assert_eq!(quantize_scale_bp(10_100), 10_000);
    assert_eq!(quantize_scale_bp(10_200), 10_000);
    assert_eq!(quantize_scale_bp(10_300), 10_500);
}

/// A scale of nothing still asks for the smallest step: a page rendered at
/// zero pixels would be no page at all.
#[test]
fn a_scale_of_nothing_quantizes_to_the_smallest_step() {
    assert_eq!(quantize_scale_bp(0), 500);
}

/// A page that fits the pixel cap renders at the scale the request asked for.
#[test]
fn a_page_under_the_pixel_cap_renders_at_the_scale_asked_for() {
    assert!((page_scale(letter(), 20_000) - 2.0).abs() < f32::EPSILON);
}

/// A page whose scaled pixels would pass 40 megapixels renders at the largest
/// scale that fits, not at the one asked for (D6): a five-metre `MediaBox`
/// at 2.0x would otherwise rasterize 100 megapixels.
#[test]
fn a_page_over_the_pixel_cap_renders_at_the_scale_that_fits() {
    let huge = PdfPageInfo {
        width_points: 5_000.0,
        height_points: 5_000.0,
    };
    let scale = f64::from(page_scale(huge, 20_000));
    let pixels = 5_000.0 * 5_000.0 * scale * scale;
    assert!(pixels <= 40_000_000.0, "{pixels}");
    assert!((scale - 1.2649).abs() < 0.001, "{scale}");
}

/// A page with no area at all renders at the scale asked for: there is nothing
/// to cap, and a zero-sized page has nothing to draw.
#[test]
fn a_page_with_no_area_renders_at_the_scale_asked_for() {
    let empty = PdfPageInfo {
        width_points: 0.0,
        height_points: 0.0,
    };
    assert!((page_scale(empty, 15_000) - 1.5).abs() < f32::EPSILON);
}

/// The cache drops the least recently used entry, not the oldest one: a read
/// makes its entry the newest (D6).
#[test]
fn the_cache_evicts_the_least_recently_used_entry() {
    let mut cache = Lru::new(2);
    cache.insert("a", 1);
    cache.insert("b", 2);
    assert_eq!(cache.get(&"a"), Some(&1));
    cache.insert("c", 3);
    assert_eq!(cache.get(&"b"), None);
    assert_eq!(cache.get(&"a"), Some(&1));
    assert_eq!(cache.get(&"c"), Some(&3));
}

/// A key the cache already holds keeps its place and takes the new value, so a
/// re-rendered page does not evict one nobody asked for again.
#[test]
fn storing_a_held_key_replaces_it_without_evicting() {
    let mut cache = Lru::new(2);
    cache.insert("a", 1);
    cache.insert("b", 2);
    cache.insert("a", 3);
    assert_eq!(cache.get(&"a"), Some(&3));
    assert_eq!(cache.get(&"b"), Some(&2));
}

/// A resource URL carries its session and its path, slashes and spaces
/// included, back to the route the provider parses (D6).
#[test]
fn a_resource_url_names_its_session_and_its_path() {
    let url = resource_url(7, "OEBPS/text/chapter 1.xhtml");
    let path = url
        .strip_prefix("mbv-book://localhost")
        .expect("the URL names the scheme host the route reads");
    assert_eq!(
        BookRoute::parse(path),
        Some(BookRoute::Resource {
            session_id: 7,
            path: "OEBPS/text/chapter 1.xhtml".to_owned(),
        })
    );
}

/// A page URL carries its session, its page, and its scale (D6).
#[test]
fn a_page_url_names_its_session_its_page_and_its_scale() {
    let url = page_url(3, 42, 15_000);
    let path = url
        .strip_prefix("mbv-book://localhost")
        .expect("the URL names the scheme host the route reads");
    assert_eq!(
        BookRoute::parse(path),
        Some(BookRoute::Page {
            session_id: 3,
            page_idx: 42,
            scale_bp: 15_000,
        })
    );
}

/// A path this scheme does not define names no route, so the request settles
/// empty instead of reaching the host (gap G8).
#[test]
fn a_path_the_scheme_does_not_define_names_no_route() {
    for path in [
        "/",
        "/7",
        "/7/res",
        "/7/nothing/x",
        "/seven/res/x",
        "/7/page/1",
        "/7/page/two/10000",
        "/7/page/1/ten-thousand",
    ] {
        assert_eq!(BookRoute::parse(path), None, "{path}");
    }
}
