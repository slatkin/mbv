//! The Library Search results' list acts, resolved to the commands the results
//! run today (design D7 of `gui-component-architecture`, task 3.6; change
//! `expand-global-search-services` design D2). The window sends a `GuiListAct`
//! keyed by the list and the row's stable identity, and this module maps it to
//! the `GuiLibraryCommand` the window's own press path sends today, so no Search
//! behaviour moves into the window.
//!
//! A result row is named by its hit's own Service-qualified key, so a press and
//! a double-click address the hit that paint showed. The activate command
//! carries that one key — the hit's whole identity — and the core's store holds
//! the target it lands on, so this module reads the act's key and looks it up in
//! the store the frame was projected from, and nothing else.
//!
//! A plain press activates: the results keep no pick and no cursor of their
//! own, so today's single click on a result opens it, exactly as Enter on the
//! highlight does. The double-click resolves to that same command. A right
//! press activates nothing — a press must never do a left press's work — and
//! opens the hit's own row menu, which the core builds from the identity the
//! hit carries, so a result offers the entries its item paints in its library
//! list. A key the frame no longer holds (a stale frame's row, a Service Group
//! heading, or a spacer) names no hit, so it runs nothing.
//!
//! The results paint no hover control, no open control, no rename draft, no
//! header control, and no dropdown, so those acts run nothing, and the
//! rows-in-view report belongs to LIST BASE (design D3).

use super::super::GuiLibraryCommand;
use super::super::GuiLibraryMenuRow;
use super::GuiSearchStore;
use crate::bridge::frame::list::GuiRowKey;
use crate::bridge::intent::{GuiListAct, GuiPressMode};

/// The command a Search list act runs today (design D7, task 3.6).
///
/// `None` while the act runs no core command: the act names no result row (a
/// key a repaint no longer holds, a Group heading's, or a spacer's), the press
/// is a right press, or the results carry no control the act names (every act
/// but the press, the double-click, and the row menu).
pub(super) fn resolve(
    store: &GuiSearchStore,
    press: GuiPressMode,
    act: &GuiListAct,
) -> Option<GuiLibraryCommand> {
    match act {
        // A right press activates nothing: the row's own `Menu` act that
        // follows it opens the hit's row menu, and the results keep no pick to
        // make.
        GuiListAct::Press(_) if press == GuiPressMode::Context => None,
        GuiListAct::Press(key) | GuiListAct::Activate(key) => activate(store, key),
        GuiListAct::Menu(key) => row_menu(store, key),
        // The results paint no open control, no hover control, no rename
        // draft, no header control, no dropdown, and no List layout, their
        // rows never reorder, and the rows-in-view report belongs to LIST BASE
        // (design D3).
        // The multi-selection resolves in `core_thread::intents`, ahead of
        // every destination's resolver.
        GuiListAct::SetMarks(..)
        | GuiListAct::Toggle(..)
        | GuiListAct::RowAction(..)
        | GuiListAct::Rename(..)
        | GuiListAct::Header(_)
        | GuiListAct::Layout(_)
        | GuiListAct::Search(_)
        | GuiListAct::Choose(..)
        | GuiListAct::Reorder(..)
        | GuiListAct::RowsInView(_)
        | GuiListAct::OpenCollection(..)
        | GuiListAct::OpenRowsInView(_)
        // The results are no source of a cross-list drop.
        | GuiListAct::Drop(..) => None,
    }
}

/// The hit's activate (design D2): the key the row painted, so the core opens
/// the target that paint showed.
fn activate(store: &GuiSearchStore, key: &GuiRowKey) -> Option<GuiLibraryCommand> {
    store
        .scoped_hit_by_key(key.as_str())
        .map(|_| GuiLibraryCommand::SearchActivate {
            key: key.as_str().to_owned(),
        })
}

/// The hit's row menu: the row-menu command naming the hit's own key, so the
/// core builds the entries its item paints in its library list, at the row
/// context menu's own anchor.
fn row_menu(store: &GuiSearchStore, key: &GuiRowKey) -> Option<GuiLibraryCommand> {
    store.scoped_hit_by_key(key.as_str())?;
    Some(GuiLibraryCommand::row_menu(GuiLibraryMenuRow::Search(
        key.as_str().to_owned(),
    )))
}
