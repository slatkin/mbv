//! The icon registry's two maps (design D1 of `add-miniview-navigation-rail`):
//! the Emby collection type's icon, and the stable text key's inverse. No test
//! opens a window, sleeps, or reaches the core.

use rstest::rstest;

use super::GuiLibraryIcon;

/// Contract (design D1; spec *Each library type has one icon*): every Emby
/// collection type design D1 lists has its own icon, and a missing or an
/// unknown one takes the folder icon.
#[rstest]
#[case::movies(Some("movies"), GuiLibraryIcon::Movies)]
#[case::tvshows(Some("tvshows"), GuiLibraryIcon::Tv)]
#[case::music(Some("music"), GuiLibraryIcon::Music)]
#[case::music_videos(Some("musicvideos"), GuiLibraryIcon::MusicVideos)]
#[case::home_videos(Some("homevideos"), GuiLibraryIcon::HomeVideos)]
#[case::audiobooks(Some("audiobooks"), GuiLibraryIcon::Audiobooks)]
#[case::books(Some("books"), GuiLibraryIcon::Books)]
#[case::games(Some("games"), GuiLibraryIcon::Games)]
#[case::boxsets(Some("boxsets"), GuiLibraryIcon::Collections)]
#[case::playlists(Some("playlists"), GuiLibraryIcon::Playlists)]
#[case::live_tv(Some("livetv"), GuiLibraryIcon::LiveTv)]
#[case::missing(None, GuiLibraryIcon::Folder)]
#[case::unknown(Some("photos"), GuiLibraryIcon::Folder)]
fn the_collection_type_names_the_library_icon(
    #[case] collection_type: Option<&str>,
    #[case] icon: GuiLibraryIcon,
) {
    assert_eq!(
        GuiLibraryIcon::from_collection_type(collection_type),
        icon,
        "the collection type {collection_type:?} painted another icon"
    );
}

/// Contract (design D1; spec *The user can override a library's icon*): every
/// icon's text key reads back to that same icon, so a key names one icon and
/// two icons never share one.
#[test]
fn every_icons_key_reads_back_to_the_same_icon() {
    let unmatched = GuiLibraryIcon::ALL
        .iter()
        .copied()
        .filter(|icon| GuiLibraryIcon::from_key(icon.key()) != Some(*icon))
        .collect::<Vec<_>>();

    assert!(
        unmatched.is_empty(),
        "these icons' keys do not name them: {unmatched:?}"
    );
}
