//! The Shows destination's list acts, resolved to the commands the destination
//! runs today (design D7 of `gui-component-architecture`, task 3.2). The window
//! sends a `GuiListAct` keyed by the list and the row's stable identity, and
//! this module maps it to the command the window's own press, key, and hover
//! paths send today, so no destination behaviour moves into the window.
//!
//! The acts the window runs itself resolve to `None`: the open nodes of a
//! `Toggle` or a node's `Activate`, and the row menu's position stay window
//! list state (design D11). An
//! Upcoming row is display-only (design D9), so every row act on it resolves to
//! `None`, exactly as the window's own press, play, queue, and menu paths skip
//! it. The rows-in-view report resolves here (design D3), because LIST BASE
//! reports the painted frame's neutral keys and the core's row-art fetch matches
//! the destination's own ids under the view's scope.
//!
//! The Hero's acts are [`resolve_hero`]'s (task 3.6): the Hero's Play and
//! Enqueue act on the selected season while the series Hero paints its episode
//! body and on the selected row otherwise, its heart flips the item's favourite,
//! and its body — the other Shows list — resolves the season dropdown and the
//! episode rows. So a `Choose` naming the body's season dropdown runs nothing
//! in [`resolve`], which resolves the destination's own list only.

use super::super::GuiLibraryCommand;
use super::super::list_layout::layout_command;
use crate::bridge::frame::hero::GuiHeroActionId;
use crate::bridge::frame::list::{GuiChoiceId, GuiChoiceKey, GuiRowActionId, GuiRowKey};
use crate::bridge::intent::{GuiHeroAct, GuiListAct, GuiListHeaderAct};
use crate::gui_core::GuiRowArtScope;
use crate::gui_core::{
    GuiCore, GuiDestinationKind, GuiLibraryMenuRow, GuiLibraryView, GuiRowDestination, GuiRowVerb,
    GuiShowsEpisodeRow, GuiShowsHero, GuiShowsProjection, GuiShowsRow, GuiShowsSeasonNode,
    GuiShowsSeries,
};
use mbv_ui_msg::QueueInsertAt;

use super::super::favourites::resolve::{self as favourites, GuiFavouritesListContext};
use super::neutral::{
    COLLECTIONS_CHOICE_ID, HERO_ENQUEUE, HERO_PLAY, HERO_SHUFFLE, SEASONS_CHOICE_ID,
    VIEW_CHOICE_ID, shows_list,
};
use super::{season_row_id, series_row_id};

/// One row of the Shows list that a list act addresses: a node of the All tree,
/// an episode leaf under an open season, or a flat New or Upcoming row.
enum ShowsListRow<'a> {
    /// A series row, which picks the series.
    Series(&'a GuiShowsSeries),
    /// A season row, which picks the season whose episodes the Hero shows.
    Season(&'a GuiShowsSeasonNode),
    /// An episode leaf of the tree, which plays but picks nothing.
    Episode(&'a GuiShowsEpisodeRow),
    /// A flat New or Upcoming row.
    Flat(&'a GuiShowsRow),
}

/// The command a Shows list act runs today (design D7, task 3.2).
///
/// `None` while the act runs no core command: the window owns that half of the
/// act (the open nodes a `Toggle` or a node's `Activate` flips, the row menu's
/// position), the act names no row of
/// the carried list (a letter heading, an Upcoming row, or a key a repaint no
/// longer holds), the row offers no such control, or Shows does not accept the
/// act at all (`Rename`).
pub(in crate::gui_core::gui_library) fn resolve(
    core: &mut GuiCore,
    lib_idx: usize,
    act: &GuiListAct,
) -> Option<GuiLibraryCommand> {
    let projection = core.gui_shows_projection(lib_idx);
    if projection.view.is_favourites_view() {
        return favourites::resolve(
            &GuiFavouritesListContext {
                list: projection.favourites.as_ref()?,
                lib_idx,
                destination: GuiDestinationKind::Shows { lib_idx },
            },
            act,
        );
    }
    match act {
        GuiListAct::Press(key) => press(lib_idx, &projection, key),
        GuiListAct::Activate(key) => activate(lib_idx, &projection, key),
        GuiListAct::Menu(key) => menu(&projection, key),
        GuiListAct::RowAction(key, action) => row_action(lib_idx, &projection, key, *action),
        GuiListAct::Header(act) => header(&projection, *act),
        // The view decides whether the list offers a layout (design D7): the
        // flat New list does, and the All tree and the Upcoming list paint no
        // layout switch, so their act resolves to nothing.
        GuiListAct::Layout(layout) => layout_command(shows_list(projection.view, lib_idx), *layout),
        GuiListAct::Choose(id, key) => choose(lib_idx, &projection, id, key),
        GuiListAct::RowsInView(keys) => Some(rows_in_view(&projection, keys)),
        GuiListAct::OpenRowsInView(keys) => Some(open_rows_in_view(lib_idx, &projection, keys)),
        // These acts run no core command: the open control's press paints the
        // node's children, which is the window's open-node state (design D11; a
        // series or season whose children have not landed asks the core for
        // them through the select its press already sends), Shows carries no
        // rename draft, and its rows never reorder.
        // The multi-selection resolves in `core_thread::intents`, ahead of every
        // destination's resolver.
        GuiListAct::SetMarks(..)
        | GuiListAct::Toggle(..)
        | GuiListAct::Rename(..)
        | GuiListAct::Reorder(..)
        // A Shows tree carries no collection row, so an open reports no
        // collection to keep.
        | GuiListAct::OpenCollection(..)
        // A cross-list drop resolves in `core_thread::intents`, ahead of a destination's resolver.
        | GuiListAct::Drop(..) => None,
    }
}

/// The open parent rows the list paints in view (`gui-component-architecture`,
/// the tree carrier): the open series rows' and open season rows' Service ids,
/// which the core's bounded in-view loader loads and a refresh reloads. A flat
/// view paints no tree, so its report names none — the empty report stops the
/// loader the All view started, exactly as the old painter's view guard did.
fn open_rows_in_view(
    lib_idx: usize,
    list: &GuiShowsProjection,
    keys: &[GuiRowKey],
) -> GuiLibraryCommand {
    let mut series = Vec::new();
    let mut seasons = Vec::new();
    if list.view == GuiLibraryView::All {
        for series_row in &list.series {
            if keys
                .iter()
                .any(|key| key.as_str() == series_row_id(&series_row.id))
            {
                series.push(series_row.id.clone());
            }
            for season in &series_row.seasons {
                if keys
                    .iter()
                    .any(|key| key.as_str() == season_row_id(&series_row.id, &season.id))
                {
                    seasons.push((series_row.id.clone(), season.id.clone()));
                }
            }
        }
    }
    GuiLibraryCommand::ShowsOpenInView {
        lib_idx,
        series,
        seasons,
    }
}

/// The rows in view the list paints (design D3): the view's row-art scope, with
/// each painted row's own id — the encoding the row-art fetch matches, which is
/// also the row key for a flat New or Upcoming row, and the series' raw Service
/// id for the All tree's top-level rows. A letter heading, a row a repaint no
/// longer holds, and a season or an episode (neither paints a thumb) carry no
/// fetch.
fn rows_in_view(list: &GuiShowsProjection, keys: &[GuiRowKey]) -> GuiLibraryCommand {
    let ids = keys
        .iter()
        .filter_map(|key| art_id(list, key.as_str()))
        .collect();
    GuiLibraryCommand::RowsInView {
        scope: rows_in_view_scope(list.view),
        ids,
    }
}

/// The id the core's row-art fetch matches for one painted key: a flat New or
/// Upcoming row's own id, or the series' raw Service id on the All tree. A
/// season and an episode paint no thumb, so they name no fetch.
fn art_id(list: &GuiShowsProjection, key: &str) -> Option<String> {
    match list.view {
        GuiLibraryView::All => list
            .series
            .iter()
            .find(|series| series_row_id(&series.id) == key)
            .map(|series| series.id.clone()),
        GuiLibraryView::New | GuiLibraryView::Upcoming => list
            .rows
            .iter()
            .find(|row| row.id == key)
            .map(|row| row.id.clone()),
        GuiLibraryView::Favourites
        | GuiLibraryView::FavouriteShows
        | GuiLibraryView::FavouriteEpisodes => None,
    }
}

/// The scope `view`'s list reports its rows in view under (gui-delineated-rows
/// design D7): each flat view names its own, and the All tree names the series
/// scope. A favourites view paints the Favourites frame, whose resolver names
/// the favourites scope, so its own scope never carries a fetch.
fn rows_in_view_scope(view: GuiLibraryView) -> GuiRowArtScope {
    match view {
        GuiLibraryView::New => GuiRowArtScope::ShowsNew,
        GuiLibraryView::Upcoming => GuiRowArtScope::ShowsUpcoming,
        GuiLibraryView::All
        | GuiLibraryView::Favourites
        | GuiLibraryView::FavouriteShows
        | GuiLibraryView::FavouriteEpisodes => GuiRowArtScope::ShowsSeries,
    }
}

/// A press picks the row (design D12): a series row selects the series, a
/// season row selects the season whose episodes the Hero shows, and a flat New
/// row selects itself. An episode leaf picks nothing — the series Hero owns its
/// episode Workspace — and an Upcoming row takes no select at all.
fn press(lib_idx: usize, list: &GuiShowsProjection, key: &GuiRowKey) -> Option<GuiLibraryCommand> {
    match list_row(list, key)? {
        ShowsListRow::Series(series) => Some(select(lib_idx, &series.id)),
        ShowsListRow::Season(season) => Some(GuiLibraryCommand::ShowsSelectSeason {
            lib_idx,
            season_id: season.id.clone(),
        }),
        ShowsListRow::Episode(_) => None,
        ShowsListRow::Flat(row) => (!row.display_only).then(|| select(lib_idx, &row.id)),
    }
}

/// The row act the destination's own paths send (design D12): `id` is the
/// row's stable Service identity.
fn row_act(lib_idx: usize, verb: GuiRowVerb, id: String) -> GuiLibraryCommand {
    GuiLibraryCommand::Row {
        dest: GuiRowDestination::Shows { lib_idx },
        verb,
        id,
    }
}

/// The series select the press sends.
fn select(lib_idx: usize, row: &str) -> GuiLibraryCommand {
    row_act(lib_idx, GuiRowVerb::Select, row.to_owned())
}

/// A double-click runs the row's activate path (design D3, D7): an episode
/// leaf and a flat New row play, and a series or season node flips its open
/// node, which the window owns — the `Toggle` act carries the state it wants.
/// An Upcoming row is display-only, so it plays nothing.
fn activate(
    lib_idx: usize,
    list: &GuiShowsProjection,
    key: &GuiRowKey,
) -> Option<GuiLibraryCommand> {
    match list_row(list, key)? {
        ShowsListRow::Series(_) | ShowsListRow::Season(_) => None,
        ShowsListRow::Episode(episode) => Some(play(lib_idx, &episode.episode_id)),
        ShowsListRow::Flat(row) => (!row.display_only).then(|| play(lib_idx, &row.id)),
    }
}

/// The play the row's own command carries.
fn play(lib_idx: usize, item_id: &str) -> GuiLibraryCommand {
    row_act(lib_idx, GuiRowVerb::Play, item_id.to_owned())
}

/// The context menu's press: the core builds the row's entries, and the window
/// keeps the position it paints the menu at. An Upcoming row and a letter
/// heading name no item, so they open no menu.
fn menu(list: &GuiShowsProjection, key: &GuiRowKey) -> Option<GuiLibraryCommand> {
    row_item_id(&list_row(list, key)?).map(|item_id| GuiLibraryCommand::RowMenu {
        row: GuiLibraryMenuRow::Emby(item_id),
    })
}

/// A hover control's press (gui-row-hover-actions design D3, D4): Play and
/// Enqueue run the commands the row's keys run, and Shuffle runs the row's own
/// menu entry. A series and a season are collections, so their menu carries
/// Shuffle; an episode and a flat row are no collection, so theirs does not. A
/// row that names no item offers none of the three.
fn row_action(
    lib_idx: usize,
    list: &GuiShowsProjection,
    key: &GuiRowKey,
    action: GuiRowActionId,
) -> Option<GuiLibraryCommand> {
    let row = list_row(list, key)?;
    let item_id = row_item_id(&row)?;
    match action {
        GuiRowActionId::Play => Some(play(lib_idx, &item_id)),
        GuiRowActionId::Enqueue => Some(row_act(
            lib_idx,
            GuiRowVerb::Queue(QueueInsertAt::Tail),
            item_id,
        )),
        GuiRowActionId::Shuffle => match row {
            ShowsListRow::Series(_) | ShowsListRow::Season(_) => Some(GuiLibraryCommand::Shuffle {
                row: GuiLibraryMenuRow::Emby(item_id),
            }),
            ShowsListRow::Episode(_) | ShowsListRow::Flat(_) => None,
        },
        // Shows offers no delete control on a row.
        GuiRowActionId::Delete => None,
    }
}

/// The header's presses (design D7): Sort sets the New list's sort through the
/// target its control carries, and Refresh reloads the destination in place —
/// Shows reloads the children of the open rows its in-view report holds, so the
/// command names no album id.
fn header(list: &GuiShowsProjection, act: GuiListHeaderAct) -> Option<GuiLibraryCommand> {
    match act {
        GuiListHeaderAct::Sort(sort) => {
            list.sort.as_ref().map(|frame| GuiLibraryCommand::ListSort {
                target: frame.target,
                sort,
            })
        }
        GuiListHeaderAct::Refresh => Some(GuiLibraryCommand::Refresh {
            album_ids: Vec::new(),
        }),
    }
}

/// A header dropdown's press (design D7; change `aggregate-libraries` design
/// D4): the member selector toggles its member or selects All, and the view
/// selector selects one of the destination's own views. A choice id the
/// destination carries no control for runs nothing, and so does a key that
/// names no view the destination offers.
fn choose(
    lib_idx: usize,
    list: &GuiShowsProjection,
    id: &GuiChoiceId,
    key: &GuiChoiceKey,
) -> Option<GuiLibraryCommand> {
    match id.as_str() {
        COLLECTIONS_CHOICE_ID => list
            .collections
            .as_ref()
            .map(|collections| collections.pressed(key.as_str())),
        VIEW_CHOICE_ID => {
            let view = GuiLibraryView::from_key(key.as_str())?;
            let destination = GuiDestinationKind::Shows { lib_idx };
            GuiLibraryView::choices(destination)
                .contains(&view)
                .then_some(GuiLibraryCommand::LibrarySetView { lib_idx, view })
        }
        _ => None,
    }
}

/// The item a row names for a command (gui-row-hover-actions design D3, D8): a
/// series' or season's own Service id, an episode's id, or a flat New row's id.
/// An Upcoming row is display-only and a letter heading names no row at all, so
/// neither names an item.
fn row_item_id(row: &ShowsListRow<'_>) -> Option<String> {
    match row {
        ShowsListRow::Series(series) => Some(series.id.clone()),
        ShowsListRow::Season(season) => Some(season.id.clone()),
        ShowsListRow::Episode(episode) => Some(episode.episode_id.clone()),
        ShowsListRow::Flat(row) => (!row.display_only).then(|| row.id.clone()),
    }
}

/// The row a key names in the carried list (design D6): the key encodings the
/// projection mints, matched through the same functions. A key the carried list
/// does not hold — a letter heading, or a row a repaint no longer carries —
/// names no row. The All tree and the flat views carry disjoint row sets, so a
/// stale key of the other view names no row either.
fn list_row<'a>(list: &'a GuiShowsProjection, key: &GuiRowKey) -> Option<ShowsListRow<'a>> {
    let key = key.as_str();
    for series in &list.series {
        if series_row_id(&series.id) == key {
            return Some(ShowsListRow::Series(series));
        }
        for season in &series.seasons {
            if season_row_id(&series.id, &season.id) == key {
                return Some(ShowsListRow::Season(season));
            }
            if let Some(episode_id) = key.strip_prefix("shows-episode:")
                && let Some(episode) = season
                    .episodes
                    .iter()
                    .flatten()
                    .find(|episode| episode.episode_id == episode_id)
            {
                return Some(ShowsListRow::Episode(episode));
            }
        }
    }
    list.rows
        .iter()
        .find(|row| row.id == key)
        .map(ShowsListRow::Flat)
}

/// The command a Shows Hero act runs today (design D7, task 3.6).
///
/// `None` while the act runs no core command: the action names no control the
/// Hero paints, the Hero's target names no item (no selected row and no selected
/// season), the body act names no episode or season of the carried workspace, or
/// the act is one the Hero carries no control for.
pub(in crate::gui_core::gui_library) fn resolve_hero(
    core: &mut GuiCore,
    lib_idx: usize,
    act: &GuiHeroAct,
) -> Option<GuiLibraryCommand> {
    let projection = core.gui_shows_projection(lib_idx);
    if projection.view.is_favourites_view() {
        return favourites::resolve_hero(projection.favourites.as_ref()?, act);
    }
    let hero = projection.hero.as_ref();
    match act {
        GuiHeroAct::Action(id) => hero_action(lib_idx, hero, projection.selected.as_deref(), id),
        // The Shows Hero is already at the series' place, so its title is no
        // link; it paints no More actions control either, so no press names
        // one.
        GuiHeroAct::Title | GuiHeroAct::MenuEntry(_) => None,
        GuiHeroAct::SetFavourite(favourite) => set_favourite(hero, *favourite),
        GuiHeroAct::Body(act) => body_act(lib_idx, hero, act),
    }
}

/// The Hero's action row (design D12): Play, Shuffle, and Enqueue act on the
/// item the Hero names. Shuffle rides a series Hero alone, whose target is a
/// season (a collection), so it runs the season's own shuffle.
fn hero_action(
    lib_idx: usize,
    hero: Option<&GuiShowsHero>,
    selected: Option<&str>,
    id: &GuiHeroActionId,
) -> Option<GuiLibraryCommand> {
    let item_id = action_target(hero, selected)?;
    match id.as_str() {
        HERO_PLAY => Some(play(lib_idx, &item_id)),
        HERO_SHUFFLE if hero.is_some_and(|hero| hero.workspace.is_some()) => {
            Some(GuiLibraryCommand::Shuffle {
                row: GuiLibraryMenuRow::Emby(item_id),
            })
        }
        HERO_ENQUEUE => Some(row_act(
            lib_idx,
            GuiRowVerb::Queue(QueueInsertAt::Tail),
            item_id,
        )),
        _ => None,
    }
}

/// The item the Hero's buttons act on (Q6 of the Hero look audit): the selected
/// season on a series Hero, and the selected row on an episode Hero — a season
/// is a folder, so the shared folder paths expand it.
fn action_target(hero: Option<&GuiShowsHero>, selected: Option<&str>) -> Option<String> {
    match hero.and_then(|hero| hero.workspace.as_ref()) {
        None => selected.map(ToOwned::to_owned),
        Some(workspace) => workspace.selected_season.clone(),
    }
}

/// The favourite heart (emby-favourites design D10): the write carries the state
/// the act names, so the heart, the menu entry, and every held copy flip
/// together. An item that supports no favourite paints no heart, so no press
/// sends one.
fn set_favourite(hero: Option<&GuiShowsHero>, favourite: bool) -> Option<GuiLibraryCommand> {
    let heart = hero?.heart.as_ref()?;
    Some(GuiLibraryCommand::SetFavourite {
        item_id: heart.item_id.clone(),
        favourite,
    })
}

/// The Hero's body acts (design D5): the body is the selected season's episode
/// Workspace, whose rows play and queue the episode they name and whose header
/// carries the season dropdown. A press selects nothing — the Workspace keeps no
/// cursor — and the body paints no row menu, no refresh, and no tree control.
fn body_act(
    lib_idx: usize,
    hero: Option<&GuiShowsHero>,
    act: &GuiListAct,
) -> Option<GuiLibraryCommand> {
    match act {
        GuiListAct::Activate(key) => body_play(lib_idx, hero, key),
        GuiListAct::RowAction(key, action) => body_row_action(lib_idx, hero, key, *action),
        GuiListAct::Choose(id, key) => body_choose(lib_idx, hero, id, key),
        // The Workspace keeps no cursor, so a press changes nothing; it paints
        // no row menu and no header control, carries no open control and no
        // rename draft, offers no List layout, and its rows-in-view report
        // belongs to LIST BASE.
        GuiListAct::Press(..)
        // The multi-selection resolves in `core_thread::intents`, ahead of every
        // destination's resolver.
        | GuiListAct::SetMarks(..)
        | GuiListAct::Toggle(..)
        | GuiListAct::Menu(..)
        | GuiListAct::Rename(..)
        | GuiListAct::Header(_)
        | GuiListAct::Layout(_)
        | GuiListAct::Reorder(..)
        | GuiListAct::RowsInView(_)
        | GuiListAct::OpenCollection(..)
        | GuiListAct::OpenRowsInView(_)
        // A cross-list drop resolves in `core_thread::intents`, ahead of a destination's resolver.
        | GuiListAct::Drop(..) => None,
    }
}

/// The body's play: the episode's own command, which the Workspace row's play
/// gesture sends today.
fn body_play(
    lib_idx: usize,
    hero: Option<&GuiShowsHero>,
    key: &GuiRowKey,
) -> Option<GuiLibraryCommand> {
    body_episode(hero, key).map(|episode_id| play(lib_idx, episode_id))
}

/// The body's hover controls: Play plays the episode, Enqueue appends it, and an
/// episode is no collection, so it offers no Shuffle and no Delete.
fn body_row_action(
    lib_idx: usize,
    hero: Option<&GuiShowsHero>,
    key: &GuiRowKey,
    action: GuiRowActionId,
) -> Option<GuiLibraryCommand> {
    let episode_id = body_episode(hero, key)?;
    match action {
        GuiRowActionId::Play => Some(play(lib_idx, episode_id)),
        GuiRowActionId::Enqueue => Some(row_act(
            lib_idx,
            GuiRowVerb::Queue(QueueInsertAt::Tail),
            episode_id.to_owned(),
        )),
        GuiRowActionId::Shuffle | GuiRowActionId::Delete => None,
    }
}

/// The body's header dropdown: the season selector sends the select-season
/// command its entry names. A choice id the body paints no dropdown for, and a
/// key that names no season of the carried workspace, run nothing.
fn body_choose(
    lib_idx: usize,
    hero: Option<&GuiShowsHero>,
    id: &GuiChoiceId,
    key: &GuiChoiceKey,
) -> Option<GuiLibraryCommand> {
    if id.as_str() != SEASONS_CHOICE_ID {
        return None;
    }
    let workspace = hero?.workspace.as_ref()?;
    workspace
        .seasons
        .iter()
        .any(|season| season.season_id == key.as_str())
        .then(|| GuiLibraryCommand::ShowsSelectSeason {
            lib_idx,
            season_id: key.as_str().to_owned(),
        })
}

/// The episode the Hero's body carries under `key` (design D5): the selected
/// season's rows. A key the carried workspace no longer holds names no episode.
fn body_episode<'a>(hero: Option<&'a GuiShowsHero>, key: &GuiRowKey) -> Option<&'a str> {
    let workspace = hero?.workspace.as_ref()?;
    workspace
        .episodes
        .iter()
        .find(|episode| episode.episode_id == key.as_str())
        .map(|episode| episode.episode_id.as_str())
}
