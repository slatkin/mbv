//! The Shows list and its rows (designs D6 and D5 of
//! `gui-component-architecture`): the All series tree and the flat New and
//! Upcoming lists as one [`GuiListFrame`], with the list's header facts, its
//! letter rail, and the one notice it paints.

use std::sync::Arc;

use crate::bridge::frame::library::collections::collections_choice;
use crate::bridge::frame::library::{GuiRowArtFrame, GuiRowMediaKindFrame, row_thumb_frame};
use crate::bridge::frame::list::{
    GUI_RAIL_LETTERS, GuiChoiceEntryFrame, GuiChoiceFrame, GuiChoiceId, GuiChoiceKey,
    GuiChoiceMarkFrame, GuiHomeRowStateFrame, GuiLetterFrame, GuiLettersFrame, GuiListFilterFrame,
    GuiListFrame, GuiListHeaderFrame, GuiListHeadingFrame, GuiListId, GuiListNoticeFrame,
    GuiListRefreshFrame, GuiListRowFrame, GuiListShape, GuiMetaKindFrame, GuiMetaSegmentFrame,
    GuiRowActionId, GuiRowActionsFrame, GuiRowCellsFrame, GuiRowKey, GuiRowRole,
    GuiServiceMarkFrame,
};
use crate::gui_core::gui_library::list_notice::list_notice as notice;
use crate::gui_core::gui_library::neutral_common::duration_segment;
use crate::gui_core::gui_library::neutral_common::letter_heading;
use crate::gui_core::{
    GuiDestinationKind, GuiLibraryView, GuiShowsEpisodeRow, GuiShowsProjection, GuiShowsRow,
    GuiShowsSeasonNode, GuiShowsSeries,
};

use super::super::{episode_row_id, season_row_id, series_row_id};
use super::{COLLECTIONS_CHOICE_ID, TEXTS, VIEW_CHOICE_ID};

/// The Shows list's neutral frame (design D6): the All series tree or the flat
/// New and Upcoming list, with its header facts, its letter rail, and its one
/// notice.
pub(super) fn list_frame(lib_idx: usize, projection: &GuiShowsProjection) -> GuiListFrame {
    let (shape, rows, letters) = match projection.view {
        GuiLibraryView::All => (
            GuiListShape::Tree,
            series_rows(&projection.series),
            series_letters(&projection.series),
        ),
        GuiLibraryView::New | GuiLibraryView::Upcoming => (
            GuiListShape::Flat,
            projection.rows.iter().map(flat_row).collect(),
            flat_letters(&projection.rows),
        ),
        GuiLibraryView::Favourites
        | GuiLibraryView::FavouriteShows
        | GuiLibraryView::FavouriteEpisodes => (GuiListShape::Flat, Vec::new(), None),
    };
    // The frame carries the core's pick where the list paints it: the All
    // tree's series and the New list's row. An Upcoming row is display-only,
    // so the core picks no row there and the press's own fill stands.
    let selected = match projection.view {
        GuiLibraryView::All | GuiLibraryView::New => {
            projection.selected.as_deref().map(GuiRowKey::new)
        }
        GuiLibraryView::Upcoming
        | GuiLibraryView::Favourites
        | GuiLibraryView::FavouriteShows
        | GuiLibraryView::FavouriteEpisodes => None,
    };
    GuiListFrame {
        id: GuiListId::new(format!("shows:{lib_idx}:{}", projection.view.key())),
        shape,
        selected,
        header: Box::new(list_header(lib_idx, projection)),
        rows: Arc::from(rows),
        letters,
        notice: list_notice(projection),
    }
}

/// The list header's facts (design D6): the Emby mark, the view dropdown and —
/// on an aggregate destination's All list — the member-library selector beside
/// it, the New view's sort control, the refresh control, the All tree's Expand
/// all and Collapse all controls, and the `/` filter field.
fn list_header(lib_idx: usize, projection: &GuiShowsProjection) -> GuiListHeaderFrame {
    let tree = projection.view == GuiLibraryView::All;
    GuiListHeaderFrame {
        heading: GuiListHeadingFrame::Mark(GuiServiceMarkFrame::Emby),
        sort: projection.sort.clone(),
        choices: header_choices(lib_idx, projection),
        filter: Some(GuiListFilterFrame {
            placeholder: "Filter shows".to_owned(),
            label: "Filter series".to_owned(),
        }),
        refresh: GuiListRefreshFrame::Idle,
        expand_all: tree,
        collapse_all: tree,
    }
}

/// The header's dropdowns (design D6, D7; change `aggregate-libraries` design
/// D4): the view dropdown every Shows list paints, and the member-library
/// selector an aggregate All list paints beside it.
fn header_choices(lib_idx: usize, projection: &GuiShowsProjection) -> Vec<GuiChoiceFrame> {
    let mut choices = vec![view_choice(lib_idx, projection)];
    if let Some(collections) = projection.collections.as_ref() {
        choices.push(collections_choice(COLLECTIONS_CHOICE_ID, collections));
    }
    choices
}

/// The view dropdown's data (design D6, D7): the active view's own label as
/// the trigger, every choice the destination offers with its checked flag, the
/// radio mark its single choice paints, and no filter row.
fn view_choice(lib_idx: usize, projection: &GuiShowsProjection) -> GuiChoiceFrame {
    let destination = GuiDestinationKind::Shows { lib_idx };
    GuiChoiceFrame {
        id: GuiChoiceId::new(VIEW_CHOICE_ID),
        label: projection.view.label().to_owned(),
        mark: GuiChoiceMarkFrame::Radio,
        filter: None,
        entries: GuiLibraryView::choices(destination)
            .iter()
            .map(|view| GuiChoiceEntryFrame {
                key: GuiChoiceKey::new(view.key()),
                label: view.label().to_owned(),
                checked: *view == projection.view,
            })
            .collect(),
    }
}

/// The one notice the list paints (design D6): the load line while the list
/// has not landed. The empty state paints no line, as today, and the
/// projection carries no failure fact, so the load line is the only one this
/// list can paint.
fn list_notice(projection: &GuiShowsProjection) -> Option<GuiListNoticeFrame> {
    notice(projection.loading, false, false, &TEXTS)
}

/// The All tree's rows in paint order (design D6): the letter heading above the
/// first series of each letter, then the series, then its seasons, then each
/// season's episodes while that load has landed. The window's open nodes pick
/// the rows it paints.
fn series_rows(series: &[GuiShowsSeries]) -> Vec<GuiListRowFrame> {
    let mut rows = Vec::new();
    let mut heading: Option<char> = None;
    for node in series {
        if heading != Some(node.sort_letter) {
            heading = Some(node.sort_letter);
            rows.push(heading_row(node.sort_letter));
        }
        rows.push(series_row(node));
        for season in &node.seasons {
            rows.push(season_row(node, season));
            rows.extend(season.episodes.iter().flatten().map(tree_episode_row));
        }
    }
    rows
}

/// One letter heading of the tree: a `Heading` row that paints no press.
fn heading_row(letter: char) -> GuiListRowFrame {
    letter_heading(format!("shows-letter:{letter}"), letter)
}

/// One series row: the tree's top-level row, which opens to show its seasons
/// and carries its art thumb. A series is a collection, so its hover offers
/// play, enqueue, and shuffle.
fn series_row(series: &GuiShowsSeries) -> GuiListRowFrame {
    GuiListRowFrame {
        key: GuiRowKey::new(series_row_id(&series.id)),
        role: GuiRowRole::Root,
        depth: 0,
        cells: GuiRowCellsFrame {
            number: None,
            title: series.title.clone(),
            subtitle: None,
            facts: Vec::new(),
            trailing: None,
        },
        play: None,
        playing: false,
        span: None,
        art: Some(row_thumb_frame(
            &GuiRowArtFrame::from(&series.art),
            GuiRowMediaKindFrame::from(series.media),
        )),
        expandable: series.expandable,
        hover_actions: GuiRowActionsFrame {
            actions: vec![
                GuiRowActionId::Play,
                GuiRowActionId::Enqueue,
                GuiRowActionId::Shuffle,
            ],
            toggle: series.expandable,
        },
    }
}

/// One season row: a tree parent at depth one, which opens to show its
/// episodes. A season is a collection, so its hover offers play, enqueue, and
/// shuffle. A season whose episode load has not landed counts as expandable, so
/// its open asks the core for them; a landed season with no episode paints no
/// open control.
fn season_row(series: &GuiShowsSeries, season: &GuiShowsSeasonNode) -> GuiListRowFrame {
    let expandable = season
        .episodes
        .as_ref()
        .is_none_or(|episodes| !episodes.is_empty());
    GuiListRowFrame {
        key: GuiRowKey::new(season_row_id(&series.id, &season.id)),
        role: GuiRowRole::Branch,
        depth: 1,
        cells: GuiRowCellsFrame {
            number: None,
            title: season.name.clone(),
            subtitle: None,
            facts: season_facts(season),
            trailing: None,
        },
        play: None,
        playing: false,
        span: None,
        art: None,
        expandable,
        hover_actions: GuiRowActionsFrame {
            actions: vec![
                GuiRowActionId::Play,
                GuiRowActionId::Enqueue,
                GuiRowActionId::Shuffle,
            ],
            toggle: expandable,
        },
    }
}

/// The season row's one fact: `3 episodes` as one plain segment, singular when
/// one, and empty while the season's episodes have not landed.
fn season_facts(season: &GuiShowsSeasonNode) -> Vec<GuiMetaSegmentFrame> {
    let Some(episodes) = season.episodes.as_ref() else {
        return Vec::new();
    };
    let count = episodes.len();
    vec![GuiMetaSegmentFrame {
        text: format!(
            "{count} {}",
            if count == 1 { "episode" } else { "episodes" }
        ),
        kind: GuiMetaKindFrame::Plain,
    }]
}

/// One episode row of the tree: a leaf at depth two whose key is the tree's own
/// `shows-episode:{id}` encoding. The tree paints no playing mark, so its rows
/// are never the playing row.
fn tree_episode_row(episode: &GuiShowsEpisodeRow) -> GuiListRowFrame {
    episode_row(
        GuiRowKey::new(episode_row_id(&episode.episode_id)),
        2,
        episode,
        false,
    )
}

/// One episode row of the Hero's body: a leaf whose key is the episode's own
/// stable id, the value the Workspace's commands name. `playing` is the carried
/// playhead fact: the row that plays paints its own mark.
pub(super) fn workspace_episode_row(
    episode: &GuiShowsEpisodeRow,
    playing: Option<&str>,
) -> GuiListRowFrame {
    episode_row(
        GuiRowKey::new(episode.episode_id.clone()),
        0,
        episode,
        playing == Some(episode.episode_id.as_str()),
    )
}

/// The cells an episode row carries, on the tree or in the Hero's body: the
/// number and the runtime in the number and trailing cells, and the carried
/// played or resume state.
fn episode_row(
    key: GuiRowKey,
    depth: usize,
    episode: &GuiShowsEpisodeRow,
    playing: bool,
) -> GuiListRowFrame {
    GuiListRowFrame {
        key,
        role: GuiRowRole::Leaf,
        depth,
        cells: GuiRowCellsFrame {
            number: Some(episode.number.to_string()),
            title: episode.name.clone(),
            subtitle: None,
            facts: Vec::new(),
            trailing: duration_segment(&episode.duration),
        },
        play: Some(GuiHomeRowStateFrame::from(&episode.state)),
        playing,
        span: None,
        art: None,
        expandable: false,
        hover_actions: GuiRowActionsFrame {
            actions: vec![GuiRowActionId::Play, GuiRowActionId::Enqueue],
            toggle: false,
        },
    }
}

/// One flat New or Upcoming row: a leaf at depth zero, whose date paints the
/// trailing cell and whose thumb carries the row's art. An Upcoming row is
/// display-only, so it offers no hover action.
fn flat_row(row: &GuiShowsRow) -> GuiListRowFrame {
    GuiListRowFrame {
        key: GuiRowKey::new(row.id.clone()),
        role: GuiRowRole::Leaf,
        depth: 0,
        cells: GuiRowCellsFrame {
            number: None,
            title: row.title.clone(),
            subtitle: row.subtitle.clone(),
            facts: Vec::new(),
            trailing: row.date.clone().map(|date| GuiMetaSegmentFrame {
                text: date,
                kind: GuiMetaKindFrame::Date,
            }),
        },
        play: None,
        playing: false,
        span: None,
        art: Some(row_thumb_frame(
            &GuiRowArtFrame::from(&row.art),
            GuiRowMediaKindFrame::from(row.media),
        )),
        expandable: false,
        hover_actions: GuiRowActionsFrame {
            actions: if row.display_only {
                Vec::new()
            } else {
                vec![GuiRowActionId::Play, GuiRowActionId::Enqueue]
            },
            toggle: false,
        },
    }
}

/// The rail over the All tree (design D6): A to Z, each letter anchored on the
/// first series row under it. `None` while the tree holds no series, so an
/// empty list paints no rail.
fn series_letters(series: &[GuiShowsSeries]) -> Option<GuiLettersFrame> {
    (!series.is_empty()).then(|| GuiLettersFrame {
        letters: GUI_RAIL_LETTERS
            .iter()
            .map(|letter| GuiLetterFrame {
                letter: *letter,
                first: series
                    .iter()
                    .find(|node| node.sort_letter == *letter)
                    .map(|node| GuiRowKey::new(series_row_id(&node.id))),
            })
            .collect(),
    })
}

/// The rail over the flat New rows (design D6): A to Z, each letter anchored on
/// the first row under it. `None` while no row carries a letter, which is the
/// date-sorted New list and every Upcoming list.
fn flat_letters(rows: &[GuiShowsRow]) -> Option<GuiLettersFrame> {
    rows.iter()
        .any(|row| row.sort_letter.is_some())
        .then(|| GuiLettersFrame {
            letters: GUI_RAIL_LETTERS
                .iter()
                .map(|letter| GuiLetterFrame {
                    letter: *letter,
                    first: rows
                        .iter()
                        .find(|row| row.sort_letter == Some(*letter))
                        .map(|row| GuiRowKey::new(row.id.clone())),
                })
                .collect(),
        })
}
