//! The Shows destination's neutral frames (design D6 and D5 of
//! `gui-component-architecture`): the All series tree and the flat New and
//! Upcoming lists as one [`GuiListFrame`], and the selected series' or
//! episode's Hero as one [`GuiHeroFrame`]. The window paints these frames and
//! sends a `GuiListAct` or a `GuiHeroAct` back (design D7); the core resolves
//! each act to the command the destination runs today.
//!
//! The tree frame holds every row the projection carries. The window's open
//! nodes and its filter text pick the rows it paints (design D11), so the
//! frame carries no open state and no filtered subset. A season whose episode
//! load has not landed carries no child row and counts as expandable, so its
//! open asks the core for the load.
//!
//! The favourites views paint the favourites list, which task 2.6 projects, so
//! this projection mints no list frame for them and no Hero of its own.
//!
//! ## The old per-destination frame's facts, and the neutral field each one
//! ## goes to
//!
//! [`GuiShowsList`] → [`GuiListFrame`]:
//!
//! | old fact | neutral field |
//! | --- | --- |
//! | `lib_idx` | the list's `GuiListId`, `shows:{lib_idx}:{view}`; the index itself is the core's |
//! | `view` | the id's view segment, the list's `shape` (All is `Tree`, New and Upcoming are `Flat`), the header's one view `GuiChoiceFrame` (id `view`, the view's own label, the radio its entries paint, and every choice the destination offers with its checked flag), and the header's Expand all and Collapse all controls (All only) |
//! | `loading` | the list's one notice, `Loading` |
//! | `upcoming_failed` | the notice, `Failed`, with `Upcoming fetch failed`; the core clears the fact today, so the line never paints |
//! | `sort` | the header's `sort`, present on the New view alone |
//! | `series` | `Root` rows at depth zero, each under the `Heading` row of its rail letter, with `Branch` season rows at depth one and `Leaf` episode rows at depth two |
//! | `rows` | flat `Leaf` rows at depth zero |
//! | `favourites` | no neutral field here: the favourites views paint the favourites list, which task 2.6 projects |
//! | the A to Z rail | the list's `letters`, present exactly while a painted row carries a letter: every series row on All, and the New rows while the sort is a name sort |
//!
//! [`GuiShowsSeries`] → one `Root` row:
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
//! [`GuiShowsSeasonNode`] → one `Branch` row:
//!
//! | old fact | neutral field |
//! | --- | --- |
//! | `id` | the row's key, `shows-season:{series_id}:{id}` |
//! | `name` | the row's title cell |
//! | `episodes` | `Leaf` rows at depth two, keyed `shows-episode:{episode_id}`; `None` paints no child row and leaves the row's facts empty, a landed season's count paints them as `3 episodes`, and a landed season with no episode is not expandable |
//!
//! [`GuiShowsEpisodeRow`] → one `Leaf` row of the tree or of the Hero's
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
//! [`GuiShowsRow`] → one flat `Leaf` row:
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
//!
//! [`GuiShowsDetail`] → [`GuiHeroFrame`]:
//!
//! | old fact | neutral field |
//! | --- | --- |
//! | `hero` (`None`) | no Hero frame |
//! | `selected` | the body list's `GuiListId`, `shows-hero:{series_id}`: the Episodes list is one instance per series |
//! | `workspace_loading` | the body's notice, `Loading` with `Loading episodes…`, and an empty season pill |
//! | `playing_episode_id` | `playing` on the body row whose episode id it names: the playing Workspace row keeps its own mark |
//! | the action row | `Play` and `Enqueue` on an episode Hero, and `Play`, `Shuffle`, and `Enqueue` on a series Hero (the one with a Workspace), as `GuiHeroActionFrame`s with stable ids |
//! | the backdrop | no neutral field can carry it: the baked width is the window's pane width, so the Hero mints it |
//! | the cast | none on Shows: empty |
//!
//! [`GuiShowsHero`] → the Hero's bands:
//!
//! | old fact | neutral field |
//! | --- | --- |
//! | `title` | the header's title on a series Hero, and the detail's label on both subjects; on an episode Hero it is also the detail's name line |
//! | `parent` | the header's title on an episode Hero (the series took the header), which also makes the detail's name line an episode |
//! | `facts.pills` | the header's pills |
//! | `facts.rows` | the detail's labelled fact rows |
//! | `overview` | the Hero's `overview` |
//! | `art_shape` | the Hero's `art_shape` |
//! | `art` | the Hero's `art` |
//! | `workspace` | the body's `Workspace` list: the seasons choice in its header and the selected season's episodes as rows; `None` paints no body band, which is the episode Hero |
//! | `heart` | the Hero's `favourite`, with the item's key and its state |
//!
//! [`GuiShowsWorkspace`] → the body's list:
//!
//! | old fact | neutral field |
//! | --- | --- |
//! | `seasons` | the header's one `GuiChoiceFrame` (id `seasons`, the selected season's name as its label, and one entry per season with its checked flag) |
//! | `selected_season` | the checked entry and the choice's label |
//! | `episodes` | the body's rows, keyed by the bare episode id |
//!
//! [`GuiShowsSeasonPillFrame`] → one entry of the seasons choice: `season_id`
//! is the entry's key, `name` its label, and `selected` its checked flag.

use std::sync::Arc;

use crate::bridge::frame::hero::{
    GuiHeroActionFrame, GuiHeroBodyFrame, GuiHeroDetailFrame, GuiHeroFactsFrame,
    GuiHeroFavouriteFrame, GuiHeroFrame, GuiHeroHeaderFrame, GuiHeroPillFrame,
};
use crate::bridge::frame::library::collections::collections_choice;
use crate::bridge::frame::library::{
    GuiArtShapeFrame, GuiLibrarySection, GuiRowArtFrame, GuiRowMediaKindFrame, row_thumb_frame,
};
use crate::bridge::frame::list::{
    GUI_RAIL_LETTERS, GuiChoiceEntryFrame, GuiChoiceFilterFrame, GuiChoiceFrame, GuiChoiceId,
    GuiChoiceKey, GuiChoiceMarkFrame, GuiHomeRowStateFrame, GuiLetterFrame, GuiLettersFrame,
    GuiListFilterFrame, GuiListFrame, GuiListHeaderFrame, GuiListHeadingFrame, GuiListId,
    GuiListNoticeFrame, GuiListNoticeKind, GuiListRefreshFrame, GuiListRowFrame, GuiListShape,
    GuiMetaKindFrame, GuiMetaSegmentFrame, GuiRowActionId, GuiRowActionsFrame, GuiRowCellsFrame,
    GuiRowKey, GuiRowRole, GuiServiceMarkFrame,
};
use crate::gui_core::gui_library::list_notice::{NoticeTexts, list_notice as notice};
use crate::gui_core::gui_library::neutral_common::duration_segment;
use crate::gui_core::gui_library::neutral_common::hero_actions as actions_of;
use crate::gui_core::gui_library::neutral_common::letter_heading;
use crate::gui_core::{
    GuiCore, GuiDestinationKind, GuiHeroHeart, GuiLibraryView, GuiShowsEpisodeRow, GuiShowsHero,
    GuiShowsProjection, GuiShowsRow, GuiShowsSeasonNode, GuiShowsSeries, GuiShowsWorkspace,
};

use super::{episode_row_id, season_row_id, series_row_id};

/// The choice id the header's view dropdown carries (design D7): the `Choose`
/// act names it, and the core resolves it to the destination's own view.
pub(super) const VIEW_CHOICE_ID: &str = "view";

/// The choice id the header's member selector carries (change
/// `aggregate-libraries` design D4): the `Choose` act names it, and the core
/// resolves it to the member toggle or All.
pub(super) const COLLECTIONS_CHOICE_ID: &str = "collections";

/// The choice id the Hero body's season dropdown carries (design D7).
pub(super) const SEASONS_CHOICE_ID: &str = "seasons";

/// The word the season dropdown's trigger paints while no season is selected.
const NO_SEASON_LABEL: &str = "Season";

/// The Hero's action ids (design D5, D7): the resolver matches these strings,
/// so the id the frame mints and the command it means cannot drift.
pub(super) const HERO_PLAY: &str = "play";
pub(super) const HERO_SHUFFLE: &str = "shuffle";
pub(super) const HERO_ENQUEUE: &str = "enqueue";

/// The episode Hero's actions, in paint order (design D5): the stable id the
/// core resolves and the label the control paints.
const HERO_ACTIONS: [(&str, &str); 2] = [(HERO_PLAY, "Play"), (HERO_ENQUEUE, "Enqueue")];

/// The series Hero's actions, in paint order: a series holds many episodes, so
/// it adds Shuffle between Play and Enqueue.
const WORKSPACE_HERO_ACTIONS: [(&str, &str); 3] = [
    (HERO_PLAY, "Play"),
    (HERO_SHUFFLE, "Shuffle"),
    (HERO_ENQUEUE, "Enqueue"),
];

/// The word the body list's header names (design D4): the table's accessible
/// name today.
const WORKSPACE_HEADING: &str = "Episodes";

/// The word the list paints while its rows have not landed.
const LOADING_TEXT: &str = "Loading…";

/// The words the list paints: the load line alone. The projection carries no
/// failure and no empty fact, so the shared notice's other two words never
/// paint.
const TEXTS: NoticeTexts = NoticeTexts {
    loading: LOADING_TEXT,
    failed: "",
    empty: "",
};

/// The word the Hero's body paints while the series detail or the selected
/// season's episodes have not landed.
const EPISODES_LOADING_TEXT: &str = "Loading episodes…";

/// The Shows destination's section frames (design D6, D5): the All series
/// tree or the flat New and Upcoming list, the selected series' or episode's
/// Hero, and the Status bar's location segments. The favourites views paint the
/// shared Favourites list, whose frames carry their own list identity, so this
/// function forwards to that projection. The section's chrome is the Library's,
/// not one destination's, so the caller fills it.
pub(in crate::gui_core::gui_library) fn section(
    core: &mut GuiCore,
    lib_idx: usize,
    label: Option<&str>,
) -> Option<GuiLibrarySection> {
    let projection = core.gui_shows_projection(lib_idx);
    if projection.view.is_favourites_view() {
        return super::super::favourites::neutral::section(
            projection.favourites.as_ref(),
            lib_idx,
            GuiDestinationKind::Shows { lib_idx },
            label,
        );
    }
    Some(GuiLibrarySection {
        list: list_frame(lib_idx, &projection),
        hero: hero_frame(&projection),
        tabs: Vec::new(),
        current_tab: None,
        home_active: false,
        location: location(&projection, label),
    })
}

/// The Shows list's neutral frame (design D6): the All series tree or the flat
/// New and Upcoming list, with its header facts, its letter rail, and its one
/// notice.
fn list_frame(lib_idx: usize, projection: &GuiShowsProjection) -> GuiListFrame {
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

/// The Shows Hero's neutral frame (design D5): the selected series' Hero with
/// its Episodes body, or the selected episode's Hero with no body. `None`
/// while no row is selected, which is the Upcoming view and an empty list.
fn hero_frame(projection: &GuiShowsProjection) -> Option<GuiHeroFrame> {
    let hero = projection.hero.as_ref()?;
    Some(GuiHeroFrame {
        header: hero_header(hero),
        detail: hero_detail(hero, projection.workspace_loading),
        art_shape: GuiArtShapeFrame::from(hero.art_shape),
        art: hero.art.as_ref().map(crate::art::GuiArtRef::from),
        overview: hero.overview.clone(),
        cast: Vec::new(),
        actions: hero_actions(hero),
        menu: Vec::new(),
        favourite: hero.heart.as_ref().map(hero_favourite),
        body: hero_body(hero, projection),
    })
}

/// The Status bar's location segments (design D10): the destination's tab
/// label, the active view's label while the view is a favourites one (the
/// series list is the whole library and paints no collection selector), and the
/// selected row's title, or the Favourites list's own pick.
fn location(projection: &GuiShowsProjection, label: Option<&str>) -> Vec<String> {
    let mut segments = Vec::new();
    segments.extend(label.map(ToOwned::to_owned));
    match projection.view {
        GuiLibraryView::Favourites
        | GuiLibraryView::FavouriteShows
        | GuiLibraryView::FavouriteEpisodes => {
            segments.push(projection.view.label().to_owned());
            if let Some(favourites) = projection.favourites.as_ref()
                && let Some(title) = super::super::favourites::neutral::picked_title(favourites)
            {
                segments.push(title);
            }
        }
        GuiLibraryView::All | GuiLibraryView::New | GuiLibraryView::Upcoming => {
            if let Some(title) = selected_title(projection) {
                segments.push(title);
            }
        }
    }
    segments
}

/// The selected row's title (design D10): the title of the row the core
/// selected, which is the row the Hero shows. A selection that names no carried
/// row leaves the segment out.
fn selected_title(projection: &GuiShowsProjection) -> Option<String> {
    let selected = projection.selected.as_deref()?;
    projection
        .rows
        .iter()
        .find(|row| row.id == selected)
        .map(|row| row.title.clone())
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
fn workspace_episode_row(episode: &GuiShowsEpisodeRow, playing: Option<&str>) -> GuiListRowFrame {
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

/// The Hero's header band (design D5): the series' name on a series Hero, and
/// the series' name on an episode Hero too, because the episode's own name
/// paints in the detail block.
fn hero_header(hero: &GuiShowsHero) -> GuiHeroHeaderFrame {
    GuiHeroHeaderFrame {
        title: header_title(hero),
        title_link: false, // A Shows Hero is already at the series' place.
        pills: GuiHeroFactsFrame::from(&hero.facts).pills,
    }
}

/// The header's title: the item's own title on a series Hero, and the parent
/// series' name on an episode Hero — the invariant 30 header title rule.
fn header_title(hero: &GuiShowsHero) -> String {
    if hero.workspace.is_some() {
        return hero.title.clone();
    }
    parent_name(hero).map_or_else(|| hero.title.clone(), ToString::to_string)
}

/// The largest unit's name, when the item belongs to one: `None` for a series,
/// which is its own largest unit, and for an episode with no series name.
fn parent_name(hero: &GuiShowsHero) -> Option<&str> {
    hero.parent.as_deref().filter(|parent| !parent.is_empty())
}

/// The Hero's detail block (design D5): the series' block over the selected
/// season and the season's episode count, and the episode's block over the
/// series that took the header.
fn hero_detail(hero: &GuiShowsHero, workspace_loading: bool) -> GuiHeroDetailFrame {
    let rows = GuiHeroFactsFrame::from(&hero.facts).rows;
    let Some(workspace) = hero.workspace.as_ref() else {
        return GuiHeroDetailFrame {
            label: hero.title.clone(),
            eyebrow: None,
            name: parent_name(hero).map(|_| hero.title.clone()),
            // A Latest Hero's item is an episode, whose name line paints one
            // step smaller than a season's.
            name_episode: true,
            pills: Vec::new(),
            rows,
        };
    };
    GuiHeroDetailFrame {
        label: hero.title.clone(),
        eyebrow: None,
        name: Some(selected_season_name(workspace)),
        name_episode: false,
        pills: season_pills(workspace_loading, workspace.episodes.len()),
        rows,
    }
}

/// The selected season's name, empty while the Workspace holds no season.
fn selected_season_name(workspace: &GuiShowsWorkspace) -> String {
    workspace
        .seasons
        .iter()
        .find(|season| season.selected)
        .map_or_else(String::new, |season| season.name.clone())
}

/// The selected season's episode count as one block pill: empty while the
/// season's episodes have not landed. The whole line is one plain segment, as
/// today, so the pill keeps its colour.
fn season_pills(workspace_loading: bool, count: usize) -> Vec<GuiHeroPillFrame> {
    if workspace_loading || count == 0 {
        return Vec::new();
    }
    vec![GuiHeroPillFrame {
        segments: vec![GuiMetaSegmentFrame {
            text: format!(
                "{count} {}",
                if count == 1 { "episode" } else { "episodes" }
            ),
            kind: GuiMetaKindFrame::Plain,
        }],
        link: None,
    }]
}

/// The Hero's action row (design D5), in paint order: Play, Shuffle, and
/// Enqueue on a series Hero (the Hero with a Workspace), and Play and Enqueue on
/// an episode Hero.
fn hero_actions(hero: &GuiShowsHero) -> Vec<GuiHeroActionFrame> {
    if hero.workspace.is_some() {
        actions_of(&WORKSPACE_HERO_ACTIONS)
    } else {
        actions_of(&HERO_ACTIONS)
    }
}

/// The Hero's favourite heart (design D5): the item the toggle addresses and
/// its state, `None` while the item supports no favourite.
fn hero_favourite(heart: &GuiHeroHeart) -> GuiHeroFavouriteFrame {
    GuiHeroFavouriteFrame {
        item: GuiRowKey::new(heart.item_id.clone()),
        favourite: heart.favourite,
    }
}

/// The Hero's body band (design D5): the selected season's episodes as one
/// Workspace list, whose header carries the season dropdown. An episode Hero
/// paints no body.
fn hero_body(hero: &GuiShowsHero, projection: &GuiShowsProjection) -> GuiHeroBodyFrame {
    let Some(workspace) = hero.workspace.as_ref() else {
        return GuiHeroBodyFrame::None;
    };
    let playing = projection.playing_episode_id.as_deref();
    GuiHeroBodyFrame::Workspace(GuiListFrame {
        id: body_id(projection),
        shape: GuiListShape::Flat,
        // A Hero body paints no pick: the rows it marks are the ones the
        // playhead plays.
        selected: None,
        header: Box::new(body_header(workspace)),
        rows: Arc::from(
            workspace
                .episodes
                .iter()
                .map(|episode| workspace_episode_row(episode, playing))
                .collect::<Vec<_>>(),
        ),
        letters: None,
        notice: projection.workspace_loading.then(|| GuiListNoticeFrame {
            kind: GuiListNoticeKind::Loading,
            text: EPISODES_LOADING_TEXT.to_owned(),
        }),
    })
}

/// The body list's identity (design D6): one instance per series, so the
/// window's scroll survives a season change.
fn body_id(projection: &GuiShowsProjection) -> GuiListId {
    match projection.selected.as_deref() {
        Some(series) => GuiListId::new(format!("shows-hero:{series}")),
        None => GuiListId::new("shows-hero"),
    }
}

/// A Workspace list's header (design D4): the table's name, the season
/// dropdown, and no sort, filter, refresh, or tree control.
fn body_header(workspace: &GuiShowsWorkspace) -> GuiListHeaderFrame {
    GuiListHeaderFrame {
        heading: GuiListHeadingFrame::Title(WORKSPACE_HEADING.to_owned()),
        sort: None,
        choices: vec![seasons_choice(workspace)],
        filter: None,
        refresh: GuiListRefreshFrame::None,
        expand_all: false,
        collapse_all: false,
    }
}

/// The season dropdown's data (design D6, D7): the selected season's name as
/// the trigger, one entry per season with its checked flag, the radio mark
/// that single choice paints, and the filter row the open popover mounts — a
/// series can hold many seasons, so the menu narrows by name.
fn seasons_choice(workspace: &GuiShowsWorkspace) -> GuiChoiceFrame {
    GuiChoiceFrame {
        id: GuiChoiceId::new(SEASONS_CHOICE_ID),
        mark: GuiChoiceMarkFrame::Radio,
        filter: Some(GuiChoiceFilterFrame {
            placeholder: "Find a season".to_owned(),
        }),
        label: workspace
            .seasons
            .iter()
            .find(|season| season.selected)
            .map_or_else(|| NO_SEASON_LABEL.to_owned(), |season| season.name.clone()),
        entries: workspace
            .seasons
            .iter()
            .map(|season| GuiChoiceEntryFrame {
                key: GuiChoiceKey::new(season.season_id.clone()),
                label: season.name.clone(),
                checked: season.selected,
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests;
