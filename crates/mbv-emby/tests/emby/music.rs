use mbv_emby::{music_album, music_group, music_track};
use mbv_emby_model::test_support::make_item;
use mbv_emby_model::{EmbyArtistRef, EmbyImageTags, TICKS_PER_SECOND};

#[test]
fn album_with_artist_items_pairs_maps_to_artist_refs() {
    let mut item = make_item("An Album", "MusicAlbum");
    item.id = "album-1".into();
    item.artist = "Album Artist".into();
    item.artist_items = vec![
        EmbyArtistRef {
            name: "Album Artist".into(),
            id: "artist-1".into(),
        },
        EmbyArtistRef {
            name: "Feat".into(),
            id: "artist-2".into(),
        },
    ];
    item.production_year = 1999;
    item.child_count = Some(12);

    let album = music_album(&item);
    assert_eq!(album.id, "album-1");
    assert_eq!(album.name, "An Album", "the raw display name is kept");
    assert_eq!(album.artist, "Album Artist");
    assert_eq!(album.year, 1999);
    assert_eq!(album.child_count, Some(12));
    assert_eq!(
        album.artist_refs,
        vec![
            mbv_music_model::MusicArtistRef {
                id: "artist-1".into(),
                name: "Album Artist".into()
            },
            mbv_music_model::MusicArtistRef {
                id: "artist-2".into(),
                name: "Feat".into()
            }
        ]
    );
    assert_eq!(album.cover_id, None, "no Primary tag means no cover id");
}

#[test]
fn folder_album_without_artist_keeps_empty_artist_and_primary_cover() {
    let mut item = make_item("2020 - Some Folder Album", "MusicAlbum");
    item.id = "album-2".into();
    item.is_folder = true;
    item.image_tags = EmbyImageTags {
        primary: "tag123".into(),
        ..EmbyImageTags::default()
    };

    let album = music_album(&item);
    assert_eq!(album.artist, "");
    assert_eq!(
        album.artist_refs,
        [] as [mbv_music_model::MusicArtistRef; 0]
    );
    assert_eq!(album.cover_id.as_deref(), Some("album-2"));
}

#[test]
fn track_maps_disc_number_and_seconds_from_ticks() {
    let mut item = make_item("Track Title", "Audio");
    item.id = "track-1".into();
    item.album_id = "album-1".into();
    item.parent_index_number = 2;
    item.index_number = 7;
    item.runtime_ticks = 187 * TICKS_PER_SECOND + 5_000_000;
    item.artist = "Album Artist".into();
    item.track_artist = "Track Artist".into();

    let track = music_track(&item);
    assert_eq!(track.id, "track-1");
    assert_eq!(track.title, "Track Title");
    assert_eq!(track.album_id, "album-1");
    assert_eq!(track.disc, 2);
    assert_eq!(track.number, 7);
    assert_eq!(track.duration_secs, 187);
    assert_eq!(track.artist, "Track Artist", "the track artist wins");
}

#[test]
fn track_without_track_artist_falls_back_to_album_artist() {
    let mut item = make_item("Track", "Audio");
    item.artist = "Album Artist".into();
    assert_eq!(music_track(&item).artist, "Album Artist");
}

#[test]
fn group_keeps_unknown_child_count_as_none() {
    let mut item = make_item("Genre", "MusicGenre");
    item.id = "group-1".into();
    item.child_count = None;
    let group = music_group(&item);
    assert_eq!(group.id, "group-1");
    assert_eq!(group.name, "Genre");
    assert_eq!(group.child_count, None);
}
