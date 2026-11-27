//! The Shows destination's neutral list frame (design D6 of
//! `gui-component-architecture`): the All series tree and the flat New and
//! Upcoming lists as one [`GuiListFrame`]. The window paints this frame and
//! sends a `GuiListAct` back (design D7); the core resolves each act to the
//! command the destination runs today.
//!
//! The tree frame holds every row the projection carries. The window's open
//! nodes and its filter text pick the rows it paints (design D11), so the
//! frame carries no open state and no filtered subset. A season whose episode
//! load has not landed carries no child row and counts as expandable, so its
//! open asks the core for the load.
//!
//! The favourites views paint the favourites list, which task 2.6 projects, so
//! this projection mints no list frame for them.
//!
//! ## The old per-destination frame's facts, and the neutral field each one
//! ## goes to
//!
//! [`GuiShowsList`] → [`GuiListFrame`]:
//!
//! | old fact | neutral field |
//! | --- | --- |
//! | `lib_idx` | the list's `GuiListId`, `shows:{lib_idx}:{view}`; the index itself is the core's |
//! | `view` | the id's view segment, the list's `shape` (All is `Tree`, New and Upcoming are `Flat`), the header's one view `GuiChoiceFrame` (id `view`, the view's own label, and every choice the destination offers with its checked flag), and the header's Expand all and Collapse all controls (All only) |
//! | `loading` | the list's one notice, `Loading` |
//! | `upcoming_failed` | the notice, `Failed`, with `Upcoming fetch failed`; the core clears the fact today, so the line never paints |
//! | `sort` | the header's `sort`, present on the New view alone |
//! | `series` | `Root` rows at depth zero, each under the `Heading` row of its rail letter, with `Branch` season rows at depth one and `Leaf` episode rows at depth two |
//! | `rows` | flat `Leaf` rows at depth zero |
//! | `favourites` | no neutral field here: the favourites views paint the favourites list, which task 2.6 projects |
//! | the A to Z rail | the list's `letters`, present exactly while a painted row carries a letter: every series row on All, and the New rows while the sort is a name sort |
//!
//! [`GuiShowsSeriesFrame`] → one `Root` row:
//!
//! | old fact | neutral field |
//! | --- | --- |
//! | `id` | the row's key, `shows-series:{id}` |
//! | `title` | the row's title cell |
//! | `sort_letter` | the `Heading` row above the first series of the letter, and the rail's entry |
//! | `expandable` | the row's `expandable` and its hover toggle: a series with no cached detail counts as expandable |
//! | `seasons` | `Branch` rows at depth one |
//! | `art` | the row's `art` thumb, with the image's fit and its loading state |
//! | `media` | the thumb frame's media kind, which the thumb paints in place of a missing image |
//!
//! [`GuiShowsSeasonFrame`] → one `Branch` row:
//!
//! | old fact | neutral field |
//! | --- | --- |
//! | `id` | the row's key, `shows-season:{series_id}:{id}` |
//! | `name` | the row's title cell |
//! | `episodes` | `Leaf` rows at depth two, keyed `shows-episode:{episode_id}`; `None` paints no child row, and a landed season with no episode is not expandable |
//!
//! [`GuiShowsEpisodeRowFrame`] → one `Leaf` row of the tree or of the Hero's
//! body:
//!
//! | old fact | neutral field |
//! | --- | --- |
//! | `episode_id` | the row's key: `shows-episode:{id}` on the tree, and the bare id in the Hero's body, which is the value the Workspace's commands name |
//! | `number` | the row's number cell |
//! | `name` | the row's title cell |
//! | `duration` | the row's trailing segment, typed as a time; `None` while the runtime is unknown |
//! | `state` | the row's `play` state |
//! | the hover controls | `Play` and `Enqueue` on every episode row: an episode is no collection, so it offers no shuffle and no toggle |
//!
//! [`GuiShowsRowFrame`] → one flat `Leaf` row:
//!
//! | old fact | neutral field |
//! | --- | --- |
//! | `id` | the row's key |
//! | `title` | the row's title cell |
//! | `subtitle` | the row's subtitle cell |
//! | `date` | the row's trailing segment, typed as a date |
//! | `sort_letter` | the rail's entry for the letter, on the New view's name sort |
//! | `display_only` | no hover action: an Upcoming premiere takes no play and no enqueue |
//! | `art` | the row's `art` thumb |
//! | `media` | the thumb frame's media kind |

use std::sync::Arc;

use crate::bridge::frame::list::{
    GUI_RAIL_LETTERS, GuiChoiceEntryFrame, GuiChoiceFrame, GuiChoiceId, GuiChoiceKey,
    GuiLetterFrame, GuiLettersFrame, GuiListFrame, GuiListHeaderFrame, GuiListHeadingFrame,
    GuiListId, GuiListNoticeFrame, GuiListNoticeKind, GuiListRowFrame, GuiListShape,
    GuiMetaKindFrame, GuiMetaSegmentFrame, GuiRowActionId, GuiRowActionsFrame, GuiRowCellsFrame,
    GuiRowKey, GuiRowRole, GuiServiceMarkFrame,
};
use crate::gui_core::{GuiDestinationKind, GuiLibraryView};

use super::super::row_thumb_frame;
use super::{
    GuiShowsEpisodeRowFrame, GuiShowsList, GuiShowsRowFrame, GuiShowsSeasonFrame,
    GuiShowsSeriesFrame, gui_episode_row_id, gui_season_row_id, gui_series_row_id,
};

/// The choice id the header's view dropdown carries (design D7): the `Choose`
/// act names it, and the core resolves it to the destination's own view.
const VIEW_CHOICE_ID: &str = "view";

/// The word the list paints while its rows have not landed.
const LOADING_TEXT: &str = "Loading…";

/// The word the list paints while the Upcoming fetch has failed.
const UPCOMING_FAILED_TEXT: &str = "Upcoming fetch failed";

impl GuiShowsList {
    /// The Shows list's neutral frame (design D6): the All series tree or the
    /// flat New and Upcoming list, with its header facts, its letter rail, and
    /// its one notice. `None` on a favourites view, whose list task 2.6
    /// projects.
    #[must_use]
    pub fn list_frame(&self) -> Option<GuiListFrame> {
        let (shape, rows, letters) = match self.view {
            GuiLibraryView::All => (
                GuiListShape::Tree,
                series_rows(&self.series),
                series_letters(&self.series),
            ),
            GuiLibraryView::New | GuiLibraryView::Upcoming => (
                GuiListShape::Flat,
                self.rows.iter().map(flat_row).collect(),
                flat_letters(&self.rows),
            ),
            GuiLibraryView::Favourites
            | GuiLibraryView::FavouriteShows
            | GuiLibraryView::FavouriteEpisodes => return None,
        };
        Some(GuiListFrame {
            id: GuiListId::new(format!("shows:{}:{}", self.lib_idx, self.view.key())),
            shape,
            header: Box::new(list_header(self)),
            rows: Arc::from(rows),
            letters,
            notice: list_notice(self),
        })
    }
}

/// The list header's facts (design D6): the Emby mark, the view dropdown, the
/// New view's sort control, the refresh control, and the All tree's Expand all
/// and Collapse all controls.
fn list_header(list: &GuiShowsList) -> GuiListHeaderFrame {
    let tree = list.view == GuiLibraryView::All;
    GuiListHeaderFrame {
        heading: GuiListHeadingFrame::Mark(GuiServiceMarkFrame::Emby),
        sort: list.sort.clone(),
        choices: vec![view_choice(list)],
        refresh: true,
        expand_all: tree,
        collapse_all: tree,
    }
}

/// The view dropdown's data (design D6, D7): the active view's own label as
/// the trigger, and every choice the destination offers with its checked flag.
fn view_choice(list: &GuiShowsList) -> GuiChoiceFrame {
    let destination = GuiDestinationKind::Shows {
        lib_idx: list.lib_idx,
    };
    GuiChoiceFrame {
        id: GuiChoiceId::new(VIEW_CHOICE_ID),
        label: list.view.label().to_owned(),
        entries: GuiLibraryView::choices(destination)
            .iter()
            .map(|view| GuiChoiceEntryFrame {
                key: GuiChoiceKey::new(view.key()),
                label: view.label().to_owned(),
                checked: *view == list.view,
            })
            .collect(),
    }
}

/// The one notice the list paints (design D6): the load line while the list
/// has not landed, else the Upcoming failure line while one holds. The empty
/// state paints no line, as today.
fn list_notice(list: &GuiShowsList) -> Option<GuiListNoticeFrame> {
    if list.loading {
        return Some(GuiListNoticeFrame {
            kind: GuiListNoticeKind::Loading,
            text: LOADING_TEXT.to_owned(),
        });
    }
    list.upcoming_failed.then(|| GuiListNoticeFrame {
        kind: GuiListNoticeKind::Failed,
        text: UPCOMING_FAILED_TEXT.to_owned(),
    })
}

/// The All tree's rows in paint order (design D6): the letter heading above the
/// first series of each letter, then the series, then its seasons, then each
/// season's episodes while that load has landed. The window's open nodes pick
/// the rows it paints.
fn series_rows(series: &[GuiShowsSeriesFrame]) -> Vec<GuiListRowFrame> {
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
    GuiListRowFrame {
        key: GuiRowKey::new(format!("shows-letter:{letter}")),
        role: GuiRowRole::Heading,
        depth: 0,
        cells: GuiRowCellsFrame {
            number: None,
            title: letter.to_string(),
            subtitle: None,
            facts: Vec::new(),
            trailing: None,
        },
        play: None,
        playing: false,
        art: None,
        expandable: false,
        hover_actions: GuiRowActionsFrame {
            actions: Vec::new(),
            toggle: false,
        },
    }
}

/// One series row: the tree's top-level row, which opens to show its seasons
/// and carries its art thumb. A series is a collection, so its hover offers
/// play, enqueue, and shuffle.
fn series_row(series: &GuiShowsSeriesFrame) -> GuiListRowFrame {
    GuiListRowFrame {
        key: GuiRowKey::new(gui_series_row_id(&series.id)),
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
        art: Some(row_thumb_frame(&series.art, series.media)),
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
fn season_row(series: &GuiShowsSeriesFrame, season: &GuiShowsSeasonFrame) -> GuiListRowFrame {
    let expandable = season
        .episodes
        .as_ref()
        .is_none_or(|episodes| !episodes.is_empty());
    GuiListRowFrame {
        key: GuiRowKey::new(gui_season_row_id(&series.id, &season.id)),
        role: GuiRowRole::Branch,
        depth: 1,
        cells: GuiRowCellsFrame {
            number: None,
            title: season.name.clone(),
            subtitle: None,
            facts: Vec::new(),
            trailing: None,
        },
        play: None,
        playing: false,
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

/// One episode row of the tree: a leaf at depth two whose key is the tree's own
/// `shows-episode:{id}` encoding. The tree paints no playing mark, so its rows
/// are never the playing row.
fn tree_episode_row(episode: &GuiShowsEpisodeRowFrame) -> GuiListRowFrame {
    episode_row(
        GuiRowKey::new(gui_episode_row_id(&episode.episode_id)),
        2,
        episode,
        false,
    )
}

/// The cells an episode row carries, on the tree or in the Hero's body: the
/// number and the runtime in the number and trailing cells, and the carried
/// played or resume state.
fn episode_row(
    key: GuiRowKey,
    depth: usize,
    episode: &GuiShowsEpisodeRowFrame,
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
        play: Some(episode.state.clone()),
        playing,
        art: None,
        expandable: false,
        hover_actions: GuiRowActionsFrame {
            actions: vec![GuiRowActionId::Play, GuiRowActionId::Enqueue],
            toggle: false,
        },
    }
}

/// The runtime's trailing cell, typed as a time: `None` while the Service holds
/// no runtime, so the row paints no gutter value.
fn duration_segment(duration: &str) -> Option<GuiMetaSegmentFrame> {
    (!duration.is_empty()).then(|| GuiMetaSegmentFrame {
        text: duration.to_owned(),
        kind: GuiMetaKindFrame::Time,
    })
}

/// One flat New or Upcoming row: a leaf at depth zero, whose date paints the
/// trailing cell and whose thumb carries the row's art. An Upcoming row is
/// display-only, so it offers no hover action.
fn flat_row(row: &GuiShowsRowFrame) -> GuiListRowFrame {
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
        art: Some(row_thumb_frame(&row.art, row.media)),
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
fn series_letters(series: &[GuiShowsSeriesFrame]) -> Option<GuiLettersFrame> {
    (!series.is_empty()).then(|| GuiLettersFrame {
        letters: GUI_RAIL_LETTERS
            .iter()
            .map(|letter| GuiLetterFrame {
                letter: *letter,
                first: series
                    .iter()
                    .find(|node| node.sort_letter == *letter)
                    .map(|node| GuiRowKey::new(gui_series_row_id(&node.id))),
            })
            .collect(),
    })
}

/// The rail over the flat New rows (design D6): A to Z, each letter anchored on
/// the first row under it. `None` while no row carries a letter, which is the
/// date-sorted New list and every Upcoming list.
fn flat_letters(rows: &[GuiShowsRowFrame]) -> Option<GuiLettersFrame> {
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
