//! The Feeds destination's list acts, resolved to the commands the destination
//! runs today (design D7 of `gui-component-architecture`, task 3.4). The window
//! sends a `GuiListAct` keyed by the list and the row's stable identity, and
//! this module maps it to the command the window's own press, key, hover, and
//! header paths send today, so no destination behaviour moves into the window.
//!
//! An entry row is named by the opaque identity the shared entry-list
//! projection mints as the row key — the `(subscription url, guid)` pair
//! encoded in one place, because two subscriptions can publish the same `guid`
//! — so a press, a play, a queue, and a menu address the entry that paint
//! showed. A letter heading and a key a repaint no longer carries name no
//! entry, so every row act on them runs nothing.
//!
//! The acts the window runs itself resolve to `None`: the list is flat, so it
//! carries no open control, no rename draft, and no tree control. An entry is
//! no collection, so its row offers Play and Enqueue alone and a Shuffle act
//! runs nothing. The rows-in-view report resolves here (design D3): LIST BASE
//! reports the painted rows' neutral keys, and the core's row-art fetch matches
//! the destination's own entry identity, so this module translates them and
//! names the Feeds art scope, as the old list painter reported it.
//!
//! The Hero's acts are [`resolve_hero`]'s (task 3.6). The Hero's Entries body
//! list paints the same entry rows under the same keys, so its acts resolve
//! through these same functions — they arrive as Hero acts.

use super::super::GuiLibraryCommand;
use super::super::list_layout::{GuiLayoutList, layout_command};
use crate::bridge::frame::hero::GuiHeroActionId;
use crate::bridge::frame::list::{GuiChoiceId, GuiChoiceKey, GuiRowActionId, GuiRowKey};
use crate::bridge::intent::{GuiHeroAct, GuiListAct, GuiListHeaderAct, GuiPressMode};
use crate::gui_core::GuiRowArtScope;
use crate::gui_core::{
    GuiCore, GuiEntryRow, GuiFeedsProjection, GuiLibraryMenuRow, GuiRowDestination, GuiRowVerb,
};
use mbv_ui_msg::QueueInsertAt;

use super::neutral::{COLLECTIONS_CHOICE_ID, HERO_ENQUEUE, HERO_PLAY};

/// The command a Feeds list act runs today (design D7, task 3.4).
///
/// `None` while the act runs no core command: the act names no entry row (a
/// letter heading, or a key a repaint no longer holds), the row offers no such
/// control (Shuffle on an entry), or the act names a choice id the destination
/// paints no dropdown for. Feeds does not accept `Toggle` or `Rename` at all.
pub(in crate::gui_core::gui_library) fn resolve(
    core: &mut GuiCore,
    act: &GuiListAct,
) -> Option<GuiLibraryCommand> {
    let projection = core.gui_feeds_projection();
    match act {
        GuiListAct::Press(key) => press(&projection, key),
        GuiListAct::Activate(key) => activate(&projection, key),
        GuiListAct::Menu(key) => menu(&projection, key),
        GuiListAct::RowAction(key, action) => row_action(&projection, key, *action),
        GuiListAct::Header(act) => header(&projection, *act),
        GuiListAct::Layout(layout) => layout_command(GuiLayoutList::Feeds, *layout),
        GuiListAct::Choose(id, key) => choose(&projection, id, key),
        GuiListAct::RowsInView(keys) => Some(rows_in_view(&projection, keys)),
        // The list is flat: no open parent paints, so the open-parent report
        // names none.
        // The list is flat, so it carries no open control and no rename draft,
        // and its rows never reorder.
        // The multi-selection resolves in `core_thread::intents`, ahead of every
        // destination's resolver.
        GuiListAct::SetMarks(..)
        | GuiListAct::Search(_)
        | GuiListAct::Toggle(..)
        | GuiListAct::Rename(..)
        | GuiListAct::Reorder(..)
        | GuiListAct::OpenCollection(..)
        | GuiListAct::OpenRowsInView(_)
        // A cross-list drop resolves in `core_thread::intents`, ahead of a destination's resolver.
        | GuiListAct::Drop(..) => None,
    }
}

/// The rows in view the list paints (design D3): the Feeds scope's report, with
/// each painted entry's own identity — the encoding the row-art fetch matches,
/// which is also the row key. A letter heading, and an entry a repaint no longer
/// carries, name no row, so they carry no fetch.
fn rows_in_view(list: &GuiFeedsProjection, keys: &[GuiRowKey]) -> GuiLibraryCommand {
    let ids = keys
        .iter()
        .filter_map(|key| item_row(list, key))
        .map(|row| row.id.clone())
        .collect();
    GuiLibraryCommand::RowsInView {
        scope: GuiRowArtScope::Feeds,
        ids,
    }
}

/// The row act the destination's own paths send (design D12): `id` is the
/// entry's stable Service identity.
fn row_act(verb: GuiRowVerb, id: String) -> GuiLibraryCommand {
    GuiLibraryCommand::Row {
        dest: GuiRowDestination::Feeds,
        verb,
        id,
    }
}

/// A press selects the entry (design D12): the Hero shows the picked entry.
fn press(list: &GuiFeedsProjection, key: &GuiRowKey) -> Option<GuiLibraryCommand> {
    item_row(list, key).map(|row| row_act(GuiRowVerb::Select, row.id.clone()))
}

/// A double-click plays the entry (design D12): the queue is replaced, as the
/// TUI's feeds play replaces it.
fn activate(list: &GuiFeedsProjection, key: &GuiRowKey) -> Option<GuiLibraryCommand> {
    item_row(list, key).map(|row| row_act(GuiRowVerb::Play, row.id.clone()))
}

/// The context menu's press names the row's item (design D8, D15): the core
/// builds the row's entries, and the window keeps the position it paints the
/// menu at.
fn menu(list: &GuiFeedsProjection, key: &GuiRowKey) -> Option<GuiLibraryCommand> {
    item_row(list, key)
        .map(|row| GuiLibraryCommand::row_menu(GuiLibraryMenuRow::Feed(row.id.clone())))
}

/// A hover control's press (gui-row-hover-actions design D3, D4): Play and
/// Enqueue run the commands the row's keys run. An entry is no collection, so
/// its hover offers no Shuffle and the act runs nothing.
fn row_action(
    list: &GuiFeedsProjection,
    key: &GuiRowKey,
    action: GuiRowActionId,
) -> Option<GuiLibraryCommand> {
    let row = item_row(list, key)?;
    match action {
        GuiRowActionId::Play => Some(row_act(GuiRowVerb::Play, row.id.clone())),
        GuiRowActionId::Enqueue => Some(row_act(
            GuiRowVerb::Queue(QueueInsertAt::Tail),
            row.id.clone(),
        )),
        GuiRowActionId::Shuffle | GuiRowActionId::Delete => None,
    }
}

/// The header's presses (design D7): Sort sets the entry list's sort through the
/// target its control carries, and Refresh reloads the destination in place —
/// the flat list names no album id.
fn header(list: &GuiFeedsProjection, act: GuiListHeaderAct) -> Option<GuiLibraryCommand> {
    match act {
        GuiListHeaderAct::Sort(sort) => {
            list.list
                .sort
                .as_ref()
                .map(|frame| GuiLibraryCommand::ListSort {
                    target: frame.target,
                    sort,
                })
        }
        GuiListHeaderAct::Refresh => Some(GuiLibraryCommand::Refresh {
            album_ids: Vec::new(),
        }),
    }
}

/// A header dropdown's press (design D7): the subscription selector's All row
/// selects All and every other row toggles its subscription. A choice id the
/// destination paints no dropdown for runs nothing.
fn choose(
    list: &GuiFeedsProjection,
    id: &GuiChoiceId,
    key: &GuiChoiceKey,
) -> Option<GuiLibraryCommand> {
    (id.as_str() == COLLECTIONS_CHOICE_ID).then(|| list.list.collections.pressed(key.as_str()))
}

/// The entry row a key names in the carried list (design D6): the key is the
/// entry's opaque identity, which the shared entry-list projection mints as the
/// row key. A letter heading and an entry a repaint no longer carries name no
/// row.
fn item_row<'a>(list: &'a GuiFeedsProjection, key: &GuiRowKey) -> Option<&'a GuiEntryRow> {
    list.list.rows.iter().find(|row| row.id == key.as_str())
}

/// The command a Feeds Hero act runs today (design D7, task 3.6).
///
/// `None` while the act runs no core command: the action names no control the
/// Hero paints, the carried detail holds no Hero or no selected entry (the
/// Hero's controls paint only while both do), the body act names no entry of the
/// carried list, the body offers no such control, or the act is the favourite
/// toggle, which the entry Hero paints no heart for.
pub(in crate::gui_core::gui_library) fn resolve_hero(
    core: &mut GuiCore,
    act: &GuiHeroAct,
) -> Option<GuiLibraryCommand> {
    let projection = core.gui_feeds_projection();
    match act {
        GuiHeroAct::Action(id) => hero_action(&projection, id),
        // The entry Hero is already at the entry's place, so its title is no
        // link; it paints no More actions control and no favourite heart, so
        // neither press sends one.
        GuiHeroAct::Title | GuiHeroAct::MenuEntry(_) | GuiHeroAct::SetFavourite(_) => None,
        GuiHeroAct::Body(act, press) => body_act(&projection, *press, act),
    }
}

/// The Hero's action row (design D12, row 11.1): Play and Enqueue name the
/// picked entry's own stable id.
fn hero_action(list: &GuiFeedsProjection, id: &GuiHeroActionId) -> Option<GuiLibraryCommand> {
    let item_id = selected_row(list)?;
    match id.as_str() {
        HERO_PLAY => Some(row_act(GuiRowVerb::Play, item_id)),
        HERO_ENQUEUE => Some(row_act(GuiRowVerb::Queue(QueueInsertAt::Tail), item_id)),
        _ => None,
    }
}

/// The selected entry the Hero's controls name: the entry the frame painted,
/// only while the frame also carries a Hero.
fn selected_row(list: &GuiFeedsProjection) -> Option<String> {
    list.list.hero.as_ref()?;
    list.list.selected.clone()
}

/// The Hero's body acts (design D5): the body is the subscription's entry
/// Workspace, whose plain press selects the entry, whose play and queue run the
/// row's own commands, and whose right press opens the entry's row menu — the
/// menu the destination's own entry list opens for the same row. The body paints
/// no header control, and an entry is no collection, so it offers no Shuffle and
/// no Delete.
fn body_act(
    list: &GuiFeedsProjection,
    press: GuiPressMode,
    act: &GuiListAct,
) -> Option<GuiLibraryCommand> {
    match act {
        // A right press selects nothing: a press must never do a left press's
        // work, and the menu act that follows is the right press's own.
        GuiListAct::Press(_) if press == GuiPressMode::Context => None,
        GuiListAct::Press(key) => body_select(list, key),
        GuiListAct::Activate(key) => body_play(list, key),
        GuiListAct::Menu(key) => menu(list, key),
        GuiListAct::RowAction(key, action) => body_row_action(list, key, *action),
        // The body paints no header control, carries no open control, no
        // dropdown, no rename draft, and no List layout, and its rows-in-view
        // report belongs to LIST BASE.
        // The multi-selection resolves in `core_thread::intents`, ahead of every
        // destination's resolver.
        GuiListAct::SetMarks(..)
        | GuiListAct::Toggle(..)
        | GuiListAct::Rename(..)
        | GuiListAct::Header(_)
        | GuiListAct::Layout(_)
        | GuiListAct::Search(_)
        | GuiListAct::Choose(..)
        | GuiListAct::Reorder(..)
        | GuiListAct::RowsInView(_)
        | GuiListAct::OpenCollection(..)
        | GuiListAct::OpenRowsInView(_)
        // A cross-list drop resolves in `core_thread::intents`, ahead of a destination's resolver.
        | GuiListAct::Drop(..) => None,
    }
}

/// The body's press selects the entry the Hero shows, through the same command
/// the lettered list's press sends. A key the carried list no longer holds names
/// no entry.
fn body_select(list: &GuiFeedsProjection, key: &GuiRowKey) -> Option<GuiLibraryCommand> {
    item_row(list, key).map(|row| row_act(GuiRowVerb::Select, row.id.clone()))
}

/// The body's play: the entry's own command, which the Workspace row's play
/// gesture sends today.
fn body_play(list: &GuiFeedsProjection, key: &GuiRowKey) -> Option<GuiLibraryCommand> {
    item_row(list, key).map(|row| row_act(GuiRowVerb::Play, row.id.clone()))
}

/// The body's hover controls: Play plays the entry and Enqueue appends it, and
/// an entry is no collection, so it offers no Shuffle and no Delete.
fn body_row_action(
    list: &GuiFeedsProjection,
    key: &GuiRowKey,
    action: GuiRowActionId,
) -> Option<GuiLibraryCommand> {
    let row = item_row(list, key)?;
    match action {
        GuiRowActionId::Play => Some(row_act(GuiRowVerb::Play, row.id.clone())),
        GuiRowActionId::Enqueue => Some(row_act(
            GuiRowVerb::Queue(QueueInsertAt::Tail),
            row.id.clone(),
        )),
        GuiRowActionId::Shuffle | GuiRowActionId::Delete => None,
    }
}
