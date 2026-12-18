//! LIST BASE's hover-actions slot (design D3, D7): the shared `RowHoverActions`
//! part, driven by the row frame's action list.
//!
//! The slot maps each neutral [`GuiRowActionId`] the row offers to a press that
//! sends the same [`GuiListAct::RowAction`] to the core, and the row's toggle to
//! a [`GuiListAct::Toggle`] with the state the window wants next. A press stops
//! at the control (the shared part owns that), so it never reaches the row's
//! pick or its double-click. The caller names the look the controls paint in,
//! so a level that paints a row of its own shape — the summary panel's card —
//! builds them from here too.
//!
//! No projection offers [`GuiRowActionId::Delete`] today — a Playlists playlist's
//! Delete lives in its row menu — so the slot paints no control for it. When a
//! destination offers it as a hover action, the shared part takes its control.

use dioxus_native::prelude::*;

use crate::bridge::frame::list::{GuiRowActionId, GuiRowActionsFrame, GuiRowKey, GuiRowRole};
use crate::bridge::intent::GuiListAct;
use crate::window::components::list::row::role_offers_actions;
use crate::window::components::list::sink::RowSender;
use crate::window::components::row_hover_actions::{HoverActionsLook, RowHoverActions};

/// The row's hover controls, `None` while the row offers none. A collection row
/// offers its own toggle alone (design D5): no other control paints for it. A
/// level that paints a row of its own shape — the summary panel's card — paints
/// the same controls from here, at the look it names.
pub(in crate::window::components::list) fn hover_actions(
    actions: &GuiRowActionsFrame,
    role: GuiRowRole,
    key: &GuiRowKey,
    open: bool,
    row_name: &str,
    sender: &RowSender,
    look: HoverActionsLook,
) -> Option<Element> {
    let offers = |id: GuiRowActionId| role_offers_actions(role) && actions.actions.contains(&id);
    let on_play = offers(GuiRowActionId::Play).then(|| action(sender, key, GuiRowActionId::Play));
    let on_queue =
        offers(GuiRowActionId::Enqueue).then(|| action(sender, key, GuiRowActionId::Enqueue));
    let on_shuffle =
        offers(GuiRowActionId::Shuffle).then(|| action(sender, key, GuiRowActionId::Shuffle));
    let on_toggle = actions.toggle.then(|| toggle(sender, key, open));
    if on_play.is_none() && on_queue.is_none() && on_shuffle.is_none() && on_toggle.is_none() {
        return None;
    }
    Some(rsx! {
        RowHoverActions {
            on_play,
            on_queue,
            on_shuffle,
            on_toggle,
            open,
            row_name: Some(row_name.to_owned()),
            look,
        }
    })
}

/// One hover control's press: it sends the row action the control names.
fn action(sender: &RowSender, key: &GuiRowKey, id: GuiRowActionId) -> Callback<()> {
    let sender = sender.clone();
    let key = key.clone();
    Callback::new(move |()| sender.send(GuiListAct::RowAction(key.clone(), id)))
}

/// The row's toggle control: it opens or closes the row's node, so it sends the
/// state the window wants next.
fn toggle(sender: &RowSender, key: &GuiRowKey, open: bool) -> Callback<()> {
    let sender = sender.clone();
    let key = key.clone();
    Callback::new(move |()| sender.send(GuiListAct::Toggle(key.clone(), !open)))
}
