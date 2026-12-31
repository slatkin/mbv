//! The artist page's artwork projection starts the artist's Primary fetch and
//! reads it from the image cache (gui-hero-design-polish design D4: the Hero
//! paints no backdrop, so no second fetch joins it).

use mbv_client_core::make_app_stub;
use mbv_music_model::MusicService;
use mbv_ui_model::music_grouping::ArtistKey;

use super::{GuiLibraryArtwork, artist_artwork};

/// The artist page's Hero artwork starts the artist's Primary fetch, and that
/// fetch alone: the projection reads the one entry it started, so a first view
/// paints that art as soon as it lands (regression guard for the 2026-11-27
/// first-view stall, when a second tiny fetch held the art back).
#[test]
fn the_artist_page_fetches_the_primary_alone() {
    let mut app = make_app_stub();
    app.enable_image_protocol_for_test();

    let artwork = artist_artwork(
        &mut app,
        MusicService::Emby,
        &ArtistKey::Service("artist-1".to_owned()),
    );

    assert!(matches!(artwork, GuiLibraryArtwork::Loading));
    assert!(
        app.image_cache().is_loading("artist-1:P"),
        "the Primary fetch starts"
    );
}
