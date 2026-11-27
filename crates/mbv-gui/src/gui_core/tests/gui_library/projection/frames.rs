//! Tests of the Music destination's neutral frames (`gui-component-architecture`
//! design D6 and D5, tasks 2.1 and 2.2): the union's artist tree becomes one
//! `GuiListFrame` with a row per role it emits and its A to Z rail, and the
//! picked subject becomes one `GuiHeroFrame` whose body is the album's
//! tracklist or the artist page's grouped tracks. The tests read the frames the
//! projection mints from `App` data, so they guard the mapping and not a
//! hand-built frame.

use super::*;
use crate::bridge::frame::hero::GuiHeroBodyFrame;
use crate::bridge::frame::library::{
    GuiDestinationList, GuiLibraryDetail, GuiMusicDetail, GuiMusicList,
};
use crate::bridge::frame::list::{
    GuiListFrame, GuiListHeadingFrame, GuiListRowFrame, GuiMetaKindFrame, GuiMetaSegmentFrame,
    GuiRowActionId, GuiRowKey, GuiRowMediaKind, GuiRowRole, GuiRowThumbFrame,
};

/// The Music list's neutral frame over `app`'s projection, as the neutral
/// section carries it.
fn music_list_frame(app: &mut App) -> GuiListFrame {
    GuiMusicList::from_projection(0, &gui_music_projection(app, 0)).list_frame()
}

/// The Music Hero's neutral frame over `app`'s projection, as the neutral
/// section carries it, with `playing_track_id` as the playhead fact.
fn music_hero_frame(
    app: &mut App,
    playing_track_id: Option<&str>,
) -> crate::bridge::frame::hero::GuiHeroFrame {
    GuiMusicDetail::from_projection(
        &gui_music_projection(app, 0),
        None,
        &[],
        playing_track_id.map(str::to_owned),
    )
    .hero_frame()
    .expect("the picked album has a Hero")
}

/// The row `key` names, in paint order.
fn row<'a>(frame: &'a GuiListFrame, key: &str) -> &'a GuiListRowFrame {
    frame
        .rows
        .iter()
        .find(|row| row.key.as_str() == key)
        .unwrap_or_else(|| panic!("the list holds no row {key}"))
}

/// The body list of `hero`, which both Music subjects carry.
fn workspace_body(hero: &crate::bridge::frame::hero::GuiHeroFrame) -> &GuiListFrame {
    let GuiHeroBodyFrame::Workspace(body) = &hero.body else {
        panic!("the Music Hero paints a Workspace body");
    };
    body
}

/// Two Beastie Boys albums, the fixture every Music frame test reads.
fn two_albums() -> App {
    app_with_stored_groups(
        vec![
            stored_album("alb-ill", "Licensed to Ill", "Beastie Boys", 1986),
            stored_album("alb-paul", "Paul's Boutique", "Beastie Boys", 1989),
        ],
        Vec::new(),
    )
}

/// A letter heading above the first artist of its letter (design D6): a
/// `Heading` row that paints no press and holds no child.
#[test]
fn the_music_tree_heads_each_letter_with_a_heading_row() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = two_albums();

    let frame = music_list_frame(&mut app);

    let heading = row(&frame, "letter:B");
    assert_eq!(heading.role, GuiRowRole::Heading);
    assert_eq!(heading.cells.title, "B");
    assert_eq!(heading.hover_actions.actions, Vec::new());
    assert!(!heading.expandable);
}

/// The tree's top-level artist row (design D6): a `Root` that opens, carries
/// its art, and offers the open control alone while the Service names no
/// artist item.
#[test]
fn the_music_tree_roots_each_artist() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = two_albums();

    let frame = music_list_frame(&mut app);

    let artist = row(&frame, "artist:fallback:Beastie Boys");
    assert_eq!(artist.role, GuiRowRole::Root);
    assert_eq!(artist.depth, 0);
    assert_eq!(artist.cells.title, "Beastie Boys");
    assert_eq!(
        artist.art,
        Some(GuiRowThumbFrame::NoSource(GuiRowMediaKind::Audio)),
        "an artist the Service names no image for paints the audio icon"
    );
    assert!(artist.expandable);
    assert!(artist.hover_actions.toggle);
    assert_eq!(
        artist.hover_actions.actions,
        Vec::new(),
        "an artist the Service does not resolve names no item to play"
    );
}

/// An album row under its artist (design D6): a `Branch` at depth one, whose
/// year paints the trailing cell and whose hover offers play, enqueue, and
/// shuffle beside the open control.
#[test]
fn the_music_tree_branches_each_album() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = two_albums();

    let frame = music_list_frame(&mut app);

    let album = row(&frame, "album:alb-ill");
    assert_eq!(album.role, GuiRowRole::Branch);
    assert_eq!(album.depth, 1);
    assert_eq!(album.cells.title, "Licensed to Ill");
    assert_eq!(
        album.cells.trailing,
        Some(GuiMetaSegmentFrame {
            text: "1986".to_owned(),
            kind: GuiMetaKindFrame::Date,
        })
    );
    assert_eq!(album.art, None, "a nested row paints no thumb");
    assert!(!album.playing);
    assert!(album.expandable);
    assert!(album.hover_actions.toggle);
    assert_eq!(
        album.hover_actions.actions,
        vec![
            GuiRowActionId::Play,
            GuiRowActionId::Enqueue,
            GuiRowActionId::Shuffle,
        ]
    );
}

/// A track row under its album (design D6): a `Leaf` at depth two, whose
/// number and duration paint the number and trailing cells and whose hover
/// offers play and enqueue alone.
#[test]
fn the_music_tree_leaves_each_track() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = two_albums();
    app.seed_album_track_items_for_test(
        "alb-ill",
        vec![
            cached_track("trk-1", "Rhymin & Stealin", 1, 248),
            cached_track("trk-2", "The New Style", 2, 275),
        ],
    );

    let frame = music_list_frame(&mut app);

    let track = row(&frame, "track:trk-1");
    assert_eq!(track.role, GuiRowRole::Leaf);
    assert_eq!(track.depth, 2);
    assert_eq!(track.cells.number.as_deref(), Some("1"));
    assert_eq!(track.cells.title, "Rhymin & Stealin");
    assert_eq!(
        track.cells.trailing,
        Some(GuiMetaSegmentFrame {
            text: "4:08".to_owned(),
            kind: GuiMetaKindFrame::Time,
        })
    );
    assert!(!track.playing, "the tree paints no playing mark");
    assert!(!track.expandable);
    assert_eq!(
        track.hover_actions.actions,
        vec![GuiRowActionId::Play, GuiRowActionId::Enqueue]
    );
}

/// The rail spans A to Z and anchors each letter on the first artist row under
/// it (design D6): a letter no artist carries paints disabled.
#[test]
fn the_music_rail_anchors_the_first_artist_of_each_letter() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = two_albums();

    let frame = music_list_frame(&mut app);

    let letters = frame.letters.as_ref().expect("Music paints a rail");
    assert_eq!(letters.letters.len(), 26);
    let anchored: Vec<(char, Option<&str>)> = letters
        .letters
        .iter()
        .filter(|letter| letter.letter == 'A' || letter.letter == 'B')
        .map(|letter| (letter.letter, letter.first.as_ref().map(GuiRowKey::as_str)))
        .collect();
    assert_eq!(
        anchored,
        [('A', None), ('B', Some("artist:fallback:Beastie Boys")),]
    );
}

/// The album subject's body (design D5): the picked album's tracklist as one
/// Workspace list, whose header names the table.
#[test]
fn the_album_hero_body_is_its_tracklist() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = two_albums();
    app.seed_album_track_items_for_test(
        "alb-ill",
        vec![
            cached_track("trk-1", "Rhymin & Stealin", 1, 248),
            cached_track("trk-2", "The New Style", 2, 275),
        ],
    );
    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::ShowDetail {
            item_id: "alb-ill".into(),
        },
    );

    let hero = music_hero_frame(&mut app, Some("trk-1"));

    assert_eq!(hero.detail.label, "Licensed to Ill");
    let body = workspace_body(&hero);
    assert_eq!(
        body.header.heading,
        GuiListHeadingFrame::Title("Tracklist".to_owned())
    );
    let rows: Vec<(GuiRowRole, Option<&str>, &str)> = body
        .rows
        .iter()
        .map(|row| {
            (
                row.role,
                row.cells.number.as_deref(),
                row.cells.title.as_str(),
            )
        })
        .collect();
    assert_eq!(
        rows,
        [
            (GuiRowRole::Leaf, Some("1"), "Rhymin & Stealin"),
            (GuiRowRole::Leaf, Some("2"), "The New Style"),
        ]
    );
    let playing: Vec<bool> = body.rows.iter().map(|row| row.playing).collect();
    assert_eq!(
        playing,
        [true, false],
        "the row whose track plays at the playhead keeps its own mark"
    );
}

/// The album block's pills (design D5): the track count typed as a count and
/// the total time typed as a time, so a reader paints each in its own colour.
#[test]
fn the_album_hero_pills_type_the_count_and_the_time() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = two_albums();
    app.seed_album_track_items_for_test(
        "alb-ill",
        vec![cached_track("trk-1", "Rhymin & Stealin", 1, 248)],
    );
    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::ShowDetail {
            item_id: "alb-ill".into(),
        },
    );

    let hero = music_hero_frame(&mut app, None);

    let pills: Vec<Vec<(String, GuiMetaKindFrame)>> = hero
        .detail
        .pills
        .iter()
        .map(|pill| {
            pill.segments
                .iter()
                .map(|segment| (segment.text.clone(), segment.kind))
                .collect()
        })
        .collect();
    assert_eq!(
        pills,
        [
            vec![
                ("1".to_owned(), GuiMetaKindFrame::Count),
                (" track".to_owned(), GuiMetaKindFrame::Plain),
            ],
            vec![("4:08".to_owned(), GuiMetaKindFrame::Time)],
        ]
    );
}

/// The artist page's body (design D5, the `gui-client` spec's artist page
/// album label): one `Heading` row per album over that album's track rows, and
/// no press on a label.
#[test]
fn the_artist_page_body_heads_each_album() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = two_albums();
    app.seed_album_track_items_for_test(
        "alb-ill",
        vec![cached_track("trk-1", "Rhymin & Stealin", 1, 248)],
    );
    app.seed_album_track_items_for_test(
        "alb-paul",
        vec![cached_track("trk-3", "Shake Your Rump", 1, 195)],
    );
    seed_page_pick(&mut app, PagePick::UnionArtist);

    let hero = music_hero_frame(&mut app, None);

    let body = workspace_body(&hero);
    let rows: Vec<(GuiRowRole, &str)> = body
        .rows
        .iter()
        .map(|row| (row.role, row.cells.title.as_str()))
        .collect();
    assert_eq!(
        rows,
        [
            (GuiRowRole::Heading, "Licensed to Ill · 1986"),
            (GuiRowRole::Leaf, "Rhymin & Stealin"),
            (GuiRowRole::Heading, "Paul's Boutique · 1989"),
            (GuiRowRole::Leaf, "Shake Your Rump"),
        ]
    );
    let label = row(body, "album-label:alb-ill");
    assert_eq!(label.hover_actions.actions, Vec::new());
    assert!(!label.expandable);
}

/// Switching to Music sends its list and Hero frames (task 2.12): the neutral
/// Library section carries the list part's artist tree and the detail part's
/// picked-album Hero.
#[test]
fn switching_to_music_sends_its_list_and_hero_frames() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = app_with_stored_groups(
        vec![stored_album(
            "alb-ill",
            "Licensed to Ill",
            "Beastie Boys",
            1986,
        )],
        Vec::new(),
    );

    let (neutral, GuiDestinationList::Music(list), GuiLibraryDetail::Music(detail)) =
        neutral_library_pass(&mut app)
    else {
        panic!("the active destination is Music");
    };

    assert_eq!(neutral.list, list.list_frame());
    assert_eq!(neutral.hero, detail.hero_frame());
}
