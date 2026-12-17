//! The artist page's album sections under the Hero's body (change
//! `artist-page-album-sections` design D4, task 3.2): the section the body
//! opens on its first frame, and the body whose tracks have not all arrived.
//! The parts' looks and the fold are the stylesheet's and the view's work, so
//! no test opens a window, sleeps, or reaches the core.

use super::*;

/// The artist page's Tracklist body identity (change
/// `artist-page-album-sections` design D4): the list whose album sections the
/// Hero seeds.
const ARTIST_BODY: &str = "artist-body";

/// The albums the fixture's artist page carries, in the body's own order.
const ALBUMS: [&str; 2] = ["First", "Second"];

/// The body's key for one of its album sections.
fn album_key(album: &str) -> GuiRowKey {
    GuiRowKey::new(format!("album:{album}"))
}

/// One album heading: the expandable `Heading` row an artist page builds per
/// album.
fn album_row(album: &str) -> GuiListRowFrame {
    GuiListRowFrame {
        expandable: true,
        ..plain_row(album_key(album), GuiRowRole::Heading, album)
    }
}

/// One track row under `album`, playing while the body says so.
fn track_row(album: &str, track: usize, playing: bool) -> GuiListRowFrame {
    GuiListRowFrame {
        playing,
        ..plain_row(
            GuiRowKey::new(format!("track:{album}:{track}")),
            GuiRowRole::Leaf,
            &format!("Track {}", track + 1),
        )
    }
}

/// An artist page's Tracklist body: each album's heading with two tracks under
/// it, and the playing track in `playing`'s album.
fn tracklist_body(playing: Option<usize>) -> GuiListFrame {
    let mut rows = Vec::new();
    for (index, album) in ALBUMS.into_iter().enumerate() {
        rows.push(album_row(album));
        for track in 0..2 {
            rows.push(track_row(album, track, playing == Some(index)));
        }
    }
    GuiListFrame {
        id: GuiListId::new(ARTIST_BODY),
        shape: GuiListShape::Tree,
        rows: rows.into(),
        ..body()
    }
}

/// The same body before its tracks arrive: every album heading, and not one
/// track row under any of them.
fn headings_only_body() -> GuiListFrame {
    GuiListFrame {
        id: GuiListId::new(ARTIST_BODY),
        shape: GuiListShape::Tree,
        rows: ALBUMS.into_iter().map(album_row).collect(),
        ..body()
    }
}

/// The body of an artist page whose first album landed with no track: its
/// heading with no row under it, and the second album's tracks.
fn empty_first_album_body() -> GuiListFrame {
    GuiListFrame {
        id: GuiListId::new(ARTIST_BODY),
        shape: GuiListShape::Tree,
        rows: vec![
            album_row("First"),
            album_row("Second"),
            track_row("Second", 0, false),
            track_row("Second", 1, false),
        ]
        .into(),
        ..body()
    }
}

/// The artist page's Hero: the fixture's Hero with a Tracklist body whose
/// playing row sits in `playing`'s album, and every track list landed.
fn artist_page(playing: Option<usize>) -> GuiHeroFrame {
    GuiHeroFrame {
        body: GuiHeroBodyFrame::Tracklist {
            list: tracklist_body(playing),
            sections_landed: true,
            section_seed: None,
            section_rows: GuiSectionRowsFrame::Plain,
            section_art: Vec::new(),
        },
        ..hero()
    }
}

/// Contract (change `artist-page-album-sections` design D4, defect 2): an
/// album whose track list landed with no track counts as arrived. With two
/// albums, one of them empty, and nothing playing, the body decides its default
/// on its first frame, so it opens no section and does not wait for a track to
/// play.
#[test]
fn an_album_that_landed_empty_counts_as_arrived() {
    let fixture = Fixture::built(GuiHeroFrame {
        body: GuiHeroBodyFrame::Tracklist {
            list: empty_first_album_body(),
            sections_landed: true,
            section_seed: None,
            section_rows: GuiSectionRowsFrame::Plain,
            section_art: Vec::new(),
        },
        ..hero()
    });
    assert_eq!(
        fixture.lists.state(&GuiListId::new(ARTIST_BODY)).sections,
        Some(None),
        "an album that landed empty kept the body from deciding its default"
    );
}

/// Contract (change `artist-page-album-sections` design D4, task 3.2): the
/// artist page's first frame opens the playing track's album, and a later
/// frame whose playing row sits in another album leaves that section open — a
/// track change opens no section and closes none.
#[test]
fn a_seeded_body_keeps_its_open_section_when_the_playing_row_moves() {
    let mut fixture = Fixture::built(artist_page(Some(0)));
    let body = GuiListId::new(ARTIST_BODY);
    assert_eq!(
        fixture.lists.state(&body).sections,
        Some(Some(album_key("First"))),
        "the first frame did not open the playing track's album"
    );

    fixture.pick(artist_page(Some(1)), Some(GuiRowKey::new(ITEM)));

    assert_eq!(
        fixture.lists.state(&body).sections,
        Some(Some(album_key("First"))),
        "a track change in another album moved the open section"
    );
}

/// Contract (change `artist-page-album-sections` design D4, task 3.2): a body
/// whose track lists are still loading decides nothing, and the frame that
/// reports them landed opens the default.
#[test]
fn a_body_whose_tracks_have_not_arrived_seeds_no_section_until_they_do() {
    let mut fixture = Fixture::built(GuiHeroFrame {
        body: GuiHeroBodyFrame::Tracklist {
            list: headings_only_body(),
            sections_landed: false,
            section_seed: None,
            section_rows: GuiSectionRowsFrame::Plain,
            section_art: Vec::new(),
        },
        ..hero()
    });
    let body = GuiListId::new(ARTIST_BODY);
    assert_eq!(
        fixture.lists.state(&body).sections,
        None,
        "a body whose tracks had not arrived opened a section"
    );

    fixture.pick(artist_page(Some(1)), Some(GuiRowKey::new(ITEM)));

    assert_eq!(
        fixture.lists.state(&body).sections,
        Some(Some(album_key("Second"))),
        "the arriving track rows did not open the playing track's album"
    );
}

/// Contract: an artist page Hero paints its default art when no album section
/// is expanded, switches to the expanded album's art when a section opens, and
/// restores the default when collapsed.
#[test]
fn expanded_album_section_switches_hero_art_and_collapse_restores_default() {
    let default_src = "mbv-art://localhost/card/default".to_owned();
    let first_src = "mbv-art://localhost/card/first".to_owned();
    let second_src = "mbv-art://localhost/card/second".to_owned();
    let mut fixture = Fixture::built(GuiHeroFrame {
        art: Some(GuiArtRef::Image {
            src: default_src.clone(),
        }),
        body: GuiHeroBodyFrame::Tracklist {
            list: tracklist_body(None),
            sections_landed: true,
            section_seed: None,
            section_rows: GuiSectionRowsFrame::Plain,
            section_art: vec![
                (
                    album_key("First"),
                    GuiArtRef::Image {
                        src: first_src.clone(),
                    },
                ),
                (
                    album_key("Second"),
                    GuiArtRef::Image {
                        src: second_src.clone(),
                    },
                ),
            ],
        },
        ..hero()
    });
    let body = GuiListId::new(ARTIST_BODY);

    assert_eq!(
        attribute_values(&fixture.doc, "src"),
        [default_src.as_str()]
    );

    fixture.lists.set_section(&body, Some(album_key("Second")));
    poll_until_idle(&mut fixture.doc);
    assert_eq!(attribute_values(&fixture.doc, "src"), [second_src.as_str()]);

    fixture.lists.set_section(&body, None);
    poll_until_idle(&mut fixture.doc);
    assert_eq!(
        attribute_values(&fixture.doc, "src"),
        [default_src.as_str()]
    );
}
