//! The Shows list's rows and its letter rail (design D6): the All series tree,
//! the flat New and Upcoming list, and the rail each one anchors its letters on.
//! One episode row serves the tree and the Hero's body, and the two differ only
//! in the key they address a row by and in the playing mark.
//!
//! The tree holds every row the projection carries. The window's open nodes and
//! its filter text pick the rows it paints, so the rows here carry no open state
//! and no filtered subset. A season whose episode load has not landed carries no
//! child row and counts as expandable, so its open asks the core for the load.

use crate::bridge::frame::library::{GuiRowArtFrame, GuiRowMediaKindFrame, row_thumb_frame};
use crate::bridge::frame::list::{
    GUI_RAIL_LETTERS, GuiFactColumn, GuiHomeRowStateFrame, GuiLetterFrame, GuiLettersFrame,
    GuiListRowFrame, GuiMetaKindFrame, GuiMetaSegmentFrame, GuiRowActionId, GuiRowActionsFrame,
    GuiRowCellsFrame, GuiRowKey, GuiRowRole,
};
use crate::gui_core::gui_library::neutral_common::{
    child_count_segment, child_count_text, duration_segment, letter_heading,
};
use crate::gui_core::{GuiShowsEpisodeRow, GuiShowsRow, GuiShowsSeasonNode, GuiShowsSeries};

use super::super::{episode_row_id, season_row_id, series_row_id};

/// The All tree's rows in paint order (design D6): the letter heading above the
/// first series of each letter, then the series, then its seasons, then each
/// season's episodes while that load has landed. The window's open nodes pick
/// the rows it paints.
pub(super) fn series_rows(series: &[GuiShowsSeries]) -> Vec<GuiListRowFrame> {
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

/// One series row: the tree's top-level row, which opens to show its seasons,
/// carries its art thumb, and paints its season count. A series is a collection,
/// so its hover offers play, enqueue, and shuffle.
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
            trailing: series
                .season_count
                .map(|count| child_count_segment(count, "season")),
        },
        columns: Vec::new(),
        description: None,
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
        columns: Vec::new(),
        description: None,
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
/// one, and empty while no count is known.
fn season_facts(season: &GuiShowsSeasonNode) -> Vec<GuiMetaSegmentFrame> {
    season
        .episode_count
        .map(|count| GuiMetaSegmentFrame {
            text: child_count_text(count, "episode"),
            kind: GuiMetaKindFrame::Plain,
        })
        .into_iter()
        .collect()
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
        columns: Vec::new(),
        description: None,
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

/// One flat New or Upcoming row: a leaf at depth zero, whose thumb carries the
/// row's art. `columns` names the destination's Fact columns: the New view's
/// `Date` column paints the row's date and leaves the trailing text empty,
/// because a fact shows in one place, and the Upcoming list, which names no
/// column, keeps the date as its trailing text. An Upcoming row is
/// display-only, so it offers no hover action.
pub(super) fn flat_row(row: &GuiShowsRow, columns: &[GuiFactColumn]) -> GuiListRowFrame {
    // One place for one fact (gui-library-first-layout design D8): a view whose
    // columns paint the date leaves the trailing text empty.
    let trailing = if columns.contains(&GuiFactColumn::Date) {
        None
    } else {
        date_segment(row)
    };
    GuiListRowFrame {
        key: GuiRowKey::new(row.id.clone()),
        role: GuiRowRole::Leaf,
        depth: 0,
        cells: GuiRowCellsFrame {
            number: None,
            title: row.title.clone(),
            subtitle: row.subtitle.clone(),
            facts: Vec::new(),
            trailing,
        },
        columns: columns
            .iter()
            .map(|column| row_fact(row, *column))
            .collect(),
        description: row.description.clone(),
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

/// One Fact cell (gui-library-first-layout design D8): the row's fact for
/// `column` as the typed segment the column paints, `None` where the row holds
/// no fact for it — an empty cell keeps its place, so a value never shifts into
/// another column.
fn row_fact(row: &GuiShowsRow, column: GuiFactColumn) -> Option<GuiMetaSegmentFrame> {
    match column {
        GuiFactColumn::Date => date_segment(row),
        GuiFactColumn::Year
        | GuiFactColumn::Runtime
        | GuiFactColumn::Duration
        | GuiFactColumn::Genre
        | GuiFactColumn::Narrator
        | GuiFactColumn::Description
        | GuiFactColumn::Trailing => None,
    }
}

/// The row's date as a typed segment: `None` while the row carries none.
fn date_segment(row: &GuiShowsRow) -> Option<GuiMetaSegmentFrame> {
    row.date.clone().map(|date| GuiMetaSegmentFrame {
        text: date,
        kind: GuiMetaKindFrame::Date,
    })
}

/// The rail over the All tree (design D6): A to Z, each letter anchored on the
/// first series row under it. `None` while the tree holds no series, so an
/// empty list paints no rail.
pub(super) fn series_letters(series: &[GuiShowsSeries]) -> Option<GuiLettersFrame> {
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
pub(super) fn flat_letters(rows: &[GuiShowsRow]) -> Option<GuiLettersFrame> {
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
