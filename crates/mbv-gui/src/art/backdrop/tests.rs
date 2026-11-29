//! The backdrop encoder's contract (design D4 of `gui-hero-design-polish`):
//! undecodable bytes give nothing, and the cache id names the source, the
//! size, the strength, and the version. Every fixture is in memory.

use super::{BackdropRequest, BackdropStyle, backdrop_jpeg};

/// The baked width the tests use.
const WIDTH: u32 = 600;

#[test]
fn undecodable_bytes_give_none() {
    assert_eq!(
        backdrop_jpeg(b"not an image", WIDTH, BackdropStyle::Music),
        None
    );
}

#[test]
fn the_cache_id_names_the_source_size_strength_and_version() {
    let request = BackdropRequest {
        key: "item-1:P:BD".to_owned(),
        width: 1200,
        style: BackdropStyle::Video,
    };

    assert_eq!(request.cache_id(), "backdrop:item-1:P:BD:1200:560:0.55:v1");
}
