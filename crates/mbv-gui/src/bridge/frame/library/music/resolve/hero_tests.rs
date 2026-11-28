//! Tests of the Music Hero's act resolution (`gui-component-architecture`
//! design D7, task 3.6): one case per act the Hero accepts, each asserting the
//! command the Hero's own controls and its tracklist send today, and the
//! explicit no-op of the acts it carries no control for.

use rstest::rstest;

use crate::bridge::frame::hero::GuiHeroActionId;
use crate::bridge::frame::list::{GuiChoiceId, GuiChoiceKey, GuiRowActionId, GuiRowKey};
use crate::bridge::intent::{GuiListAct, GuiListHeaderAct};
use crate::bridge::library::GuiLibraryCommand;
use crate::gui_core::{GuiLibraryMenuRow, GuiListSort};

use super::*;
use crate::bridge::frame::library::GuiMusicHeroFrame;

/// One track row's frame over `id`.
fn track(id: &str) -> GuiMusicTrackFrame {
    GuiMusicTrackFrame {
        track_id: id.to_owned(),
        name: id.to_owned(),
        number: 1,
        duration: "3:00".to_owned(),
    }
}

/// One album row's frame over `id`, with `tracks` as the cached tracklist.
fn album(id: &str, tracks: Option<Vec<GuiMusicTrackFrame>>) -> GuiMusicAlbumFrame {
    GuiMusicAlbumFrame {
        album_id: id.to_owned(),
        name: id.to_owned(),
        year: "1986".to_owned(),
        tracks,
        total: None,
    }
}

/// The carried detail over `subject`.
fn detail(subject: GuiMusicHeroSubjectFrame) -> GuiMusicDetail {
    GuiMusicDetail {
        hero: Some(GuiMusicHeroFrame {
            artist: "Beastie Boys".to_owned(),
            collections: Vec::new(),
            album_count: 1,
            artist_tracks: None,
            subject,
            menu: Vec::new(),
        }),
        art: None,
        playing_track_id: None,
    }
}

/// The carried detail whose Hero shows one loaded album holding one track.
fn album_detail() -> GuiMusicDetail {
    detail(GuiMusicHeroSubjectFrame::Album(album(
        "alb-1",
        Some(vec![track("trk-1")]),
    )))
}

/// The carried detail whose Hero shows the artist page of two albums, the first
/// loaded and the second not.
fn artist_detail() -> GuiMusicDetail {
    detail(GuiMusicHeroSubjectFrame::Artist(GuiMusicArtistPageFrame {
        artist_key: GuiArtistKey::Service("art-1".to_owned()),
        albums: vec![
            album("alb-1", Some(vec![track("trk-1")])),
            album("alb-2", None),
        ],
        years: None,
    }))
}

/// The album branch's action row sends the album's own commands.
#[rstest]
#[case::play(
    GuiHeroActionId::new("play"),
    GuiLibraryCommand::Play {
        item_id: "alb-1".to_owned(),
    }
)]
#[case::shuffle(
    GuiHeroActionId::new("shuffle"),
    GuiLibraryCommand::Shuffle {
        row: GuiLibraryMenuRow::Item("alb-1".to_owned()),
    }
)]
#[case::enqueue(
    GuiHeroActionId::new("enqueue"),
    GuiLibraryCommand::AddToQueue {
        item_id: "alb-1".to_owned(),
    }
)]
fn an_album_hero_action_runs_the_albums_command(
    #[case] id: GuiHeroActionId,
    #[case] expected: GuiLibraryCommand,
) {
    let command = resolve_hero(&album_detail(), &GuiHeroAct::Action(id));

    assert_eq!(command, Some(expected));
}

/// The artist branch's action row sends the page's album sequence.
#[rstest]
#[case::play(
    GuiHeroActionId::new("play"),
    GuiLibraryCommand::PlayArtist {
        album_ids: vec!["alb-1".to_owned(), "alb-2".to_owned()],
    }
)]
#[case::shuffle(
    GuiHeroActionId::new("shuffle"),
    GuiLibraryCommand::ShuffleArtist {
        album_ids: vec!["alb-1".to_owned(), "alb-2".to_owned()],
    }
)]
#[case::enqueue(
    GuiHeroActionId::new("enqueue"),
    GuiLibraryCommand::AddArtistToQueue {
        album_ids: vec!["alb-1".to_owned(), "alb-2".to_owned()],
    }
)]
fn an_artist_page_hero_action_runs_the_pages_command(
    #[case] id: GuiHeroActionId,
    #[case] expected: GuiLibraryCommand,
) {
    let command = resolve_hero(&artist_detail(), &GuiHeroAct::Action(id));

    assert_eq!(command, Some(expected));
}

/// An action id the Hero paints no control for, and a detail carrying no Hero,
/// run nothing.
#[test]
fn an_unknown_hero_action_sends_no_command() {
    let command = resolve_hero(
        &album_detail(),
        &GuiHeroAct::Action(GuiHeroActionId::new("more")),
    );

    assert_eq!(command, None);
}

/// A detail carrying no Hero paints no control, so its action runs nothing.
#[test]
fn a_detail_with_no_hero_sends_no_action() {
    let detail = GuiMusicDetail {
        hero: None,
        art: None,
        playing_track_id: None,
    };

    let command = resolve_hero(&detail, &GuiHeroAct::Action(GuiHeroActionId::new("play")));

    assert_eq!(command, None);
}

/// The Music Hero paints no favourite heart, so the toggle runs nothing.
#[rstest]
#[case::favourite(true)]
#[case::unfavourite(false)]
fn the_music_hero_paints_no_heart(#[case] favourite: bool) {
    let command = resolve_hero(&album_detail(), &GuiHeroAct::SetFavourite(favourite));

    assert_eq!(command, None);
}

/// A body double-click plays the track under the carried subject: the album
/// branch plays the track alone, and the artist branch plays the page's album
/// sequence from it.
#[rstest]
#[case::album_subject(
    album_detail(),
    GuiLibraryCommand::Play {
        item_id: "trk-1".to_owned(),
    }
)]
#[case::artist_page(
    artist_detail(),
    GuiLibraryCommand::PlayArtistTrack {
        album_ids: vec!["alb-1".to_owned(), "alb-2".to_owned()],
        track_id: "trk-1".to_owned(),
    }
)]
fn a_body_activate_plays_the_track_under_the_subject(
    #[case] detail: GuiMusicDetail,
    #[case] expected: GuiLibraryCommand,
) {
    let command = resolve_hero(
        &detail,
        &GuiHeroAct::Body(GuiListAct::Activate(GuiRowKey::new("trk-1"))),
    );

    assert_eq!(command, Some(expected));
}

/// A body hover control runs the track's own commands: Play plays it, Enqueue
/// appends it, and a track is no collection, so it offers no Shuffle and no
/// Delete.
#[rstest]
#[case::play(
    GuiRowActionId::Play,
    Some(GuiLibraryCommand::Play {
        item_id: "trk-1".to_owned(),
    })
)]
#[case::enqueue(
    GuiRowActionId::Enqueue,
    Some(GuiLibraryCommand::AddToQueue {
        item_id: "trk-1".to_owned(),
    })
)]
#[case::shuffle(GuiRowActionId::Shuffle, None)]
#[case::delete(GuiRowActionId::Delete, None)]
fn a_body_row_action_runs_the_tracks_control(
    #[case] action: GuiRowActionId,
    #[case] expected: Option<GuiLibraryCommand>,
) {
    let command = resolve_hero(
        &album_detail(),
        &GuiHeroAct::Body(GuiListAct::RowAction(GuiRowKey::new("trk-1"), action)),
    );

    assert_eq!(command, expected);
}

/// The body's right press opens the track's own menu, and an album label names
/// no track, so its menu press runs nothing.
#[rstest]
#[case::track(
    GuiRowKey::new("trk-1"),
    Some(GuiLibraryCommand::RowMenu {
        row: GuiLibraryMenuRow::Item("trk-1".to_owned()),
    })
)]
#[case::album_label(GuiRowKey::new("album-label:alb-1"), None)]
fn a_body_menu_press_opens_the_tracks_menu(
    #[case] key: GuiRowKey,
    #[case] expected: Option<GuiLibraryCommand>,
) {
    let command = resolve_hero(&album_detail(), &GuiHeroAct::Body(GuiListAct::Menu(key)));

    assert_eq!(command, expected);
}

/// The acts the tracklist carries no control for run nothing: a press changes
/// nothing, an album label is no track, and the body paints no open control, no
/// rename draft, no header control, and no dropdown.
#[rstest]
#[case::press(GuiListAct::Press(GuiRowKey::new("trk-1")))]
#[case::album_label_activate(GuiListAct::Activate(GuiRowKey::new("album-label:alb-1")))]
#[case::stale_key(GuiListAct::Activate(GuiRowKey::new("gone")))]
#[case::toggle(GuiListAct::Toggle(GuiRowKey::new("trk-1"), true))]
#[case::rename(GuiListAct::Rename(GuiRowKey::new("trk-1"), "New".to_owned()))]
#[case::header_refresh(GuiListAct::Header(GuiListHeaderAct::Refresh))]
#[case::header_sort(GuiListAct::Header(GuiListHeaderAct::Sort(GuiListSort::Title)))]
#[case::choose(GuiListAct::Choose(GuiChoiceId::new("collections"), GuiChoiceKey::new("grp-1")))]
#[case::rows_in_view(GuiListAct::RowsInView(vec![GuiRowKey::new("trk-1")]))]
fn a_body_act_the_tracklist_carries_no_control_for_runs_nothing(#[case] act: GuiListAct) {
    let command = resolve_hero(&album_detail(), &GuiHeroAct::Body(act));

    assert_eq!(command, None);
}
