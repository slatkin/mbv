use super::*;
use crate::library_hero::{ArtworkShape, ArtworkSource};
use crate::meta::meta_rows_text;
use crate::meta::{MetaKind, MetaSegment};
use mbv_emby_model::test_support::make_item;
use mbv_emby_model::{EmbyItem, TICKS_PER_SECOND};
use mbv_music_model::MusicAlbum;
use mbv_queue::ServiceKind;
use rstest::rstest;

const MINUTE: i64 = 60 * TICKS_PER_SECOND;

fn series() -> EmbyItem {
    let mut item = make_item("Ann Droid", "Series");
    item.production_year = 2026;
    item.premiere_date = "2026-07-16".into();
    item.runtime_ticks = 28 * MINUTE;
    item.genres = vec!["Science Fiction".into()];
    item
}

fn episode(premiere_date: &str, runtime_minutes: i64) -> EmbyItem {
    let mut item = make_item("Episode 1", "Episode");
    item.premiere_date = premiere_date.into();
    item.runtime_ticks = runtime_minutes * MINUTE;
    item
}

/// The focused Workspace swaps the episode's overview and Primary still
/// into the hero; unfocused keeps the show-level ones.
#[rstest]
#[case::focused(true, "Episode overview")]
#[case::unfocused(false, "Series overview")]
fn workspace_focus_swaps_episode_overview_and_artwork(
    #[case] workspace_focused: bool,
    #[case] expected_overview: &str,
) {
    let mut series = series();
    series.overview = "Series overview".into();
    series.image_tags.primary = "series-poster".into();
    let mut episode = episode("2026-07-20", 25);
    episode.overview = "Episode overview".into();
    let data =
        hero_content_series_with_episode(&series, Some(&episode), workspace_focused, Some(11));
    assert_eq!(data.overview.as_deref(), Some(expected_overview));
    let source = data.facts.artwork.source.expect("artwork source");
    let ArtworkSource::Emby {
        item_id,
        image_types,
        ..
    } = source
    else {
        panic!("emby artwork source");
    };
    if workspace_focused {
        assert_eq!(item_id, episode.id);
        assert_eq!(image_types, vec!["Primary".to_string()]);
        assert_eq!(data.facts.artwork.shape, ArtworkShape::Landscape);
    } else {
        assert_eq!(item_id, series.id);
    }
}

/// The hero meta rows follow the Workspace selection: focused shows the
/// selected episode's air date and duration; unfocused shows the show's
/// year range and no duration row. The show's season count and network
/// are show-level rows in both states. Per-row fallback when the episode
/// does not carry the value.
#[rstest]
#[case::focused_episode_overrides_both(
    true,
    Some(("2026-07-20", 25)),
    &["SCIENCE FICTION", "20 Jul 2026", "25:00", "11 Seasons", "NBC"],
)]
#[case::unfocused_shows_year_range_and_no_duration(
    false,
    Some(("2026-07-20", 25)),
    &["SCIENCE FICTION", "2026 - Present", "11 Seasons", "NBC"],
)]
#[case::focused_without_episode_keeps_series_rows(
    true,
    None,
    &["SCIENCE FICTION", "16 Jul 2026", "28:00", "11 Seasons", "NBC"],
)]
#[case::episode_without_date_keeps_series_date(
    true,
    Some(("", 25)),
    &["SCIENCE FICTION", "16 Jul 2026", "25:00", "11 Seasons", "NBC"],
)]
#[case::episode_without_runtime_keeps_series_duration(
    true,
    Some(("2026-07-20", 0)),
    &["SCIENCE FICTION", "20 Jul 2026", "28:00", "11 Seasons", "NBC"],
)]
fn workspace_selection_overlays_air_date_and_duration(
    #[case] workspace_focused: bool,
    #[case] selection: Option<(&str, i64)>,
    #[case] expected: &[&str],
) {
    let mut show = series();
    show.studios = vec!["NBC".into()];
    let episode = selection.map(|(date, minutes)| episode(date, minutes));
    let data =
        hero_content_series_with_episode(&show, episode.as_ref(), workspace_focused, Some(11));
    assert_eq!(meta_rows_text(&data.facts.meta_rows), expected);
    assert_eq!(
        data.facts.duration_row.is_some(),
        workspace_focused,
        "duration row presence follows workspace focus"
    );
}

/// The Series line types its year range as a Date segment; the genre
/// after it stays Plain (design D14).
#[test]
fn series_line_types_year_range_as_date() {
    let data = hero_content_emby(&series());
    assert_eq!(
        data.facts.meta_rows[0].first(),
        Some(&MetaSegment::new("2026", MetaKind::Date)),
    );
}

/// An episode's Hero leads with its own `Primary` still, so Home heroes paint
/// the episode, not the series (user-reported regression: the `Thumb`-first
/// series chain addresses the series). The series-addressed kinds stay as the
/// fallback for an episode that declares no still.
#[test]
fn episode_hero_art_leads_with_its_own_still() {
    let mut item = episode("2026-07-20", 25);
    item.series_id = "series-1".into();
    item.image_tags.primary = "episode-still".into();
    item.image_tags.series_thumb = "series-thumb".into();
    let artwork = emby_artwork_policy(&item);
    assert_eq!(artwork.shape, ArtworkShape::Landscape);
    let Some(ArtworkSource::Emby {
        item_id,
        image_types,
        ..
    }) = artwork.source
    else {
        panic!("emby artwork source");
    };
    assert_eq!(item_id, item.id);
    assert_eq!(
        image_types,
        vec![
            "Primary".to_string(),
            "Thumb".to_string(),
            "Backdrop".to_string(),
            "Logo".to_string(),
        ]
    );
}

/// The Emby arm of the Service-neutral album source keeps the shared album
/// chain under the album's `{id}:P` key (add-subsonic-service design D2): a row
/// retyped to a neutral album row fetches the art the Emby-typed row fetched, so
/// its cache entry is the one that already painted. The album's own `Primary`
/// leads, because a container that declares one is what Emby serves; the
/// `AudioChild` lookup only rescues an album that declares none.
#[test]
fn an_emby_album_row_keeps_the_album_card_key() {
    let album = MusicAlbum {
        id: "album-1".into(),
        name: "Licensed to Ill".into(),
        artist: "Beastie Boys".into(),
        artist_refs: Vec::new(),
        year: 1986,
        child_count: Some(13),
        cover_id: Some("album-1".into()),
    };

    let Some(ArtworkSource::Emby {
        cache_key,
        image_types,
        ..
    }) = music_album_source(&album, ServiceKind::Emby)
    else {
        panic!("emby album source");
    };
    assert_eq!(cache_key, "album-1:P");
    assert_eq!(
        image_types,
        vec!["Primary".to_string(), "AudioChild".to_string()]
    );
}

/// The Subsonic arm of the Service-neutral album source names the cover the
/// server puts on the album's folder entry (add-subsonic-service design D13).
#[test]
fn a_subsonic_album_row_names_its_folder_cover() {
    let album = MusicAlbum {
        id: "folder-1".into(),
        name: "Licensed to Ill".into(),
        artist: "Beastie Boys".into(),
        artist_refs: Vec::new(),
        year: 1986,
        child_count: Some(13),
        cover_id: Some("cover-1".into()),
    };

    assert_eq!(
        music_album_source(&album, ServiceKind::Subsonic),
        Some(ArtworkSource::SubsonicCover {
            cover_id: "cover-1".into(),
        })
    );
}

/// An album the server gives no cover id declares no source, so its row and
/// Hero issue no fetch and paint the media-kind placeholder.
#[test]
fn a_subsonic_album_row_with_no_cover_names_no_source() {
    let album = MusicAlbum {
        id: "folder-1".into(),
        name: "Untitled".into(),
        artist: String::new(),
        artist_refs: Vec::new(),
        year: 0,
        child_count: None,
        cover_id: None,
    };

    assert_eq!(music_album_source(&album, ServiceKind::Subsonic), None);
}
