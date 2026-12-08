//! The neutral intents' resolution in the core (design D7 of
//! `gui-component-architecture`, task 3.7): one `GuiListIntent` or
//! `GuiHeroIntent` arrives keyed by the list the window painted, and the core's
//! projection modules resolve it — so the command it applies is exactly the one
//! the window's own press path sent before, and no destination behaviour lives
//! in the window.
//!
//! The window's act names a list instance and never a destination. The core
//! finds the owner by that identity: the Queue, the shown Library list, the
//! Hero's body list, the Search results, or the Playlists tree. An act that
//! names no shown list — a repaint that landed between the paint and the press
//! — runs nothing.
//!
//! The Queue is the one list whose surface state lives in the core thread
//! rather than in a projection (design D11): its rows, cursor, marks, and
//! viewport belong to the Queue Surface state, so its acts resolve against that
//! state to the `Msg`s the Queue's pointer path sends today.
//!
//! A Hero act names the list the Hero paints: the destination's own list, or
//! its body list when it paints one. An act that names neither runs nothing, and
//! a Hero act never belongs to the Search results or the Playlists tree, whose
//! bands are no HERO BASE frame.
//!
//! A resolver of the core is exhaustive over its act type, so the core hides no
//! act behind a wildcard. An act that resolves to nothing is the window's own
//! half of the gesture — a pick, an open node, a menu position (design D11) — or
//! a row a repaint no longer carries.

use mbv_surfaces::media_list::{MediaListOperation, RowIntent};
use mbv_surfaces::queue::{QueueRowInsertionSide, QueueSurface};
use mbv_ui_model::context_menu::ContextMenuTargets;
use mbv_ui_msg::{Msg, QueueRequest, ShellRequest};

use crate::bridge::frame::hero::GuiHeroBodyFrame;
use crate::bridge::frame::library::GuiLibrarySection;
use crate::bridge::frame::list::{GuiListId, GuiRowActionId, GuiRowKey};
use crate::bridge::frame::queue::{queue_list_id, queue_row_slot};
use crate::bridge::intent::{GuiHeroIntent, GuiListAct, GuiListIntent, GuiPressMode, GuiRowAnchor};
use crate::gui_core::{GuiCore, GuiLibraryCommand};
use crate::sections::PaintedFrames;

/// The command a neutral list act runs (design D7): the Library's, the
/// Playlists screen's, or the Queue's, in the core's own command types, so the
/// thread applies it through the path the window's command took before.
pub(super) enum ResolvedCommand {
    /// A command the Library panel applies.
    Library(GuiLibraryCommand),
    /// A command the Playlists screen applies.
    Playlists(crate::gui_core::GuiPlaylistsCommand),
    /// The message the Queue's pointer path sends, for the core to dispatch
    /// through the one GUI surface path.
    Queue(Msg),
}

/// The command one list intent runs, or `None` while it runs no core command
/// (design D7).
pub(super) fn resolve_list(
    core: &mut GuiCore,
    queue: &mut QueueSurface,
    painted: PaintedFrames<'_>,
    intent: &GuiListIntent,
) -> Option<ResolvedCommand> {
    if intent.list == queue_list_id() {
        return resolve_queue(queue, &intent.act, intent.press).map(ResolvedCommand::Queue);
    }
    if core.gui_playlists_is_open() && intent.list == GuiCore::gui_playlists_list_id() {
        return core
            .resolve_playlists_list(&intent.act)
            .map(ResolvedCommand::Playlists);
    }
    if intent.list == GuiCore::gui_search_list_id() {
        return core
            .resolve_search_list(&intent.act)
            .map(ResolvedCommand::Library);
    }
    if painted.library?.list.id != intent.list {
        return None;
    }
    core.resolve_library_list(&intent.act)
        .map(ResolvedCommand::Library)
}

/// The message one Queue list act sends today, or `None` while it sends none
/// (design D7, D11): the same `Msg`s the Queue's pointer path emits, so a
/// window act and a core pointer gesture run one path.
///
/// The window owns the Queue's viewport (design D11), so its `RowsInView`
/// report names the rows the core keeps loaded and its page keys and wheel's
/// follow rule act on. The page stride is the visible rows, which the layout
/// report's whole rows already give (`CoreThread::apply_layout`): the report's
/// row set carries `ROWS_IN_VIEW_OVERSCAN` rows either side of the window, so
/// it never sets the viewport height.
fn resolve_queue(queue: &mut QueueSurface, act: &GuiListAct, press: GuiPressMode) -> Option<Msg> {
    match act {
        GuiListAct::Press(key) => queue_row_click(queue, key, press),
        // A double click and the row's hover Play control run one activation
        // path, so the row's Play action resolves as the activation does.
        GuiListAct::Activate(key) | GuiListAct::RowAction(key, GuiRowActionId::Play) => {
            queue_row_activate(queue, key)
        }
        GuiListAct::Menu(key) => queue_row_menu(queue, key),
        GuiListAct::Reorder(keys, anchor) => queue_reorder(queue, keys, anchor),
        // A queue row's hover offers Play alone, so every other row action
        // names no control it paints. The open control, the rename draft, the
        // header controls, the dropdowns, and the List layout switch are the
        // window's own state or no control the Queue paints (design D11), its
        // rows are no tree, and a `RowsInView` report names the rows the window
        // keeps loaded with no height of its own.
        GuiListAct::RowsInView(_)
        | GuiListAct::RowAction(
            _,
            GuiRowActionId::Enqueue | GuiRowActionId::Shuffle | GuiRowActionId::Delete,
        )
        | GuiListAct::Toggle(..)
        | GuiListAct::Rename(..)
        | GuiListAct::Header(..)
        | GuiListAct::Layout(..)
        | GuiListAct::Choose(..)
        | GuiListAct::OpenRowsInView(..)
        // The Queue is no source of a cross-list drop.
        | GuiListAct::Drop(..) => None,
    }
}

/// A press on a queue row: it applies the selection the click requested — the
/// same mapping the TUI's row press makes — and sends the TUI single click's
/// App-side effects. A key the queue no longer holds names no row, so the
/// press runs nothing.
fn queue_row_click(queue: &mut QueueSurface, key: &GuiRowKey, press: GuiPressMode) -> Option<Msg> {
    let target = queue_row_slot(key)?;
    queue.item_index_of(target)?;
    let operation = match press {
        GuiPressMode::Plain => MediaListOperation::Select(target),
        GuiPressMode::Toggle => MediaListOperation::Toggle(target),
        GuiPressMode::Range => MediaListOperation::Range(target),
    };
    queue.delegate_operation_with_viewport_len(operation, queue.viewport_height());
    Some(Msg::Shell(Box::new(ShellRequest::QueueRowClick {
        slot_id: queue.selected_target().copied(),
    })))
}

/// A double click, or the row's hover Play control, on a queue row: it picks
/// the row and sends the activation request.
fn queue_row_activate(queue: &mut QueueSurface, key: &GuiRowKey) -> Option<Msg> {
    let target = queue_row_slot(key)?;
    queue.item_index_of(target)?;
    queue.delegate_operation_with_viewport_len(
        MediaListOperation::Select(target),
        queue.viewport_height(),
    );
    Some(Msg::Shell(Box::new(ShellRequest::QueueRowActivate {
        slot_id: queue.selected_target().copied(),
    })))
}

/// A right press on a queue row: it opens the row's context menu over the
/// rows the surface's own context operation names.
fn queue_row_menu(queue: &mut QueueSurface, key: &GuiRowKey) -> Option<Msg> {
    let target = queue_row_slot(key)?;
    queue.item_index_of(target)?;
    let outcome = queue.delegate_operation_with_viewport_len(
        MediaListOperation::Context(target),
        queue.viewport_height(),
    );
    let targets = match outcome.external_intent {
        Some(RowIntent::Context(target)) => vec![target],
        Some(RowIntent::ContextSelection(targets)) => targets,
        // No context intent (or an activation): the menu opens over the pressed row.
        Some(RowIntent::Activate(_)) | None => vec![target],
    };
    Some(Msg::Shell(Box::new(ShellRequest::RowContextMenu(
        ContextMenuTargets::Queue(targets),
    ))))
}

/// A drop that reorders the queue: one move request when the drop changes the
/// slot's place, and none when it lands the slot where it started or the rows
/// no longer hold the dragged slot or its anchor. The drop's final index is
/// the Surface state's own resolution of the insertion side, so the request
/// and a pointer drag's release cannot disagree.
///
/// The move is a single row's until task 5.3 turns a several-row move and the
/// `End` anchor into one slot-run move; the Queue has no group to land on, so
/// an `Onto` anchor resolves to nothing here.
fn queue_reorder(
    queue: &mut QueueSurface,
    keys: &[GuiRowKey],
    anchor: &GuiRowAnchor,
) -> Option<Msg> {
    let [key] = keys else {
        return None;
    };
    let slot_id = queue_row_slot(key)?;
    let (anchor_slot, side) = match anchor {
        GuiRowAnchor::Before(anchor) => (queue_row_slot(anchor)?, QueueRowInsertionSide::Before),
        GuiRowAnchor::After(anchor) => (queue_row_slot(anchor)?, QueueRowInsertionSide::After),
        GuiRowAnchor::Onto(..) | GuiRowAnchor::End => return None,
    };
    if !queue.begin_row_drag(slot_id) {
        return None;
    }
    queue.preview_row_drag_drop(anchor_slot, side);
    let drag = queue.take_row_drag()?;
    if drag.drop_index == drag.from_index {
        return None;
    }
    Some(Msg::Queue(QueueRequest::MoveToIndex {
        link: queue.link(),
        slot_id: drag.slot_id,
        to_index: drag.drop_index,
    }))
}

/// The command one Hero intent runs, or `None` while it runs no core command
/// (design D7).
pub(super) fn resolve_hero(
    core: &mut GuiCore,
    painted: PaintedFrames<'_>,
    intent: &GuiHeroIntent,
) -> Option<GuiLibraryCommand> {
    let section = painted.library?;
    if !paints_hero_list(section, &intent.list) {
        return None;
    }
    core.resolve_library_hero(&intent.act)
}

/// Whether the Hero intent names a list the shown Hero paints (design D7): the
/// destination's own list, or its body list when it paints one.
fn paints_hero_list(section: &GuiLibrarySection, list: &GuiListId) -> bool {
    if section.list.id == *list {
        return true;
    }
    match section.hero.as_ref().map(|hero| &hero.body) {
        Some(GuiHeroBodyFrame::Workspace(body)) => body.id == *list,
        Some(GuiHeroBodyFrame::None) | None => false,
    }
}

#[cfg(test)]
mod tests;
