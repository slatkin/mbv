//! Tests of the Music destination's neutral list acts (gui-component-architecture
//! design D7, task 13.11): the core resolves an act keyed by a row's stable
//! identity to the command the destination's own press, hover, and menu paths
//! send. The Emby boundary is the in-memory mock transport, so no request
//! leaves the process.

use super::*;
use crate::bridge::frame::list::{GuiRowActionId, GuiRowKey};
use crate::bridge::intent::GuiListAct;
use rstest::rstest;

/// The command the active Music destination resolves `act` to, over a stub
/// `App` whose store holds two albums of one artist and the second album's
/// cached tracklist: the first album is the Hero's pick, and the second
/// carries the track row.
fn resolved(act: &GuiListAct) -> Option<GuiLibraryCommand> {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = app_with_stored_groups(
        vec![
            stored_album("alb-ill", "Licensed to Ill", "Beastie Boys", 1986),
            stored_album("alb-paul", "Paul's Boutique", "Beastie Boys", 1989),
        ],
        Vec::new(),
    );
    app.seed_album_track_items_for_test(
        "alb-paul",
        vec![cached_track("trk-2", "Shake Your Rump", 1, 195)],
    );
    with_stub_gui(&mut app, |core| core.resolve_library_list(act))
}

/// Contract (design D7; change `add-subsonic-service` design D3): a
/// double-click on a track row plays that track; an open press on an album
/// whose tracklist the projection does not hold loads the album's tracks; and a
/// right press on an album row opens the menu keyed by the album's stable id.
/// An artist row groups albums, so its menu, Play, Enqueue, and Shuffle all
/// name the artist's albums in the union's order.
#[rstest]
#[case::activate_track(
    GuiListAct::Activate(GuiRowKey::new("track:trk-2")),
    Some(GuiLibraryCommand::PlayMusic {
        dest: MusicDestination::emby(0),
        target: MusicRowTarget::Track {
            album_id: "alb-paul".to_string(),
            track_id: "trk-2".to_string(),
        },
    }),
)]
#[case::toggle_album(
    GuiListAct::Toggle(GuiRowKey::new("album:alb-ill"), true),
    Some(GuiLibraryCommand::OpenAlbum {
        dest: MusicDestination::emby(0),
        album_id: "alb-ill".to_string(),
    }),
)]
#[case::menu_album(
    GuiListAct::Menu(GuiRowKey::new("album:alb-paul")),
    Some(GuiLibraryCommand::RowMenu {
        row: GuiLibraryMenuRow::Music {
            dest: MusicDestination::emby(0),
            target: MusicRowTarget::Album("alb-paul".to_string()),
        },
    }),
)]
#[case::menu_artist(
    GuiListAct::Menu(GuiRowKey::new("artist:fallback:Beastie Boys")),
    Some(GuiLibraryCommand::RowMenu {
        row: GuiLibraryMenuRow::Music {
            dest: MusicDestination::emby(0),
            target: MusicRowTarget::Artist(vec![
                "alb-ill".to_string(),
                "alb-paul".to_string(),
            ]),
        },
    }),
)]
#[case::play_artist(
    GuiListAct::RowAction(
        GuiRowKey::new("artist:fallback:Beastie Boys"),
        GuiRowActionId::Play,
    ),
    Some(GuiLibraryCommand::PlayMusic {
        dest: MusicDestination::emby(0),
        target: MusicRowTarget::Artist(vec![
            "alb-ill".to_string(),
            "alb-paul".to_string(),
        ]),
    }),
)]
#[case::shuffle_artist(
    GuiListAct::RowAction(
        GuiRowKey::new("artist:fallback:Beastie Boys"),
        GuiRowActionId::Shuffle,
    ),
    Some(GuiLibraryCommand::Shuffle {
        row: GuiLibraryMenuRow::Music {
            dest: MusicDestination::emby(0),
            target: MusicRowTarget::Artist(vec![
                "alb-ill".to_string(),
                "alb-paul".to_string(),
            ]),
        },
    }),
)]
fn music_list_acts_resolve_to_the_commands_their_rows_run(
    #[case] act: GuiListAct,
    #[case] expected: Option<GuiLibraryCommand>,
) {
    assert_eq!(resolved(&act), expected);
}
