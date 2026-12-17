//! The Podcasts tree's list and Hero acts, resolved to the writes and the
//! commands the destination runs (change `podcasts-grouped-tree-view` design D3,
//! D4). The window sends a `GuiListAct` or a `GuiHeroAct` keyed by the list and
//! the row's branch-scoped key, and this module maps it to the write or the
//! command, so no destination behaviour moves into the window.
//!
//! A band's open is the destination's own write: it stores the group, clears
//! that group's terminal failure mark, commits the group's detail scope, and
//! starts the group's lazy load, and the `Incoming` band's switch stores the
//! rolling window. Both write the state the existing launch save reads after a
//! user input, so neither needs a save call of its own.
//!
//! An episode row's press, double-click, menu, and hover control name the
//! episode the row's key carries. A category band and the spacer name no
//! episode, so every one of those acts on them resolves to nothing. The acts the
//! window or the core's own passes run — the tree's open state, the rename
//! draft, a reorder, the multi-selection, the two in-view reports, and a
//! cross-list drop — resolve to nothing here as well.
//!
//! The rows-in-view report is LIST BASE's (design D3) — the base reports the
//! painted rows' neutral keys, and this module turns each painted episode row's
//! branch-scoped key into the canonical identity the core's row-art fetch
//! matches. The Hero's acts are [`resolve_hero`]'s: Play and Enqueue name the
//! picked episode.

use super::super::GuiLibraryCommand;
use super::super::list_layout::{GuiLayoutList, layout_command};
use super::keys;
use super::neutral::{COLLECTIONS_CHOICE_ID, HERO_ENQUEUE, HERO_PLAY, window_of};
use crate::bridge::frame::hero::GuiHeroActionId;
use crate::bridge::frame::list::{
    GuiChoiceId, GuiChoiceKey, GuiListRowFrame, GuiRowActionId, GuiRowKey,
};
use crate::bridge::intent::{GuiHeroAct, GuiListAct, GuiListHeaderAct};
use crate::gui_core::gui_client_state::GuiClientState;
use crate::gui_core::gui_library::podcasts::{open_podcast_group, set_podcast_window};
use crate::gui_core::{
    GuiCore, GuiLibraryMenuRow, GuiPodcastEpisodeId, GuiPodcastsHero, GuiPodcastsProjection,
    GuiRowArtScope, GuiRowDestination, GuiRowVerb,
};
use mbv_client_core::App;
use mbv_ui_msg::QueueInsertAt;

/// The command a Podcasts tree list act runs (design D3, D4).
///
/// A band act resolves to the write it makes and runs no further command: the
/// open stores the group and the switch stores the window. An episode row's act
/// names the episode its key carries; a category band, the spacer, and a key a
/// repaint no longer holds name no episode.
pub(in crate::gui_core::gui_library) fn resolve(
    core: &mut GuiCore,
    lib_idx: usize,
    act: &GuiListAct,
) -> Option<GuiLibraryCommand> {
    let painted = |core: &GuiCore| super::neutral::tree_rows(&core.app, &core.gui, lib_idx);
    match act {
        // A band's open is the destination's own write (design D4): the group
        // is stored, its failure mark cleared, its scope committed, and its
        // lazy load started, and a closed band closes every group. The window
        // owns the tree's open set, so the open it reports here is the whole
        // of the act.
        GuiListAct::OpenCollection(key) => {
            let group = key.as_ref().and_then(|key| keys::group_of(key.as_str()));
            open_podcast_group(&mut core.app, &mut core.gui, lib_idx, group);
            None
        }
        // The `Incoming` band's switch stores the rolling window (design D3,
        // D4): the band paints the active one, so the write re-narrows the rows
        // the cached episodes paint with no fetch. No other band paints a
        // switch, so an option on one names no window.
        GuiListAct::RowChoice(key, choice) => {
            choose_window(&core.app, &mut core.gui, lib_idx, key, choice);
            None
        }
        GuiListAct::Press(key) => press(lib_idx, &painted(core), key),
        GuiListAct::Activate(key) => episode_act(lib_idx, &painted(core), key, GuiRowVerb::Play),
        GuiListAct::Menu(key) => menu(&painted(core), key),
        GuiListAct::RowAction(key, action) => row_action(lib_idx, &painted(core), key, *action),
        GuiListAct::Header(act) => header(*act),
        // The retired flat list's two header controls: the tree paints no List
        // layout switch and no dropdown, and row 5.1 removes both with the
        // sort and collection machinery.
        GuiListAct::Layout(layout) => layout_command(GuiLayoutList::Podcasts(lib_idx), *layout),
        GuiListAct::Choose(id, key) => choose(&core.gui_podcasts_projection(lib_idx), id, key),
        GuiListAct::RowsInView(keys) => Some(rows_in_view(&painted(core), keys)),
        // These acts run no core command: the rename draft, a reorder, and the
        // open control's own tree state are the window's (design D11 of
        // `gui-component-architecture`), the tree reports no open parent to
        // load (an open band's rows are the cached episodes the frame paints),
        // and the multi-selection and a cross-list drop resolve in
        // `core_thread::intents`, ahead of every destination's resolver.
        GuiListAct::Toggle(..)
        | GuiListAct::Rename(..)
        | GuiListAct::Reorder(..)
        | GuiListAct::OpenRowsInView(_)
        | GuiListAct::SetMarks(..)
        | GuiListAct::Drop(..) => None,
    }
}

/// A press picks the row (design D3): the tree stores the pressed row's
/// branch-scoped key, so the Hero describes that episode and the tree marks
/// that row. A category band and the spacer pick nothing.
fn press(
    lib_idx: usize,
    painted: &[GuiListRowFrame],
    key: &GuiRowKey,
) -> Option<GuiLibraryCommand> {
    episode_of(painted, key).map(|_| row_act(lib_idx, GuiRowVerb::Select, key.as_str().to_owned()))
}

/// An episode row's play, add, or select (design D3, D12): the episode's own
/// `(show, episode)` identity, which the destination's row command resolves.
fn episode_act(
    lib_idx: usize,
    painted: &[GuiListRowFrame],
    key: &GuiRowKey,
    verb: GuiRowVerb,
) -> Option<GuiLibraryCommand> {
    episode_of(painted, key).map(|id| row_act(lib_idx, verb, id))
}

/// The context menu's press names the row's episode (design D8, D15): the core
/// builds the row's entries, and the window keeps the position it paints the
/// menu at. A category band and the spacer open no menu.
fn menu(painted: &[GuiListRowFrame], key: &GuiRowKey) -> Option<GuiLibraryCommand> {
    episode_of(painted, key).map(|id| GuiLibraryCommand::RowMenu {
        row: GuiLibraryMenuRow::Audiobookshelf(id),
    })
}

/// A hover control's press (gui-row-hover-actions design D3, D4): Play and
/// Enqueue run the commands the row's keys run. An episode is no collection, so
/// its hover offers no Shuffle and the act runs nothing.
fn row_action(
    lib_idx: usize,
    painted: &[GuiListRowFrame],
    key: &GuiRowKey,
    action: GuiRowActionId,
) -> Option<GuiLibraryCommand> {
    let verb = match action {
        GuiRowActionId::Play => GuiRowVerb::Play,
        GuiRowActionId::Enqueue => GuiRowVerb::Queue(QueueInsertAt::Tail),
        GuiRowActionId::Shuffle | GuiRowActionId::Delete => return None,
    };
    episode_act(lib_idx, painted, key, verb)
}

/// The row act the destination's own paths send (design D12): `id` is the row's
/// branch-scoped key for a select and the episode's identity for a play or an
/// add.
fn row_act(lib_idx: usize, verb: GuiRowVerb, id: String) -> GuiLibraryCommand {
    GuiLibraryCommand::Row {
        dest: GuiRowDestination::Podcasts { lib_idx },
        verb,
        id,
    }
}

/// The rows in view the tree paints (design D3, D4): each painted episode row's
/// canonical identity, which the row-art fetch matches. A band and the spacer
/// paint no thumb, so they carry no fetch.
fn rows_in_view(painted: &[GuiListRowFrame], keys: &[GuiRowKey]) -> GuiLibraryCommand {
    let ids = keys
        .iter()
        .filter_map(|key| episode_of(painted, key))
        .filter_map(|encoded| GuiPodcastEpisodeId::decode(&encoded))
        .map(|episode| episode.encode())
        .collect();
    GuiLibraryCommand::RowsInView {
        scope: GuiRowArtScope::Podcasts,
        ids,
    }
}

/// The episode identity a painted row key carries (design D3): the canonical
/// [`GuiPodcastEpisodeId::encode`] string the row was keyed with. `None` while
/// the key names no episode row the tree paints — a category band, the spacer,
/// or a row a repaint no longer holds.
fn episode_of(painted: &[GuiListRowFrame], key: &GuiRowKey) -> Option<String> {
    painted
        .iter()
        .find(|row| row.key == *key)
        .and_then(|row| keys::episode_of(row.key.as_str()))
        .map(str::to_owned)
}

/// Store the rolling window the `Incoming` band's switch selected (design D3,
/// D4): the band's window under the destination's stable identity, and the
/// default for an option key no band paints.
fn choose_window(
    app: &App,
    gui: &mut GuiClientState,
    lib_idx: usize,
    key: &GuiRowKey,
    choice: &GuiChoiceKey,
) {
    if key.as_str() != keys::INCOMING_GROUP {
        return;
    }
    set_podcast_window(
        app,
        gui,
        lib_idx,
        window_of(choice.as_str()).unwrap_or_default(),
    );
}

/// The header's presses (design D3): Refresh refetches the open group in place —
/// the tree names no album id and paints no sort control, so a sort press names
/// nothing.
fn header(act: GuiListHeaderAct) -> Option<GuiLibraryCommand> {
    match act {
        GuiListHeaderAct::Refresh => Some(GuiLibraryCommand::Refresh {
            album_ids: Vec::new(),
        }),
        GuiListHeaderAct::Sort(_) => None,
    }
}

/// A header dropdown's press (design D7): the show selector's All row selects
/// All and every other row toggles its show. The tree paints no dropdown, so the
/// choice id names no painted control until row 5.1 removes the selector.
fn choose(
    list: &GuiPodcastsProjection,
    id: &GuiChoiceId,
    key: &GuiChoiceKey,
) -> Option<GuiLibraryCommand> {
    (id.as_str() == COLLECTIONS_CHOICE_ID).then(|| list.collections.pressed(key.as_str()))
}

/// The command a Podcasts Hero act runs (design D3). `None` while the act runs
/// no core command: no episode is picked, the picked row is no longer painted,
/// the action names no control the Hero paints, the act is the linked title,
/// which this Hero never sends, a More-actions entry, the favourite toggle the
/// episode Hero paints no heart for, or a body act, which a Hero with no body
/// band never sends.
pub(in crate::gui_core::gui_library) fn resolve_hero(
    core: &mut GuiCore,
    lib_idx: usize,
    act: &GuiHeroAct,
) -> Option<GuiLibraryCommand> {
    let projection = core.gui_podcasts_projection(lib_idx);
    let hero = projection.hero.as_ref();
    match act {
        GuiHeroAct::Action(id) => hero_action(lib_idx, &projection, hero, id),
        GuiHeroAct::Title
        | GuiHeroAct::MenuEntry(_)
        | GuiHeroAct::SetFavourite(_)
        | GuiHeroAct::Body(_) => None,
    }
}

/// The Hero's action row (design D12): Play and Enqueue name the picked row's
/// episode.
fn hero_action(
    lib_idx: usize,
    list: &GuiPodcastsProjection,
    hero: Option<&GuiPodcastsHero>,
    id: &GuiHeroActionId,
) -> Option<GuiLibraryCommand> {
    let item_id = selected_episode(list, hero)?;
    match id.as_str() {
        HERO_PLAY => Some(row_act(lib_idx, GuiRowVerb::Play, item_id)),
        HERO_ENQUEUE => Some(row_act(
            lib_idx,
            GuiRowVerb::Queue(QueueInsertAt::Tail),
            item_id,
        )),
        _ => None,
    }
}

/// The picked row's episode the Hero's controls name (design D3): the episode
/// the picked branch-scoped row key carries, only while the frame also carries a
/// Hero.
fn selected_episode(
    list: &GuiPodcastsProjection,
    hero: Option<&GuiPodcastsHero>,
) -> Option<String> {
    hero?;
    let selected = list.selected.as_deref()?;
    keys::episode_of(selected).map(str::to_owned)
}
