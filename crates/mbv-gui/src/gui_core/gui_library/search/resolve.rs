//! The Library Search results' list acts, resolved to the commands the results
//! run today (design D7 of `gui-component-architecture`, task 3.6). The window
//! sends a `GuiListAct` keyed by the list and the row's stable identity, and
//! this module maps it to the `GuiLibraryCommand` the window's own press path
//! sends today, so no Search behaviour moves into the window.
//!
//! A result row is named by its stable Emby id, so a press and a double-click
//! address the row that paint showed. The activate command carries the id and
//! the item type together — the row's stable Service identity, which the
//! neutral frame leaves out because the core's store holds it beside the id —
//! so this module reads the type from the frame the window painted, the frame
//! that still carries it.
//!
//! A press activates: the results keep no pick and no cursor of their own, so
//! today's single click on a result opens it, exactly as Enter on the highlight
//! does. Both acts resolve to that one command, and a key the frame no longer
//! holds names no row, so it runs nothing.
//!
//! The results paint no hover control, no row menu, no open control, no rename
//! draft, no header control, and no dropdown, so those acts run nothing, and
//! the rows-in-view report belongs to LIST BASE (design D3).

use super::super::GuiLibraryCommand;
use crate::bridge::frame::list::GuiRowKey;
use crate::bridge::intent::GuiListAct;

use crate::gui_core::{GuiSearchProjection, GuiSearchRow};

/// The command a Search list act runs today (design D7, task 3.6).
///
/// `None` while the act runs no core command: the act names no result row (a
/// key a repaint no longer holds), or the results carry no control the act
/// names (every act but the press and the double-click).
pub(super) fn resolve(frame: &GuiSearchProjection, act: &GuiListAct) -> Option<GuiLibraryCommand> {
    match act {
        GuiListAct::Press(key) | GuiListAct::Activate(key) => activate(frame, key),
        // The results paint no open control, no row menu, no hover control, no
        // rename draft, no header control, no dropdown, and no List layout,
        // their rows never reorder, and the rows-in-view report belongs to LIST
        // BASE (design D3).
        // The multi-selection resolves in `core_thread::intents`, ahead of every
        // destination's resolver.
        GuiListAct::SetMarks(..)
        | GuiListAct::Toggle(..)
        | GuiListAct::Menu(..)
        | GuiListAct::RowAction(..)
        | GuiListAct::Rename(..)
        | GuiListAct::Header(_)
        | GuiListAct::Layout(_)
        | GuiListAct::Choose(..)
        | GuiListAct::Reorder(..)
        | GuiListAct::RowsInView(_)
        | GuiListAct::OpenCollection(..)
        | GuiListAct::OpenRowsInView(_)
        | GuiListAct::RowChoice(..)
        // The results are no source of a cross-list drop.
        | GuiListAct::Drop(..) => None,
    }
}

/// The result's activate (design D12, row 12.1): the id and item type the row
/// painted, so the core opens the item that paint showed.
fn activate(frame: &GuiSearchProjection, key: &GuiRowKey) -> Option<GuiLibraryCommand> {
    result_row(frame, key).map(|row| GuiLibraryCommand::SearchActivate {
        id: row.id.clone(),
        item_type: row.item_type.clone(),
    })
}

/// The result row a key names in the carried frame: the key is the row's stable
/// Emby id, which the projection mints as the row key. A row a repaint no
/// longer carries names no row.
fn result_row<'a>(frame: &'a GuiSearchProjection, key: &GuiRowKey) -> Option<&'a GuiSearchRow> {
    frame.rows.iter().find(|row| row.id == key.as_str())
}
