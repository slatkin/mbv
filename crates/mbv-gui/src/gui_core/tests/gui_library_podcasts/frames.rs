//! Tests of the Podcasts destination's neutral frames
//! (`gui-component-architecture` design D6 and D5, task 2.8): the selection's
//! episode list becomes one `GuiListFrame` with a row per role it emits and its
//! A to Z rail, and the selected episode becomes one `GuiHeroFrame` with no
//! body band. The tests read the frames the projection mints from `App` data,
//! so they guard the mapping and not a hand-built frame.

use super::*;
use crate::bridge::frame::hero::{GuiHeroBodyFrame, GuiHeroFrame};
use crate::bridge::frame::library::{
    GuiDestinationList, GuiLibraryDetail, GuiPodcastsDetail, GuiPodcastsList,
};
use crate::bridge::frame::list::{
    GuiHomeRowStateFrame, GuiListFrame, GuiListRowFrame, GuiMetaKindFrame, GuiMetaSegmentFrame,
    GuiRowActionId, GuiRowKey, GuiRowRole,
};

/// The episode identity the frame paints (row 10.1): the provider's show and
/// episode ids encoded as one opaque string.
fn episode_id(show: &str, episode: &str) -> String {
    crate::gui_core::GuiPodcastEpisodeId::new(show.to_owned(), episode.to_owned()).encode()
}

/// The episode list's neutral frame over `app`'s projection, as the neutral
/// section carries it.
fn list_frame(app: &mut App) -> GuiListFrame {
    GuiPodcastsList::from_projection(1, &gui_podcasts_projection(app, 1)).list_frame()
}

/// The selected episode's neutral Hero over `app`'s projection, as the neutral
/// section carries it.
fn hero_frame(app: &mut App) -> GuiHeroFrame {
    GuiPodcastsDetail::from_projection(&gui_podcasts_projection(app, 1))
        .hero_frame()
        .expect("the first episode has a Hero")
}

/// The row `key` names, in paint order.
fn row<'a>(frame: &'a GuiListFrame, key: &str) -> &'a GuiListRowFrame {
    frame
        .rows
        .iter()
        .find(|row| row.key.as_str() == key)
        .unwrap_or_else(|| panic!("the list holds no row {key}"))
}

/// A letter heading above the first episode of its letter (design D6): a
/// `Heading` row that paints no press, and the rail's anchor for that letter.
/// The list paints the rail under a name sort alone.
#[test]
fn the_episode_list_heads_each_letter_with_a_heading_row() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = projection_app();
    set_gui_list_sort(&mut app, GuiSortTarget::Podcasts(1), GuiListSort::Title);

    let frame = list_frame(&mut app);

    let heading = row(&frame, "podcasts-letter:O");
    assert_eq!(heading.role, GuiRowRole::Heading);
    assert_eq!(heading.cells.title, "O");
    assert_eq!(heading.hover_actions.actions, Vec::new());
    assert!(!heading.expandable);
    // The rail letter reads the title after its leading article, so `A Old`
    // sits under `O`.
    let first_o = episode_id("show-a", "a-old");
    let first_b = episode_id("show-b", "b-new");
    let letters = frame.letters.as_ref().expect("a name sort paints a rail");
    let anchored: Vec<(char, Option<&str>)> = letters
        .letters
        .iter()
        .filter(|letter| letter.letter == 'O' || letter.letter == 'B')
        .map(|letter| (letter.letter, letter.first.as_ref().map(GuiRowKey::as_str)))
        .collect();
    assert_eq!(
        anchored,
        [('B', Some(first_b.as_str())), ('O', Some(first_o.as_str())),],
        "each letter anchors on the first episode under it"
    );
}

/// An episode row (design D6): a flat `Leaf` at depth zero, whose show paints
/// the subtitle, whose publish date paints the trailing cell as a date, and
/// whose carried play state rides the row. Its hover offers play and enqueue.
#[test]
fn the_episode_list_leaves_each_episode() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = projection_app();

    let frame = list_frame(&mut app);

    let episode = row(&frame, &episode_id("show-b", "b-new"));
    assert_eq!(episode.role, GuiRowRole::Leaf);
    assert_eq!(episode.depth, 0);
    assert_eq!(episode.cells.title, "B New");
    assert_eq!(episode.cells.subtitle.as_deref(), Some("Show B"));
    assert_eq!(
        episode.cells.trailing,
        Some(GuiMetaSegmentFrame {
            text: mbv_ui_model::ui_util::fmt_publish_date_short(1_800_000_000),
            kind: GuiMetaKindFrame::Date,
        })
    );
    assert_eq!(
        episode.play,
        Some(GuiHomeRowStateFrame::Ordinary),
        "an episode with no progress is ordinary"
    );
    assert!(!episode.playing);
    assert_eq!(episode.span, None);
    assert!(!episode.expandable);
    assert_eq!(
        episode.hover_actions.actions,
        vec![GuiRowActionId::Play, GuiRowActionId::Enqueue]
    );
}

/// The episode Hero's bands (design D5): the parent show titles the header and
/// the episode's own name paints the detail's name line, one step smaller. A
/// Podcasts Hero carries no Workspace, so it paints no body band.
#[test]
fn the_episode_hero_paints_no_body_band() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = projection_app();

    let hero = hero_frame(&mut app);

    assert_eq!(hero.header.title, "Show B");
    assert_eq!(hero.detail.label, "B New");
    assert_eq!(hero.detail.name.as_deref(), Some("B New"));
    assert!(hero.detail.name_episode);
    assert_eq!(hero.body, GuiHeroBodyFrame::None);
}

/// Switching to Podcasts sends its list and Hero frames (task 2.12): the
/// neutral Library section carries the episode list and the selected
/// episode's Hero.
#[test]
fn switching_to_podcasts_sends_its_list_and_hero_frames() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = projection_app();

    let (neutral, GuiDestinationList::Podcasts(list), GuiLibraryDetail::Podcasts(detail)) =
        neutral_library_pass(&mut app)
    else {
        panic!("the active destination is Podcasts");
    };

    assert_eq!(neutral.list, list.list_frame());
    assert_eq!(neutral.hero, detail.hero_frame());
}
