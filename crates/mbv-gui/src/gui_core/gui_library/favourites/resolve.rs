//! The Favourites view's list acts, resolved to the commands the view runs
//! today (design D7 of `gui-component-architecture`, task 3.3). The window
//! sends a `GuiListAct` keyed by the list and the row's stable identity, and
//! this module maps it to the command the window's own press, key, hover, and
//! header paths send today, so no destination behaviour moves into the window.
//!
//! The list is one list for the Shows, Music, and plain Emby destinations that
//! paint it, so its rows are the plain library's own row frame and every row
//! act resolves the same way for all three. The site decides only what the
//! header's view dropdown offers: the destination whose choices the dropdown
//! paints. A row a repaint no longer carries names no row, so every row act on
//! it runs nothing.
//!
//! The acts the window runs itself resolve to `None`: the list is flat, so it
//! carries no open control, no rename draft, no collection selector, and no
//! sort control. The rows-in-view report is LIST BASE's (design D3) — the base
//! reports the painted rows' neutral keys, and this module turns them into its
//! Emby destination's main-list report, in the encoding the core's row-art
//! fetch matches.
//!
//! The Hero's acts are [`resolve_hero`]'s (task 3.6): its Play and Enqueue run
//! the shared item commands over the list's own pick, its heart flips the item's
//! favourite, and it paints no body band.

use super::super::GuiLibraryCommand;
use super::super::list_layout::{GuiLayoutList, layout_command};
use crate::bridge::frame::hero::GuiHeroActionId;
use crate::bridge::frame::list::{GuiChoiceId, GuiChoiceKey, GuiRowActionId, GuiRowKey};
use crate::bridge::intent::{GuiHeroAct, GuiListAct, GuiListHeaderAct};
use crate::gui_core::GuiRowArtScope;
use crate::gui_core::{
    GuiDestinationKind, GuiEmbyRow, GuiEmbyRowKind, GuiFavouritesProjection, GuiLibraryMenuRow,
    GuiLibraryView,
};
use mbv_ui_msg::QueueInsertAt;

use super::super::emby_projection::neutral::{HERO_ENQUEUE, HERO_PLAY, VIEW_CHOICE_ID};

/// The Favourites list's own input to [`resolve`] (design D7, task 3.3): the
/// carried list and the site whose view dropdown its header paints.
#[derive(Debug)]
pub(in crate::gui_core::gui_library) struct GuiFavouritesListContext<'a> {
    /// The carried Favourites list.
    pub(in crate::gui_core::gui_library) list: &'a GuiFavouritesProjection,
    /// The library index the view command names.
    pub(in crate::gui_core::gui_library) lib_idx: usize,
    /// The destination whose view choices the dropdown offers (design D5).
    pub(in crate::gui_core::gui_library) destination: GuiDestinationKind,
}

/// The command a Favourites list act runs today (design D7, task 3.3).
///
/// `None` while the act runs no core command: the act names no item row (a key
/// a repaint no longer holds), the row offers no such control (Shuffle outside
/// a collection row), the list carries no control the act names (Sort and the
/// collection selector), or the view dropdown's
/// entry is not one the site's destination offers.
pub(in crate::gui_core::gui_library) fn resolve(
    context: &GuiFavouritesListContext<'_>,
    act: &GuiListAct,
) -> Option<GuiLibraryCommand> {
    match act {
        GuiListAct::Press(key) => press(context.list, key),
        GuiListAct::Activate(key) => activate(context.list, key),
        GuiListAct::Menu(key) => menu(context.list, key),
        GuiListAct::RowAction(key, action) => row_action(context.list, key, *action),
        GuiListAct::Header(act) => header(*act),
        GuiListAct::Layout(layout) => {
            layout_command(GuiLayoutList::Favourites(context.destination), *layout)
        }
        GuiListAct::Choose(id, key) => choose(context, id, key),
        GuiListAct::RowsInView(keys) => Some(rows_in_view(context.list, keys)),
        // The list is flat: no open parent paints, so the open-parent report
        // names none.
        // The list is flat, so it carries no open control, no rename draft, and
        // no reorder, and no open parent paints for the open-parent report to
        // name.
        // The multi-selection resolves in `core_thread::intents`, ahead of every
        // destination's resolver.
        GuiListAct::SetMarks(..)
        | GuiListAct::Toggle(..)
        | GuiListAct::Rename(..)
        | GuiListAct::Reorder(..)
        | GuiListAct::OpenCollection(..)
        | GuiListAct::OpenRowsInView(_)
        | GuiListAct::RowChoice(..)
        // A cross-list drop resolves in `core_thread::intents`, ahead of a destination's resolver.
        | GuiListAct::Drop(..) => None,
    }
}

/// The rows in view the list paints (design D3): the report of the Emby
/// destination's main-list scope, because the favourites view is that
/// destination's own list (change `library-summary-panel` design D5), with each
/// painted row's own id — the row's stable Service id, which the row-art fetch
/// matches and which is also the row key. The Emby scope resolves those ids
/// through the favourites store while the view paints favourites. A row a
/// repaint no longer holds names no item, so it carries no fetch.
fn rows_in_view(list: &GuiFavouritesProjection, keys: &[GuiRowKey]) -> GuiLibraryCommand {
    let ids = keys
        .iter()
        .filter_map(|key| item_row(list, key))
        .map(|row| row.id.clone())
        .collect();
    GuiLibraryCommand::RowsInView {
        scope: GuiRowArtScope::Emby,
        ids,
    }
}

/// A press picks the row for the Favourites Hero (design D6): the row's own
/// stable Service id through the shared detail command.
fn press(list: &GuiFavouritesProjection, key: &GuiRowKey) -> Option<GuiLibraryCommand> {
    item_row(list, key).map(|row| GuiLibraryCommand::ShowDetail {
        item_id: row.id.clone(),
    })
}

/// A double-click plays the row (design D6): the shared play command, which a
/// favourite music artist plays as its tracks.
fn activate(list: &GuiFavouritesProjection, key: &GuiRowKey) -> Option<GuiLibraryCommand> {
    item_row(list, key).map(|row| GuiLibraryCommand::Play {
        item_id: row.id.clone(),
    })
}

/// The context menu's press names the row's item (design D6, D8): the core
/// builds the row's entries, and the window keeps the position it paints the
/// menu at.
fn menu(list: &GuiFavouritesProjection, key: &GuiRowKey) -> Option<GuiLibraryCommand> {
    item_row(list, key).map(|row| GuiLibraryCommand::RowMenu {
        row: GuiLibraryMenuRow::Emby(row.id.clone()),
    })
}

/// A hover control's press (gui-row-hover-actions design D3, D4): Play and
/// Enqueue run the shared item commands the row's keys run, and Shuffle runs
/// the row's own menu entry — which only a `Collection` row's menu carries.
fn row_action(
    list: &GuiFavouritesProjection,
    key: &GuiRowKey,
    action: GuiRowActionId,
) -> Option<GuiLibraryCommand> {
    let row = item_row(list, key)?;
    match action {
        GuiRowActionId::Play => Some(GuiLibraryCommand::Play {
            item_id: row.id.clone(),
        }),
        GuiRowActionId::Enqueue => Some(GuiLibraryCommand::AddToQueue {
            item_id: row.id.clone(),
            at: QueueInsertAt::Tail,
        }),
        GuiRowActionId::Shuffle => {
            (row.kind == GuiEmbyRowKind::Collection).then(|| GuiLibraryCommand::Shuffle {
                row: GuiLibraryMenuRow::Emby(row.id.clone()),
            })
        }
        // The Favourites list offers no delete control on a row.
        GuiRowActionId::Delete => None,
    }
}

/// The header's presses (design D7): Refresh reloads the destination in place,
/// and the view paints no sort control.
fn header(act: GuiListHeaderAct) -> Option<GuiLibraryCommand> {
    match act {
        GuiListHeaderAct::Refresh => Some(GuiLibraryCommand::Refresh {
            album_ids: Vec::new(),
        }),
        GuiListHeaderAct::Sort(_) => None,
    }
}

/// A header dropdown's press (design D7; emby-favourites design D5): the view
/// dropdown selects one of the site destination's own views. The list paints
/// no collection selector, so a collections choice runs nothing, and so does a
/// choice id the list carries no control for.
fn choose(
    context: &GuiFavouritesListContext<'_>,
    id: &GuiChoiceId,
    key: &GuiChoiceKey,
) -> Option<GuiLibraryCommand> {
    if id.as_str() != VIEW_CHOICE_ID {
        return None;
    }
    let view = GuiLibraryView::from_key(key.as_str())?;
    GuiLibraryView::choices(context.destination)
        .contains(&view)
        .then_some(GuiLibraryCommand::LibrarySetView {
            lib_idx: context.lib_idx,
            view,
        })
}

/// The item row a key names in the carried list (design D6): the key is the
/// row's stable Service id, which the projection mints as the row key. A row a
/// repaint no longer carries names no row.
fn item_row<'a>(list: &'a GuiFavouritesProjection, key: &GuiRowKey) -> Option<&'a GuiEmbyRow> {
    list.rows.iter().find(|row| row.id == key.as_str())
}

/// The command a Favourites Hero act runs today (design D7, task 3.6).
///
/// `None` while the act runs no core command: the action names no control the
/// Hero paints, the carried list holds no Hero or no selected row (the Hero's
/// controls paint only while both do), the act is the favourite toggle and the
/// item supports no favourite, or the act is a body act, which the Favourites
/// Hero — a Hero with no body band — never sends.
pub(in crate::gui_core::gui_library) fn resolve_hero(
    list: &GuiFavouritesProjection,
    act: &GuiHeroAct,
) -> Option<GuiLibraryCommand> {
    match act {
        GuiHeroAct::Action(id) => hero_action(list, id),
        GuiHeroAct::SetFavourite(favourite) => set_favourite(list, *favourite),
        // The Favourites Hero paints no linked title, no More actions
        // control, and no body band, so none of those acts reaches a control.
        GuiHeroAct::Title | GuiHeroAct::MenuEntry(_) | GuiHeroAct::Body(_) => None,
    }
}

/// The Hero's action row (design D6): Play and Enqueue run the shared item
/// commands over the list's own pick, so the Hero and the row's paths resolve
/// one id the same way.
fn hero_action(list: &GuiFavouritesProjection, id: &GuiHeroActionId) -> Option<GuiLibraryCommand> {
    let item_id = selected_row(list)?;
    match id.as_str() {
        HERO_PLAY => Some(GuiLibraryCommand::Play { item_id }),
        HERO_ENQUEUE => Some(GuiLibraryCommand::AddToQueue {
            item_id,
            at: QueueInsertAt::Tail,
        }),
        _ => None,
    }
}

/// The selected row the Hero's controls name: the row the frame painted, only
/// while the frame also carries a Hero.
fn selected_row(list: &GuiFavouritesProjection) -> Option<String> {
    list.hero.as_ref()?;
    list.selected.clone()
}

/// The favourite heart (emby-favourites design D10): the write carries the state
/// the act names, and an item that supports no favourite paints no heart, so no
/// press sends one.
fn set_favourite(list: &GuiFavouritesProjection, favourite: bool) -> Option<GuiLibraryCommand> {
    let heart = list.hero.as_ref()?.heart.as_ref()?;
    Some(GuiLibraryCommand::SetFavourite {
        item_id: heart.item_id.clone(),
        favourite,
    })
}
