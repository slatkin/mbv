//! The Shows tree's rows and its letter rail (design D6): the Recent, Upcoming,
//! and Favourites sections, then one section for each series letter. The Hero's
//! seasons body keeps its own rows (change `shows-hero-season-sections` design
//! D3), because its headings and detailed episode rows paint facts no tree row
//! carries.
//!
//! The tree holds every row the projection carries. The window's open nodes and
//! its filter text pick the rows it paints, so the rows here carry no open state
//! and no filtered subset. A season whose episode load has not landed carries no
//! child row and counts as expandable, so its open asks the core for the load.

use std::collections::BTreeMap;

use crate::bridge::frame::library::{GuiRowArtFrame, GuiRowMediaKindFrame, row_thumb_frame};
use crate::bridge::frame::list::{
    GUI_RAIL_LETTERS, GuiHomeRowStateFrame, GuiLetterFrame, GuiLettersFrame, GuiListRowFrame,
    GuiMetaKindFrame, GuiMetaSegmentFrame, GuiRowActionId, GuiRowActionsFrame, GuiRowCellsFrame,
    GuiRowKey, GuiRowRole,
};
use crate::gui_core::gui_library::neutral_common::{
    child_count_segment, child_count_text, duration_segment,
};
use crate::gui_core::{
    GuiShowsEpisodeRow, GuiShowsProjection, GuiShowsRow, GuiShowsSeasonNode, GuiShowsSection,
    GuiShowsSeries,
};

use super::super::keys::{
    ShowsBranch, episode_row_id, favourite_row_id, recent_row_id, season_row_id, series_row_id,
    upcoming_row_id,
};

/// The tree's rows in paint order: Recent, Upcoming, and Favourites, each
/// always present, then one section for each letter that holds a series, `#`
/// first.
pub(super) fn tree_rows(projection: &GuiShowsProjection) -> Vec<GuiListRowFrame> {
    let mut rows = vec![section_row(
        GuiShowsSection::Recent,
        recent_trailing(projection),
    )];
    rows.extend(
        projection
            .recent
            .iter()
            .map(|row| item_row(recent_row_id(&row.id), row, true)),
    );
    rows.push(section_row(
        GuiShowsSection::Upcoming,
        child_count(projection.upcoming.len(), "episode"),
    ));
    // A premiere is display-only: it offers no hover action.
    rows.extend(
        projection
            .upcoming
            .iter()
            .map(|row| item_row(upcoming_row_id(&row.id), row, false)),
    );
    rows.push(section_row(
        GuiShowsSection::Favourites,
        child_count(
            projection.favourite_series.len() + projection.favourite_episodes.len(),
            "favourite",
        ),
    ));
    for node in &projection.favourite_series {
        push_series(&mut rows, ShowsBranch::Favourites, node);
    }
    rows.extend(
        projection
            .favourite_episodes
            .iter()
            .map(|row| item_row(favourite_row_id(&row.id), row, true)),
    );
    // The gap between the Favourites section and the letters (design D10): it
    // follows the section's rows and is pushed only when a letter section
    // follows, so a library with no series paints no gap.
    if !projection.series.is_empty() {
        rows.push(spacer_row());
    }
    for (letter, series) in by_letter(&projection.series) {
        rows.push(section_row(
            GuiShowsSection::Letter(letter),
            child_count(series.len(), "show"),
        ));
        for node in series {
            push_series(&mut rows, ShowsBranch::Letter, node);
        }
    }
    rows
}

/// The series of each sort letter, each letter's series in the list's order.
/// `#` sorts before `A`.
fn by_letter(series: &[GuiShowsSeries]) -> BTreeMap<char, Vec<&GuiShowsSeries>> {
    let mut letters: BTreeMap<char, Vec<&GuiShowsSeries>> = BTreeMap::new();
    for node in series {
        letters.entry(node.sort_letter).or_default().push(node);
    }
    letters
}

/// One top-level section row: it opens and closes and does nothing else. It
/// paints the trailing cell it is given.
fn section_row(section: GuiShowsSection, trailing: Option<GuiMetaSegmentFrame>) -> GuiListRowFrame {
    GuiListRowFrame {
        key: GuiRowKey::new(section.row_id()),
        role: GuiRowRole::Collection,
        depth: 0,
        cells: GuiRowCellsFrame {
            number: None,
            title: section.title(),
            subtitle: None,
            facts: Vec::new(),
            trailing,
        },
        columns: Vec::new(),
        description: None,
        play: None,
        playing: false,
        span: None,
        art: None,
        expandable: true,
        hover_actions: GuiRowActionsFrame {
            actions: Vec::new(),
            toggle: true,
        },
    }
}

/// The gap between the Favourites section and the first letter section (design
/// D10): a `Spacer` row, which paints no cell, takes no press, and opens
/// nothing.
fn spacer_row() -> GuiListRowFrame {
    GuiListRowFrame {
        key: GuiRowKey::new("shows-spacer:letters".to_string()),
        role: GuiRowRole::Spacer,
        depth: 0,
        cells: GuiRowCellsFrame {
            number: None,
            title: String::new(),
            subtitle: None,
            facts: Vec::new(),
            trailing: None,
        },
        columns: Vec::new(),
        description: None,
        play: None,
        playing: false,
        span: None,
        art: None,
        expandable: false,
        hover_actions: GuiRowActionsFrame {
            actions: Vec::new(),
            toggle: false,
        },
    }
}

/// A section's child count as its trailing cell, or `None` while it holds no
/// child.
fn child_count(count: usize, noun: &str) -> Option<GuiMetaSegmentFrame> {
    (count > 0).then(|| child_count_segment(count, noun))
}

/// The Recent section's trailing cell: the episode count, then how many of
/// those episodes landed inside the rolling three-day window, so a collapsed
/// Recent still says what is new. A section with no new episode paints the
/// count alone, and one with no episode paints nothing.
fn recent_trailing(projection: &GuiShowsProjection) -> Option<GuiMetaSegmentFrame> {
    let count = projection.recent.len();
    if count == 0 {
        return None;
    }
    let episodes = child_count_text(count, "episode");
    let text = match projection.recent_new {
        0 => episodes,
        new => format!("{episodes} · {new} new in 3 days"),
    };
    Some(GuiMetaSegmentFrame {
        text,
        kind: GuiMetaKindFrame::Count,
    })
}

/// One series with its seasons and their loaded episodes, under one section. A
/// series whose landed detail holds exactly one season is flattened (design
/// D9): its row stands for that season, and the season's episodes hang one
/// depth under the series with no season row between them. A series whose
/// detail has not landed, and a series with two seasons or more, keeps its
/// season rows.
fn push_series(rows: &mut Vec<GuiListRowFrame>, branch: ShowsBranch, series: &GuiShowsSeries) {
    if let [season] = series.seasons.as_slice() {
        rows.push(series_row(
            branch,
            series,
            flattened_trailing(series, season),
            opens_to_episodes(season),
        ));
        rows.extend(
            season
                .episodes
                .iter()
                .flatten()
                .map(|episode| tree_episode_row(branch, episode, 2)),
        );
        return;
    }
    rows.push(series_row(
        branch,
        series,
        series
            .season_count
            .map(|count| child_count_segment(count, "season")),
        series.expandable,
    ));
    for season in &series.seasons {
        rows.push(season_row(branch, series, season));
        rows.extend(
            season
                .episodes
                .iter()
                .flatten()
                .map(|episode| tree_episode_row(branch, episode, 3)),
        );
    }
}

/// A flattened series row's trailing cell (design D9): the one season's episode
/// count when it is known, else that season's count.
fn flattened_trailing(
    series: &GuiShowsSeries,
    season: &GuiShowsSeasonNode,
) -> Option<GuiMetaSegmentFrame> {
    season
        .episode_count
        .map(|count| child_count_segment(count, "episode"))
        .or_else(|| {
            series
                .season_count
                .map(|count| child_count_segment(count, "season"))
        })
}

/// Whether a season opens to its episodes: a season whose episode load has not
/// landed counts as expandable, so its open asks the core for them; a landed
/// season with no episode paints no open control.
fn opens_to_episodes(season: &GuiShowsSeasonNode) -> bool {
    season
        .episodes
        .as_ref()
        .is_none_or(|episodes| !episodes.is_empty())
}

/// One series row under a section: it opens to show its children, carries its
/// art thumb, and paints the trailing cell it is given. A series is a
/// collection, so its hover offers play, enqueue, and shuffle.
fn series_row(
    branch: ShowsBranch,
    series: &GuiShowsSeries,
    trailing: Option<GuiMetaSegmentFrame>,
    expandable: bool,
) -> GuiListRowFrame {
    GuiListRowFrame {
        key: GuiRowKey::new(series_row_id(branch, &series.id)),
        role: GuiRowRole::Root,
        depth: 1,
        cells: GuiRowCellsFrame {
            number: None,
            title: series.title.clone(),
            subtitle: None,
            facts: Vec::new(),
            trailing,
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

/// One season row: a tree parent at depth two, which opens to show its
/// episodes. A season is a collection, so its hover offers play, enqueue, and
/// shuffle. A season whose episode load has not landed counts as expandable, so
/// its open asks the core for them; a landed season with no episode paints no
/// open control.
fn season_row(
    branch: ShowsBranch,
    series: &GuiShowsSeries,
    season: &GuiShowsSeasonNode,
) -> GuiListRowFrame {
    let expandable = opens_to_episodes(season);
    GuiListRowFrame {
        key: GuiRowKey::new(season_row_id(branch, &series.id, &season.id)),
        role: GuiRowRole::Branch,
        depth: 2,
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

/// One episode row of the tree: a leaf under its season, or one depth under a
/// flattened series that keeps no season row (design D9), with the number and
/// the runtime in the number and trailing cells, and the carried played or
/// resume state. The tree paints no playing mark, so its rows are never the
/// playing row.
fn tree_episode_row(
    branch: ShowsBranch,
    episode: &GuiShowsEpisodeRow,
    depth: usize,
) -> GuiListRowFrame {
    GuiListRowFrame {
        key: GuiRowKey::new(episode_row_id(branch, &episode.episode_id)),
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
        playing: false,
        span: None,
        art: None,
        expandable: false,
        hover_actions: GuiRowActionsFrame {
            actions: vec![GuiRowActionId::Play, GuiRowActionId::Enqueue],
            toggle: false,
        },
    }
}

/// One episode or premiere directly under a section: a two-line row with its
/// art thumb and its date, which opens to nothing.
fn item_row(key: String, row: &GuiShowsRow, playable: bool) -> GuiListRowFrame {
    GuiListRowFrame {
        key: GuiRowKey::new(key),
        role: GuiRowRole::Root,
        depth: 1,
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
        columns: Vec::new(),
        description: None,
        play: None,
        playing: false,
        span: None,
        art: Some(row_thumb_frame(
            &GuiRowArtFrame::from(&row.art),
            GuiRowMediaKindFrame::from(row.media),
        )),
        expandable: false,
        hover_actions: GuiRowActionsFrame {
            actions: if playable {
                vec![GuiRowActionId::Play, GuiRowActionId::Enqueue]
            } else {
                Vec::new()
            },
            toggle: false,
        },
    }
}

/// The rail over the tree (design D6): A to Z, each letter on its section row,
/// which a press opens. `None` while the tree holds no series, so an empty list
/// paints no rail.
pub(super) fn section_letters(series: &[GuiShowsSeries]) -> Option<GuiLettersFrame> {
    (!series.is_empty()).then(|| GuiLettersFrame {
        opens: true,
        letters: GUI_RAIL_LETTERS
            .iter()
            .map(|letter| GuiLetterFrame {
                letter: *letter,
                first: series
                    .iter()
                    .any(|node| node.sort_letter == *letter)
                    .then(|| GuiRowKey::new(GuiShowsSection::Letter(*letter).row_id())),
            })
            .collect(),
    })
}
