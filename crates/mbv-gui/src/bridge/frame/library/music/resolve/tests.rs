//! Tests of the Music destination's list-act resolution (`gui-component-architecture`
//! design D7, task 3.1): one case per act the destination accepts, each asserting
//! the command the window's own press, key, and hover paths send today, and the
//! explicit no-op the acts the window runs itself resolve to.

use rstest::rstest;

use crate::bridge::frame::library::{
    GuiMusicArtistPageFrame, GuiMusicHeroFrame, GuiRowArtFrame, GuiRowMediaKindFrame,
};
use crate::bridge::frame::list::{GuiChoiceId, GuiChoiceKey, GuiRowActionId, GuiRowKey};
use crate::bridge::intent::{GuiListAct, GuiListHeaderAct};
use crate::bridge::library::GuiLibraryCommand;
use crate::gui_core::{
    GuiCollectionNoun, GuiCollectionSet, GuiCollectionTarget, GuiCollections, GuiLibraryMenuRow,
    GuiListSort, GuiMusicAlbum,
};

use super::*;

/// One track row's frame over `id`.
fn frame_track(id: &str) -> GuiMusicTrackFrame {
    GuiMusicTrackFrame {
        track_id: id.to_owned(),
        name: id.to_owned(),
        number: 1,
        duration: "3:00".to_owned(),
    }
}

/// One album row's frame over `id`, with `tracks` as the cached tracklist.
fn frame_album(id: &str, tracks: Option<Vec<GuiMusicTrackFrame>>) -> GuiMusicAlbumFrame {
    GuiMusicAlbumFrame {
        album_id: id.to_owned(),
        name: id.to_owned(),
        year: "1986".to_owned(),
        tracks,
        total: None,
    }
}

/// One artist row's frame over `key`, with `albums` under it.
fn frame_artist(key: GuiArtistKey, albums: Vec<GuiMusicAlbumFrame>) -> GuiMusicArtistFrame {
    GuiMusicArtistFrame {
        artist_key: key,
        name: "Beastie Boys".to_owned(),
        sort_letter: 'B',
        albums,
        art: GuiRowArtFrame::NoSource,
        media: GuiRowMediaKindFrame::Audio,
    }
}

/// The Music list the resolver tests address: a Service artist with one loaded
/// album and one album whose tracklist has not landed, and a fallback artist
/// the Service does not resolve.
fn music_list() -> GuiMusicList {
    GuiMusicList {
        lib_idx: 3,
        collections: GuiCollections::new(
            GuiCollectionTarget::Music(3),
            &GuiCollectionSet::All,
            GuiCollectionNoun::Groups,
            [("grp-1", "Hip-Hop")],
        ),
        loading: false,
        failure: None,
        artists: vec![
            frame_artist(
                GuiArtistKey::Service("art-1".to_owned()),
                vec![
                    frame_album("alb-ill", Some(vec![frame_track("trk-1")])),
                    frame_album("alb-paul", None),
                ],
            ),
            frame_artist(GuiArtistKey::Fallback("Nobody".to_owned()), Vec::new()),
        ],
    }
}

/// The Music detail the resolver tests address, with `subject` as the picked
/// Hero.
fn music_detail(subject: GuiMusicHeroSubjectFrame) -> GuiMusicDetail {
    GuiMusicDetail {
        hero: Some(GuiMusicHeroFrame {
            artist: "Beastie Boys".to_owned(),
            collections: vec!["Hip-Hop".to_owned()],
            album_count: 2,
            artist_tracks: None,
            subject,
            menu: Vec::new(),
        }),
        art: None,
        playing_track_id: None,
    }
}

/// The command `act` resolves to for `list`, with `detail` carried and no open
/// album row.
fn resolved(
    list: &GuiMusicList,
    detail: Option<&GuiMusicDetail>,
    act: &GuiListAct,
) -> Option<GuiLibraryCommand> {
    resolve(
        &GuiMusicListContext {
            list,
            detail,
            open_albums_in_view: &[],
        },
        act,
    )
}

/// A press picks the row (gui-music-artist-page design D6): an artist row picks
/// the artist page, an album row picks the album, a track row picks its album,
/// and a letter heading picks nothing.
#[rstest]
#[case::artist(
    GuiRowKey::new("artist:service:art-1"),
    Some(GuiLibraryCommand::ShowArtist {
        lib_idx: 3,
        artist_key: GuiArtistKey::Service("art-1".to_owned()),
    })
)]
#[case::album(
    GuiRowKey::new("album:alb-paul"),
    Some(GuiLibraryCommand::ShowDetail {
        item_id: "alb-paul".to_owned(),
    })
)]
#[case::track(
    GuiRowKey::new("track:trk-1"),
    Some(GuiLibraryCommand::ShowDetail {
        item_id: "alb-ill".to_owned(),
    })
)]
#[case::letter_heading(GuiRowKey::new("letter:B"), None)]
fn a_press_sends_the_rows_pick(
    #[case] key: GuiRowKey,
    #[case] expected: Option<GuiLibraryCommand>,
) {
    let list = music_list();

    let command = resolved(&list, None, &GuiListAct::Press(key));

    assert_eq!(command, expected);
}

/// A track's double-click plays it (gui-music-artist-page design D6): the
/// carried album subject plays the track alone, and the carried artist page
/// plays the page's album sequence.
#[rstest]
#[case::album_subject(
    GuiMusicHeroSubjectFrame::Album(GuiMusicAlbumFrame::from(&GuiMusicAlbum {
        album_id: "alb-ill".to_owned(),
        name: "Licensed to Ill".to_owned(),
        year: "1986".to_owned(),
        tracks: None,
        total: None,
    })),
    GuiLibraryCommand::Play {
        item_id: "trk-1".to_owned(),
    }
)]
#[case::artist_page(
    GuiMusicHeroSubjectFrame::Artist(GuiMusicArtistPageFrame {
        artist_key: GuiArtistKey::Service("art-1".to_owned()),
        albums: vec![frame_album("alb-ill", None), frame_album("alb-paul", None)],
        years: None,
    }),
    GuiLibraryCommand::PlayArtistTrack {
        album_ids: vec!["alb-ill".to_owned(), "alb-paul".to_owned()],
        track_id: "trk-1".to_owned(),
    }
)]
fn activating_a_track_plays_it_under_the_carried_subject(
    #[case] subject: GuiMusicHeroSubjectFrame,
    #[case] expected: GuiLibraryCommand,
) {
    let list = music_list();
    let detail = music_detail(subject);

    let command = resolved(
        &list,
        Some(&detail),
        &GuiListAct::Activate(GuiRowKey::new("track:trk-1")),
    );

    assert_eq!(command, Some(expected));
}

/// A parent row's double-click flips its open node, which the window owns: the
/// `Toggle` act carries the state it wants, so the resolver sends nothing.
#[test]
fn activating_a_parent_row_sends_no_command() {
    let list = music_list();

    let command = resolved(
        &list,
        None,
        &GuiListAct::Activate(GuiRowKey::new("album:alb-ill")),
    );

    assert_eq!(command, None);
}

/// The open control's press loads an album whose tracklist has not landed, and
/// sends nothing for a loaded album, a close, or an artist row.
#[rstest]
#[case::unloaded_album_opened(
    GuiRowKey::new("album:alb-paul"),
    true,
    Some(GuiLibraryCommand::OpenAlbum {
        album_id: "alb-paul".to_owned(),
    })
)]
#[case::loaded_album_opened(GuiRowKey::new("album:alb-ill"), true, None)]
#[case::unloaded_album_closed(GuiRowKey::new("album:alb-paul"), false, None)]
#[case::artist_opened(GuiRowKey::new("artist:service:art-1"), true, None)]
fn a_toggle_loads_the_album_it_opens(
    #[case] key: GuiRowKey,
    #[case] open: bool,
    #[case] expected: Option<GuiLibraryCommand>,
) {
    let list = music_list();

    let command = resolved(&list, None, &GuiListAct::Toggle(key, open));

    assert_eq!(command, expected);
}

/// The context menu's press names the row's item, and a fallback artist names
/// none.
#[rstest]
#[case::album(
    GuiRowKey::new("album:alb-ill"),
    Some(GuiLibraryCommand::RowMenu {
        row: GuiLibraryMenuRow::Item("alb-ill".to_owned()),
    })
)]
#[case::service_artist(
    GuiRowKey::new("artist:service:art-1"),
    Some(GuiLibraryCommand::RowMenu {
        row: GuiLibraryMenuRow::Item("art-1".to_owned()),
    })
)]
#[case::fallback_artist(GuiRowKey::new("artist:fallback:Nobody"), None)]
fn a_menu_press_names_the_rows_item(
    #[case] key: GuiRowKey,
    #[case] expected: Option<GuiLibraryCommand>,
) {
    let list = music_list();

    let command = resolved(&list, None, &GuiListAct::Menu(key));

    assert_eq!(command, expected);
}

/// A hover control's press runs the command the row's keys run
/// (gui-row-hover-actions design D3, D4), and Shuffle runs the row's own menu
/// entry — which a track, no collection, does not offer.
#[rstest]
#[case::album_play(
    GuiRowKey::new("album:alb-ill"),
    GuiRowActionId::Play,
    Some(GuiLibraryCommand::Play {
        item_id: "alb-ill".to_owned(),
    })
)]
#[case::track_enqueue(
    GuiRowKey::new("track:trk-1"),
    GuiRowActionId::Enqueue,
    Some(GuiLibraryCommand::AddToQueue {
        item_id: "trk-1".to_owned(),
    })
)]
#[case::service_artist_shuffle(
    GuiRowKey::new("artist:service:art-1"),
    GuiRowActionId::Shuffle,
    Some(GuiLibraryCommand::Shuffle {
        row: GuiLibraryMenuRow::Item("art-1".to_owned()),
    })
)]
#[case::track_shuffle(GuiRowKey::new("track:trk-1"), GuiRowActionId::Shuffle, None)]
#[case::fallback_artist_play(GuiRowKey::new("artist:fallback:Nobody"), GuiRowActionId::Play, None)]
fn a_row_action_runs_the_rows_control(
    #[case] key: GuiRowKey,
    #[case] action: GuiRowActionId,
    #[case] expected: Option<GuiLibraryCommand>,
) {
    let list = music_list();

    let command = resolved(&list, None, &GuiListAct::RowAction(key, action));

    assert_eq!(command, expected);
}

/// The header's Refresh reloads the destination in place and names the open
/// album rows the list paints in view (gui-list-header-buttons design D7).
#[test]
fn the_header_refresh_names_the_open_albums_in_view() {
    let list = music_list();
    let open_albums = vec!["alb-ill".to_owned()];

    let command = resolve(
        &GuiMusicListContext {
            list: &list,
            detail: None,
            open_albums_in_view: &open_albums,
        },
        &GuiListAct::Header(GuiListHeaderAct::Refresh),
    );

    assert_eq!(
        command,
        Some(GuiLibraryCommand::Refresh {
            album_ids: open_albums,
        })
    );
}

/// The header acts Music runs in the window alone send no command: it carries
/// no sort control, and Expand all and Collapse all change only the open nodes.
#[rstest]
#[case::sort(GuiListHeaderAct::Sort(GuiListSort::Title))]
#[case::expand_all(GuiListHeaderAct::ExpandAll)]
#[case::collapse_all(GuiListHeaderAct::CollapseAll)]
fn the_headers_window_acts_send_no_command(#[case] act: GuiListHeaderAct) {
    let list = music_list();

    let command = resolved(&list, None, &GuiListAct::Header(act));

    assert_eq!(command, None);
}

/// A collection dropdown's press runs the selector's own press
/// (gui-collection-dropdown design D5), and a choice id Music carries no
/// control for runs nothing.
#[rstest]
#[case::all(
    GuiChoiceId::new("collections"),
    GuiChoiceKey::new(""),
    Some(GuiLibraryCommand::CollectionAll {
        target: GuiCollectionTarget::Music(3),
    })
)]
#[case::collection(
    GuiChoiceId::new("collections"),
    GuiChoiceKey::new("grp-1"),
    Some(GuiLibraryCommand::CollectionToggle {
        target: GuiCollectionTarget::Music(3),
        key: "grp-1".to_owned(),
    })
)]
#[case::unknown_control(GuiChoiceId::new("view"), GuiChoiceKey::new(""), None)]
fn a_choice_press_runs_the_selectors_press(
    #[case] id: GuiChoiceId,
    #[case] key: GuiChoiceKey,
    #[case] expected: Option<GuiLibraryCommand>,
) {
    let list = music_list();

    let command = resolved(&list, None, &GuiListAct::Choose(id, key));

    assert_eq!(command, expected);
}

/// The acts Music does not accept run nothing: it carries no rename draft, and
/// the rows-in-view report belongs to LIST BASE (design D3).
#[rstest]
#[case::rename(GuiListAct::Rename(GuiRowKey::new("album:alb-ill"), "New".to_owned()))]
#[case::rows_in_view(GuiListAct::RowsInView(vec![GuiRowKey::new("album:alb-ill")]))]
fn an_act_music_does_not_accept_runs_nothing(#[case] act: GuiListAct) {
    let list = music_list();

    let command = resolved(&list, None, &act);

    assert_eq!(command, None);
}
