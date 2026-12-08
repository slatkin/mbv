//! The Podcasts destination's list acts, resolved to the commands the
//! destination runs today (design D7 of `gui-component-architecture`, task
//! 3.4). The window sends a `GuiListAct` keyed by the list and the row's
//! stable identity, and this module maps it to the command the window's own
//! press, key, hover, and header paths send today, so no destination behaviour
//! moves into the window.
//!
//! An episode row is named by the opaque identity the shared entry-list
//! projection mints as the row key — the provider's `(library_item_id,
//! episode_id)` pair encoded in one place — so a press, a play, a queue, and a
//! menu address the episode that paint showed. A letter heading and a key a
//! repaint no longer carries name no episode, so every row act on them runs
//! nothing.
//!
//! The acts the window runs itself resolve to `None`: the list is flat, so it
//! carries no open control, no rename draft, and no tree control, and the
//! rows-in-view report belongs to LIST BASE (design D3). An episode is no
//! collection, so its row offers Play and Enqueue alone and a Shuffle act runs
//! nothing.
//!
//! The Hero's acts are [`resolve_hero`]'s (task 3.6). Podcasts paints no Hero
//! body band, so no body list act exists there.

use super::super::GuiLibraryCommand;
use super::super::list_layout::{GuiLayoutList, layout_command};
use crate::bridge::frame::hero::GuiHeroActionId;
use crate::bridge::frame::list::{GuiChoiceId, GuiChoiceKey, GuiRowActionId, GuiRowKey};
use crate::bridge::intent::{GuiHeroAct, GuiListAct, GuiListHeaderAct};
use crate::gui_core::GuiRowArtScope;
use crate::gui_core::{
    GuiCore, GuiEntryRow, GuiLibraryMenuRow, GuiPodcastsHero, GuiPodcastsProjection,
    GuiRowDestination, GuiRowVerb,
};
use mbv_ui_msg::QueueInsertAt;

use super::neutral::{COLLECTIONS_CHOICE_ID, HERO_ENQUEUE, HERO_PLAY};

/// The command a Podcasts list act runs today (design D7, task 3.4).
///
/// `None` while the act runs no core command: the act names no episode row (a
/// letter heading, or a key a repaint no longer holds), the row offers no such
/// control (Shuffle on an episode), the header carries no control the act names
/// (Expand all and Collapse all on a flat list), or the act names a choice id
/// the destination paints no dropdown for. Podcasts does not accept `Toggle`,
/// `Rename` at all. The rows-in-view report is LIST BASE's (design D3) — the base
/// reports the painted rows' neutral keys, and this module turns them into the
/// Podcasts scope's report, in the encoding the core's row-art fetch matches.
pub(in crate::gui_core::gui_library) fn resolve(
    core: &mut GuiCore,
    lib_idx: usize,
    act: &GuiListAct,
) -> Option<GuiLibraryCommand> {
    let projection = core.gui_podcasts_projection(lib_idx);
    match act {
        GuiListAct::Press(key) => press(lib_idx, &projection, key),
        GuiListAct::Activate(key) => activate(lib_idx, &projection, key),
        GuiListAct::Menu(key) => menu(&projection, key),
        GuiListAct::RowAction(key, action) => row_action(lib_idx, &projection, key, *action),
        GuiListAct::Header(act) => header(&projection, *act),
        GuiListAct::Layout(layout) => layout_command(GuiLayoutList::Podcasts(lib_idx), *layout),
        GuiListAct::Choose(id, key) => choose(&projection, id, key),
        GuiListAct::RowsInView(keys) => Some(rows_in_view(&projection, keys)),
        // The list is flat: no open parent paints, so the open-parent report
        // names none.
        // The list is flat, so it carries no open control, no rename draft, and
        // no reorder.
        GuiListAct::Toggle(..)
        | GuiListAct::Rename(..)
        | GuiListAct::Reorder(..)
        | GuiListAct::OpenRowsInView(_)
        // A cross-list drop resolves in `core_thread::intents`, ahead of a destination's resolver.
        | GuiListAct::Drop(..) => None,
    }
}

/// The rows in view the list paints (design D3): the Podcasts scope's report,
/// with each painted episode's own id — the opaque identity the shared entry-list
/// projection mints as the row key, which the row-art fetch matches. A letter
/// heading, and an episode a repaint no longer carries, name no row, so they
/// carry no fetch.
fn rows_in_view(list: &GuiPodcastsProjection, keys: &[GuiRowKey]) -> GuiLibraryCommand {
    let ids = keys
        .iter()
        .filter_map(|key| item_row(list, key))
        .map(|row| row.id.clone())
        .collect();
    GuiLibraryCommand::RowsInView {
        scope: GuiRowArtScope::Podcasts,
        ids,
    }
}

/// A press selects the episode (design D12): the Hero shows the picked
/// episode.
/// The row act the destination's own paths send (design D12): `id` is the
/// row's stable Service identity.
fn row_act(lib_idx: usize, verb: GuiRowVerb, id: String) -> GuiLibraryCommand {
    GuiLibraryCommand::Row {
        dest: GuiRowDestination::Podcasts { lib_idx },
        verb,
        id,
    }
}

fn press(
    lib_idx: usize,
    list: &GuiPodcastsProjection,
    key: &GuiRowKey,
) -> Option<GuiLibraryCommand> {
    item_row(list, key).map(|row| row_act(lib_idx, GuiRowVerb::Select, row.id.clone()))
}

/// A double-click plays the episode (design D12): the Owner replaces the queue
/// under the Audiobookshelf admission rule.
fn activate(
    lib_idx: usize,
    list: &GuiPodcastsProjection,
    key: &GuiRowKey,
) -> Option<GuiLibraryCommand> {
    item_row(list, key).map(|row| row_act(lib_idx, GuiRowVerb::Play, row.id.clone()))
}

/// The context menu's press names the row's item (design D8, D15): the core
/// builds the row's entries, and the window keeps the position it paints the
/// menu at.
fn menu(list: &GuiPodcastsProjection, key: &GuiRowKey) -> Option<GuiLibraryCommand> {
    item_row(list, key).map(|row| GuiLibraryCommand::RowMenu {
        row: GuiLibraryMenuRow::Audiobookshelf(row.id.clone()),
    })
}

/// A hover control's press (gui-row-hover-actions design D3, D4): Play and
/// Enqueue run the commands the row's keys run. An episode is no collection, so
/// its hover offers no Shuffle and the act runs nothing.
fn row_action(
    lib_idx: usize,
    list: &GuiPodcastsProjection,
    key: &GuiRowKey,
    action: GuiRowActionId,
) -> Option<GuiLibraryCommand> {
    let row = item_row(list, key)?;
    match action {
        GuiRowActionId::Play => Some(row_act(lib_idx, GuiRowVerb::Play, row.id.clone())),
        GuiRowActionId::Enqueue => Some(row_act(
            lib_idx,
            GuiRowVerb::Queue(QueueInsertAt::Tail),
            row.id.clone(),
        )),
        GuiRowActionId::Shuffle | GuiRowActionId::Delete => None,
    }
}

/// The header's presses (design D7): Sort sets the episode list's sort through
/// the target its control carries, and Refresh reloads the library in place —
/// the flat list names no album id. Expand all and Collapse all change only the
/// window's open nodes, which a flat list does not have.
fn header(list: &GuiPodcastsProjection, act: GuiListHeaderAct) -> Option<GuiLibraryCommand> {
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
        GuiListHeaderAct::ExpandAll | GuiListHeaderAct::CollapseAll => None,
    }
}

/// A header dropdown's press (design D7): the show selector's All row selects
/// All and every other row toggles its show. A choice id the destination paints
/// no dropdown for runs nothing.
fn choose(
    list: &GuiPodcastsProjection,
    id: &GuiChoiceId,
    key: &GuiChoiceKey,
) -> Option<GuiLibraryCommand> {
    (id.as_str() == COLLECTIONS_CHOICE_ID).then(|| list.collections.pressed(key.as_str()))
}

/// The episode row a key names in the carried list (design D6): the key is the
/// episode's opaque identity, which the shared entry-list projection mints as
/// the row key. A letter heading and an episode a repaint no longer carries
/// name no row.
fn item_row<'a>(list: &'a GuiPodcastsProjection, key: &GuiRowKey) -> Option<&'a GuiEntryRow> {
    list.rows.iter().find(|row| row.id == key.as_str())
}

/// The command a Podcasts Hero act runs today (design D7, task 3.6).
///
/// `None` while the act runs no core command: the action names no control the
/// Hero paints, the carried detail holds no Hero or no selected episode (the
/// Hero's controls paint only while both do), the act is the favourite toggle,
/// which the episode Hero paints no heart for, or the act is a body act, which
/// this Hero — a Hero with no body band — never sends.
pub(in crate::gui_core::gui_library) fn resolve_hero(
    core: &mut GuiCore,
    lib_idx: usize,
    act: &GuiHeroAct,
) -> Option<GuiLibraryCommand> {
    let projection = core.gui_podcasts_projection(lib_idx);
    let hero = projection.hero.as_ref();
    match act {
        GuiHeroAct::Action(id) => hero_action(lib_idx, &projection, hero, id),
        // The episode Hero is already at the episode's place, so its title is
        // no link; it paints no favourite heart and no body band, so neither
        // of those acts reaches a control.
        GuiHeroAct::Title
        | GuiHeroAct::MenuEntry(_)
        | GuiHeroAct::SetFavourite(_)
        | GuiHeroAct::Body(_) => None,
    }
}

/// The Hero's action row (design D12): Play and Enqueue name the picked
/// episode's own stable id.
fn hero_action(
    lib_idx: usize,
    list: &GuiPodcastsProjection,
    hero: Option<&GuiPodcastsHero>,
    id: &GuiHeroActionId,
) -> Option<GuiLibraryCommand> {
    let item_id = selected_row(list, hero)?;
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

/// The selected episode the Hero's controls name: the episode the frame
/// painted, only while the frame also carries a Hero.
fn selected_row(list: &GuiPodcastsProjection, hero: Option<&GuiPodcastsHero>) -> Option<String> {
    hero?;
    list.selected.clone()
}
