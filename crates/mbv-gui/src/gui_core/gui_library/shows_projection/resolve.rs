//! The Shows destination's list acts, resolved to the commands the destination
//! runs (design D7 of `gui-component-architecture`, task 3.2). The window sends
//! a `GuiListAct` keyed by the list and the row's stable identity, and this
//! module maps it to the command, so no destination behaviour moves into the
//! window.
//!
//! The acts the window runs itself resolve to `None`: the open nodes of a
//! `Toggle` or a node's `Activate`, and the row menu's position stay window
//! list state (design D11). A section row names no item, and an Upcoming
//! premiere is display-only (design D9), so every row act on them resolves to
//! `None`. The rows-in-view report resolves here (design D3), because LIST BASE
//! reports the painted frame's neutral keys.
//!
//! The Hero's acts are [`resolve_hero`]'s (task 3.6; change
//! `shows-hero-season-sections` design D7): the Hero's Play, Shuffle, and
//! Enqueue act on the picked series while the series Hero paints its seasons
//! body and on the selected episode otherwise, its heart flips the item's
//! favourite, and its body — the other Shows list — resolves the episode rows
//! of every season section, each season header's own Play, Enqueue, and Shuffle
//! on that season.

use super::super::GuiLibraryCommand;
use super::neutral::section_series_ids;
use crate::bridge::frame::hero::GuiHeroActionId;
use crate::bridge::frame::list::{GuiChoiceId, GuiChoiceKey, GuiRowActionId, GuiRowKey};
use crate::bridge::intent::{GuiHeroAct, GuiListAct, GuiListHeaderAct};
use crate::gui_core::GuiRowArtScope;
use crate::gui_core::GuiShowsSection;
use crate::gui_core::gui_library::command::{GuiGroup, group_verb};
use crate::gui_core::{
    GuiCore, GuiLibraryMenuRow, GuiRowDestination, GuiRowVerb, GuiShowsEpisodeRow, GuiShowsHero,
    GuiShowsProjection, GuiShowsRow, GuiShowsSeasonNode, GuiShowsSeries,
};
use mbv_ui_msg::QueueInsertAt;

use super::keys::{
    ShowsBranch, episode_row_id, favourite_row_id, is_favourite_series_card, recent_row_id,
    season_row_id, season_section_id, series_row_id, upcoming_row_id,
};
use super::neutral::{COLLECTIONS_CHOICE_ID, HERO_ENQUEUE, HERO_PLAY, HERO_SHUFFLE};

/// One row of the Shows tree that a list act addresses.
enum ShowsListRow<'a> {
    /// A series row, which picks the series.
    Series(&'a GuiShowsSeries),
    /// A season row, which picks the season whose episodes the Hero shows.
    Season(&'a GuiShowsSeasonNode),
    /// An episode leaf under a season, which plays but picks nothing.
    Episode(&'a GuiShowsEpisodeRow),
    /// A Recent row or a favourite episode row.
    Item(&'a GuiShowsRow),
    /// An Upcoming premiere, which is display-only.
    Premiere,
}

/// The command a Shows list act runs (design D7, task 3.2).
///
/// `None` while the act runs no core command: the window owns that half of the
/// act (the open nodes a `Toggle` or a node's `Activate` flips, the row menu's
/// position), the act names no row of the carried list (a section row, or a key
/// a repaint no longer holds), the row offers no such control, or Shows does not
/// accept the act at all (`Rename`).
pub(in crate::gui_core::gui_library) fn resolve(
    core: &mut GuiCore,
    lib_idx: usize,
    act: &GuiListAct,
) -> Option<GuiLibraryCommand> {
    // The open-section report needs no projection: the core keeps the section
    // the tree left open, and nothing the list shows changes with it.
    if let GuiListAct::OpenCollection(key) = act {
        core.gui.shows_open.report(lib_idx, key.as_ref());
        return None;
    }
    let projection = core.gui_shows_projection(lib_idx);
    match act {
        GuiListAct::Press(key) => press(lib_idx, &projection, key),
        GuiListAct::Activate(key) => activate(lib_idx, &projection, key),
        GuiListAct::Menu(key) => menu(&projection, key),
        GuiListAct::RowAction(key, action) => match GuiShowsSection::from_row_id(key.as_str()) {
            Some(section) => Some(GuiLibraryCommand::Group {
                group: GuiGroup::Folders {
                    lib_idx,
                    ids: section_series_ids(&projection, section),
                },
                verb: group_verb(*action)?,
            }),
            None => row_action(lib_idx, &projection, key, *action),
        },
        GuiListAct::Header(act) => header(*act),
        GuiListAct::Choose(id, key) => choose(&projection, id, key),
        GuiListAct::RowsInView(keys) => Some(rows_in_view(&projection, keys)),
        GuiListAct::OpenRowsInView(keys) => Some(open_rows_in_view(lib_idx, &projection, keys)),
        // These acts run no core command: the open control's press paints the
        // node's children, which is the window's open-node state (design D11; a
        // series or season whose children have not landed asks the core for
        // them through its in-view report), Shows carries no rename draft, its
        // rows never reorder, and its list offers no List layout.
        // The multi-selection resolves in `core_thread::intents`, ahead of every
        // destination's resolver.
        GuiListAct::SetMarks(..)
        | GuiListAct::Toggle(..)
        | GuiListAct::Rename(..)
        | GuiListAct::Reorder(..)
        | GuiListAct::Layout(_)
        | GuiListAct::Search(_)
        // Handled above.
        | GuiListAct::OpenCollection(..)
        // A cross-list drop resolves in `core_thread::intents`, ahead of a destination's resolver.
        | GuiListAct::Drop(..) => None,
    }
}

/// The open parent rows the list paints in view (`gui-component-architecture`,
/// the tree carrier): the open series rows' and open season rows' Service ids,
/// which the core's bounded in-view loader loads and a refresh reloads.
///
/// An open series that paints with exactly one season reports that season too
/// (design D9): the tree flattens it, so the series row stands for the season
/// and no season row is painted to name it, and a refresh must still reload the
/// episodes under it.
fn open_rows_in_view(
    lib_idx: usize,
    list: &GuiShowsProjection,
    keys: &[GuiRowKey],
) -> GuiLibraryCommand {
    let painted = |row: String| keys.iter().any(|key| key.as_str() == row);
    let mut series = Vec::new();
    let mut seasons = Vec::new();
    // Only the letter tree paints series rows: the summary panel's favourite
    // series paint flat, so they hold no open row (change
    // `library-summary-panel` design D4).
    for node in &list.series {
        if painted(series_row_id(ShowsBranch::Letter, &node.id)) {
            series.push(node.id.clone());
            if let [season] = node.seasons.as_slice() {
                seasons.push((node.id.clone(), season.id.clone()));
            }
        }
        for season in &node.seasons {
            if painted(season_row_id(ShowsBranch::Letter, &node.id, &season.id)) {
                seasons.push((node.id.clone(), season.id.clone()));
            }
        }
    }
    GuiLibraryCommand::ShowsOpenInView {
        lib_idx,
        series,
        seasons,
    }
}

/// The rows in view the list paints (design D3): the keys of the rows that
/// paint a thumb, which the row-art fetch reads. A section, a season, and an
/// episode leaf paint none.
fn rows_in_view(list: &GuiShowsProjection, keys: &[GuiRowKey]) -> GuiLibraryCommand {
    let ids = keys
        .iter()
        .filter(|key| {
            matches!(
                list_row(list, key),
                Some(ShowsListRow::Series(_) | ShowsListRow::Item(_) | ShowsListRow::Premiere)
            )
        })
        .map(|key| key.as_str().to_owned())
        .collect();
    GuiLibraryCommand::RowsInView {
        scope: GuiRowArtScope::Shows,
        ids,
    }
}

/// A press picks the row (design D12): a series, season, or tree episode leaf
/// gives the Hero its series (opening the season and highlighting the episode
/// for a tree leaf), and a Recent or favourite episode row gives it that
/// episode. An Upcoming row takes no select at all.
fn press(lib_idx: usize, list: &GuiShowsProjection, key: &GuiRowKey) -> Option<GuiLibraryCommand> {
    match list_row(list, key)? {
        ShowsListRow::Series(_)
        | ShowsListRow::Season(_)
        | ShowsListRow::Episode(_)
        | ShowsListRow::Item(_) => Some(row_act(
            lib_idx,
            GuiRowVerb::Select,
            key.as_str().to_owned(),
        )),
        ShowsListRow::Premiere => None,
    }
}

/// The row act the destination's own paths send (design D12): `id` is the
/// row's key for a select and its Service identity for a play or an add.
fn row_act(lib_idx: usize, verb: GuiRowVerb, id: String) -> GuiLibraryCommand {
    GuiLibraryCommand::Row {
        dest: GuiRowDestination::Shows { lib_idx },
        verb,
        id,
    }
}

/// A double-click runs the row's activate path (design D3, D7): an episode
/// plays, and a series or season node flips its open node, which the window
/// owns. An Upcoming row is display-only, so it plays nothing.
fn activate(
    lib_idx: usize,
    list: &GuiShowsProjection,
    key: &GuiRowKey,
) -> Option<GuiLibraryCommand> {
    match list_row(list, key)? {
        // The summary panel paints its favourite series flat, so the card has
        // no node to open: its double-click plays the series (change
        // `library-summary-panel` design D4), where the tree's series row uses
        // the same double-click to open its seasons.
        ShowsListRow::Series(series) if is_favourite_series_card(key.as_str()) => {
            Some(play(lib_idx, &series.id))
        }
        ShowsListRow::Series(_) | ShowsListRow::Season(_) | ShowsListRow::Premiere => None,
        ShowsListRow::Episode(episode) => Some(play(lib_idx, &episode.episode_id)),
        ShowsListRow::Item(row) => Some(play(lib_idx, &row.id)),
    }
}

/// The play the row's own command carries.
fn play(lib_idx: usize, item_id: &str) -> GuiLibraryCommand {
    row_act(lib_idx, GuiRowVerb::Play, item_id.to_owned())
}

/// The context menu's press: the core builds the row's entries, and the window
/// keeps the position it paints the menu at. A section row and an Upcoming row
/// name no item, so they open no menu.
fn menu(list: &GuiShowsProjection, key: &GuiRowKey) -> Option<GuiLibraryCommand> {
    row_item_id(&list_row(list, key)?)
        .map(|item_id| GuiLibraryCommand::row_menu(GuiLibraryMenuRow::Emby(item_id)))
}

/// A hover control's press on a tree row (gui-row-hover-actions design D3, D4):
/// the item the row names, and whether that item is a collection whose menu
/// carries Shuffle.
fn row_action(
    lib_idx: usize,
    list: &GuiShowsProjection,
    key: &GuiRowKey,
    action: GuiRowActionId,
) -> Option<GuiLibraryCommand> {
    let row = list_row(list, key)?;
    let item_id = row_item_id(&row)?;
    let collection = matches!(row, ShowsListRow::Series(_) | ShowsListRow::Season(_));
    item_action(lib_idx, item_id, collection, action)
}

/// The commands an item's hover control runs (gui-row-hover-actions design D3,
/// D4): Play and Enqueue run the commands the row's keys run, and Shuffle runs
/// the item's own menu entry, which only a collection — a series or a season —
/// carries. Shows offers no delete control on an item.
fn item_action(
    lib_idx: usize,
    item_id: String,
    collection: bool,
    action: GuiRowActionId,
) -> Option<GuiLibraryCommand> {
    match action {
        GuiRowActionId::Play => Some(play(lib_idx, &item_id)),
        GuiRowActionId::Enqueue => Some(row_act(
            lib_idx,
            GuiRowVerb::Queue(QueueInsertAt::Tail),
            item_id,
        )),
        GuiRowActionId::Shuffle if collection => Some(GuiLibraryCommand::Shuffle {
            row: GuiLibraryMenuRow::Emby(item_id),
        }),
        GuiRowActionId::Shuffle | GuiRowActionId::Delete => None,
    }
}

/// The header's presses (design D7): Refresh reloads the destination in place —
/// Shows reloads the children of the open rows its in-view report holds, so the
/// command names no album id. The header paints no sort control.
fn header(act: GuiListHeaderAct) -> Option<GuiLibraryCommand> {
    match act {
        GuiListHeaderAct::Sort(_) => None,
        GuiListHeaderAct::Refresh => Some(GuiLibraryCommand::Refresh {
            album_ids: Vec::new(),
        }),
    }
}

/// The header dropdown's press (change `aggregate-libraries` design D4): the
/// member selector toggles its member or selects All.
fn choose(
    list: &GuiShowsProjection,
    id: &GuiChoiceId,
    key: &GuiChoiceKey,
) -> Option<GuiLibraryCommand> {
    if id.as_str() != COLLECTIONS_CHOICE_ID {
        return None;
    }
    list.collections
        .as_ref()
        .map(|collections| collections.pressed(key.as_str()))
}

/// The item a row names for a command (gui-row-hover-actions design D3, D8): a
/// series' or season's own Service id, or an episode's id. An Upcoming row is
/// display-only, so it names no item.
fn row_item_id(row: &ShowsListRow<'_>) -> Option<String> {
    match row {
        ShowsListRow::Series(series) => Some(series.id.clone()),
        ShowsListRow::Season(season) => Some(season.id.clone()),
        ShowsListRow::Episode(episode) => Some(episode.episode_id.clone()),
        ShowsListRow::Item(row) => Some(row.id.clone()),
        ShowsListRow::Premiere => None,
    }
}

/// The row a key names in the carried list (design D6): the key encodings the
/// projection mints, matched through the same functions. A key the carried list
/// does not hold — a section row, or a row a repaint no longer carries — names
/// no row.
fn list_row<'a>(list: &'a GuiShowsProjection, key: &GuiRowKey) -> Option<ShowsListRow<'a>> {
    let key = key.as_str();
    if let Some(row) = list.recent.iter().find(|row| recent_row_id(&row.id) == key) {
        return Some(ShowsListRow::Item(row));
    }
    if list
        .upcoming
        .iter()
        .any(|row| upcoming_row_id(&row.id) == key)
    {
        return Some(ShowsListRow::Premiere);
    }
    if let Some(row) = list
        .favourite_episodes
        .iter()
        .find(|row| favourite_row_id(&row.id) == key)
    {
        return Some(ShowsListRow::Item(row));
    }
    tree_row(ShowsBranch::Favourites, &list.favourite_series, key)
        .or_else(|| tree_row(ShowsBranch::Letter, &list.series, key))
}

/// The series, season, or episode leaf `key` names under `branch`.
fn tree_row<'a>(
    branch: ShowsBranch,
    nodes: &'a [GuiShowsSeries],
    key: &str,
) -> Option<ShowsListRow<'a>> {
    for series in nodes {
        if series_row_id(branch, &series.id) == key {
            return Some(ShowsListRow::Series(series));
        }
        for season in &series.seasons {
            if season_row_id(branch, &series.id, &season.id) == key {
                return Some(ShowsListRow::Season(season));
            }
            if let Some(episode) = season
                .episodes
                .iter()
                .flatten()
                .find(|episode| episode_row_id(branch, &episode.episode_id) == key)
            {
                return Some(ShowsListRow::Episode(episode));
            }
        }
    }
    None
}

/// The command a Shows Hero act runs today (design D7, task 3.6).
///
/// `None` while the act runs no core command: the action names no control the
/// Hero paints, the Hero's target names no item (no selected row), the body act
/// names no episode of the carried workspace, or the act is one the Hero
/// carries no control for.
pub(in crate::gui_core::gui_library) fn resolve_hero(
    core: &mut GuiCore,
    lib_idx: usize,
    act: &GuiHeroAct,
) -> Option<GuiLibraryCommand> {
    // The body's scroll reports need no projection: no body row carries artwork,
    // and the body is no tree, so no open parent row asks for a load.
    if let GuiHeroAct::Body(GuiListAct::RowsInView(_) | GuiListAct::OpenRowsInView(_), _) = act {
        return None;
    }
    let projection = core.gui_shows_projection(lib_idx);
    let hero = projection.hero.as_ref();
    match act {
        GuiHeroAct::Action(id) => hero_action(lib_idx, hero, projection.selected.as_deref(), id),
        // The Shows Hero is already at the series' place, so its title is no
        // link; it paints no More actions control either, so no press names
        // one.
        GuiHeroAct::Title | GuiHeroAct::MenuEntry(_) => None,
        GuiHeroAct::SetFavourite(favourite) => set_favourite(hero, *favourite),
        GuiHeroAct::Body(act, ..) => body_act(lib_idx, hero, act),
    }
}

/// The Hero's action row (design D12; change `shows-hero-season-sections` design
/// D7): Play, Shuffle, and Enqueue act on the picked row — the series on a series
/// Hero and the episode on an episode Hero. A series is a folder, so the shared
/// folder paths expand it into every episode. Shuffle rides a series Hero alone.
fn hero_action(
    lib_idx: usize,
    hero: Option<&GuiShowsHero>,
    selected: Option<&str>,
    id: &GuiHeroActionId,
) -> Option<GuiLibraryCommand> {
    let item_id = selected?.to_owned();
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

/// The Hero's body acts (design D5): the body is the series Hero's seasons
/// list, whose episode rows play and queue the episode they name. A press
/// selects nothing — the body keeps no cursor — and the body paints no row
/// menu, no refresh, and no tree control.
fn body_act(
    lib_idx: usize,
    hero: Option<&GuiShowsHero>,
    act: &GuiListAct,
) -> Option<GuiLibraryCommand> {
    match act {
        GuiListAct::Activate(key) => body_play(lib_idx, hero, key),
        GuiListAct::RowAction(key, action) => body_row_action(lib_idx, hero, key, *action),
        // The body keeps no cursor, so a press changes nothing; it paints no
        // row menu, no dropdown, and no header control, carries no open control
        // and no rename draft, and offers no List layout.
        GuiListAct::Press(..)
        // The multi-selection resolves in `core_thread::intents`, ahead of every
        // destination's resolver.
        | GuiListAct::SetMarks(..)
        | GuiListAct::Toggle(..)
        | GuiListAct::Menu(..)
        | GuiListAct::Rename(..)
        | GuiListAct::Choose(..)
        | GuiListAct::Header(_)
        | GuiListAct::Layout(_)
        | GuiListAct::Search(_)
        | GuiListAct::Reorder(..)
        | GuiListAct::OpenCollection(..)
        // `resolve_hero` handles the two scroll reports.
        | GuiListAct::RowsInView(_)
        | GuiListAct::OpenRowsInView(_)
        // A cross-list drop resolves in `core_thread::intents`, ahead of a destination's resolver.
        | GuiListAct::Drop(..) => None,
    }
}

/// The body's play: the episode's own command, which the body row's play
/// gesture sends.
fn body_play(
    lib_idx: usize,
    hero: Option<&GuiShowsHero>,
    key: &GuiRowKey,
) -> Option<GuiLibraryCommand> {
    body_episode(hero, key).map(|episode_id| play(lib_idx, episode_id))
}

/// The body's hover controls (design D5; change `shows-hero-season-sections`
/// design D7): a season header's Play, Enqueue, and Shuffle act on that season,
/// the same three controls the tree's season rows take, while an episode row's
/// Play and Enqueue act on the episode it names.
fn body_row_action(
    lib_idx: usize,
    hero: Option<&GuiShowsHero>,
    key: &GuiRowKey,
    action: GuiRowActionId,
) -> Option<GuiLibraryCommand> {
    if let Some(season_id) = body_season(hero, key) {
        return item_action(lib_idx, season_id.to_owned(), true, action);
    }
    let episode_id = body_episode(hero, key)?;
    item_action(lib_idx, episode_id.to_owned(), false, action)
}

/// The season a body header key names (change `shows-hero-season-sections`
/// design D7): the season `keys::season_section_id` reads from the key, matched
/// inside the carried workspace. A key the carried workspace no longer holds
/// names no season.
fn body_season<'a>(hero: Option<&'a GuiShowsHero>, key: &GuiRowKey) -> Option<&'a str> {
    let workspace = hero?.workspace.as_ref()?;
    let season_id = season_section_id(key.as_str())?;
    workspace
        .seasons
        .iter()
        .find(|season| season.season_id == season_id)
        .map(|season| season.season_id.as_str())
}

/// The episode the Hero's body carries under `key` (design D5): the rows of the
/// series' season sections. A key the carried workspace no longer holds names no
/// episode.
fn body_episode<'a>(hero: Option<&'a GuiShowsHero>, key: &GuiRowKey) -> Option<&'a str> {
    let workspace = hero?.workspace.as_ref()?;
    workspace
        .seasons
        .iter()
        .flat_map(|season| season.episodes.iter().flatten())
        .find(|episode| episode.episode_id == key.as_str())
        .map(|episode| episode.episode_id.as_str())
}
