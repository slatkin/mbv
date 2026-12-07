//! Task 9.5 of `add-subsonic-service`, design D13: a Subsonic cover is keyed
//! by its library, its cover id, and the requested size, so no credential
//! reaches the key, and the artwork source's `Debug` redacts the password.

use mbv_images::{
    ImageRendition, ImageSource, RowRendition, RowSize, subsonic_cover_cache_key,
    subsonic_cover_size,
};
use rstest::rstest;

#[test]
fn a_cover_key_names_the_library_the_cover_and_the_size() {
    assert_eq!(
        subsonic_cover_cache_key("folder-1", "cover-1", 128),
        "subsonic:folder-1:cover-1:128"
    );
}

#[rstest]
#[case::row(
    ImageRendition::Row(RowRendition {
        size: RowSize::Compact,
        square: true,
        emby: None,
    }),
    128
)]
#[case::hero(ImageRendition::Hero, 600)]
fn a_cover_fetch_asks_the_size_its_rendition_needs(
    #[case] rendition: ImageRendition,
    #[case] size: u32,
) {
    assert_eq!(subsonic_cover_size(&rendition), size);
}

#[test]
fn the_source_debug_redacts_the_password() {
    let source = ImageSource::Subsonic {
        server_url: "https://music.example".to_owned(),
        username: "listener".to_owned(),
        password: "sesame".to_owned(),
    };

    let rendered = format!("{source:?}");

    assert!(rendered.contains("<redacted>"));
    assert!(!rendered.contains("sesame"));
}
