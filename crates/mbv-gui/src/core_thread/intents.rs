//! The neutral intents' resolution in the core (design D7 of
//! `gui-component-architecture`, task 3.7): one `GuiListIntent` or
//! `GuiHeroIntent` arrives keyed by the list the window painted, and the core's
//! projection modules resolve it — so the command it applies is exactly the one
//! the window's own press path sent before, and no destination behaviour lives
//! in the window.
//!
//! The window's act names a list instance and never a destination. The core
//! finds the owner by that identity: the Queue, the shown Library list, the
//! summary panel's own list, the Hero's body list, the Search results, or the
//! Playlists tree. An act that names no shown list — a repaint that landed
//! between the paint and the press — runs nothing.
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
//! A summary-panel act (design D1 of `library-summary-panel`) names no list at
//! all: the panel paints for the destination the window shows, so the core
//! writes that destination's own tab, mode, Hide played, and rolling window, and
//! an act that arrives with no painted panel runs nothing.
//!
//! A cross-list drop resolves here, ahead of any destination resolver (design
//! D11 of `gui-native-drag-and-drop`): the dropped row's own Enqueue act runs
//! through the resolver of the list the drop came from, and the command it
//! resolves is re-anchored at the Queue slot the drop painted. So a drop can do
//! nothing the row's Enqueue control cannot, and each destination keeps its one
//! Enqueue rule.
//!
//! A resolver of the core is exhaustive over its act type, so the core hides no
//! act behind a wildcard. An act that resolves to nothing is the window's own
//! half of the gesture — a pick, an open node, a menu position (design D11) — or
//! a row a repaint no longer carries.

use mbv_surfaces::media_list::{MediaListOperation, RowIntent};
use mbv_surfaces::queue::QueueSurface;
use mbv_ui_model::context_menu::ContextMenuTargets;
use mbv_ui_msg::{Msg, QueueInsertAt, QueueRequest, ShellRequest};

use crate::bridge::frame::library::GuiLibrarySection;
use crate::bridge::frame::list::{GuiListId, GuiRowActionId, GuiRowKey};
use crate::bridge::frame::queue::{queue_list_id, queue_row_slot};
use crate::bridge::intent::{
    GuiHeroAct, GuiHeroIntent, GuiListAct, GuiListDrop, GuiListIntent, GuiPressMode, GuiRowAnchor,
    GuiSummaryIntent,
};
use crate::gui_core::{GuiCore, GuiLibraryCommand, GuiRowArtScope};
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
    // Every other list's multi-selection: the marks the GUI core holds, keyed
    // by the list instance. A drag box and a modified press are the selection
    // itself, so the destination's own press runs nothing for them; a plain
    // press clears the set and the destination's press runs as it always has.
    if resolve_marks(core, painted, intent) {
        return None;
    }
    if core.gui_playlists_is_open() && intent.list == GuiCore::gui_playlists_list_id() {
        return core
            .resolve_playlists_list(&intent.act)
            .map(ResolvedCommand::Playlists);
    }
    if intent.list == GuiCore::gui_search_list_id() {
        return core
            .resolve_search_list(intent.press, &intent.act)
            .map(ResolvedCommand::Library);
    }
    let section = painted.library?;
    if !paints_list(section, &intent.list) {
        return None;
    }
    if let GuiListAct::Drop(key, drop) = &intent.act {
        return resolve_list_drop(core, key, drop);
    }
    // A menu act on a row the list's marks hold covers the whole selection
    // (spec `media-list-multi-select`, "Context menu acts on the whole
    // multi-selection"): the destination resolves every marked row, and the
    // entries act on all of them. A press outside the set cleared it already,
    // so it opens that row's own menu.
    if let GuiListAct::Menu(key) = &intent.act
        && let Some(targets) = core.gui_library_menu_selection(&intent.list, key)
    {
        return Some(ResolvedCommand::Library(GuiLibraryCommand::RowMenu {
            pressed: targets.pressed,
            rows: targets.rows,
        }));
    }
    if is_summary_list(section, &intent.list) {
        return resolve_summary_row(core, &intent.act);
    }
    core.resolve_library_list(&intent.act)
        .map(ResolvedCommand::Library)
}

/// Whether the painted Library section carries `list` (design D1 of
/// `library-summary-panel`): its main list, or the summary panel's own list,
/// whose item acts the destination resolves exactly as the main list's.
fn paints_list(section: &GuiLibrarySection, list: &GuiListId) -> bool {
    section.list.id == *list || is_summary_list(section, list)
}

/// Whether `list` is the summary panel's own list (design D1 of
/// `library-summary-panel`): the identity the painted section carries its panel
/// under, distinct from the main list's so the window's scroll, width, and drag
/// sources never collide.
fn is_summary_list(section: &GuiLibrarySection, list: &GuiListId) -> bool {
    section
        .summary
        .as_ref()
        .is_some_and(|summary| summary.id == *list)
}

/// One act on the summary panel's rows (design D1 of `library-summary-panel`):
/// the item acts run the destination's own resolver, whose branch-scoped keys
/// name no main-list row, the panel's in-view report names the panel's own art
/// scope (design D5), and the acts the panel paints no control for run nothing.
///
/// `resolve_list` has already resolved a drop ahead of this function, so the
/// `Drop` arm here is the one act a panel row cannot reach.
fn resolve_summary_row(core: &mut GuiCore, act: &GuiListAct) -> Option<ResolvedCommand> {
    match act {
        GuiListAct::Press(..)
        | GuiListAct::Activate(..)
        | GuiListAct::Menu(..)
        | GuiListAct::RowAction(..) => core.resolve_library_list(act).map(ResolvedCommand::Library),
        // The panel reports its rows as the ids it paints, under the scope of
        // its own surface: the set is stored beside the main list's, and one
        // `queue_in_view_row_fetches` pass merges the two, so the panel's rows
        // never overwrite or cancel the list's (design D5).
        GuiListAct::RowsInView(keys) => {
            Some(ResolvedCommand::Library(GuiLibraryCommand::RowsInView {
                scope: GuiRowArtScope::Summary,
                ids: keys.iter().map(|key| key.as_str().to_owned()).collect(),
            }))
        }
        // Every other act here names a control the panel paints none of: a
        // panel row is no tree parent, no collection, no drag box, and no
        // rename draft, its toolbar has no header control, dropdown, or List
        // layout switch, and its items paint no inline switch.
        GuiListAct::Toggle(..)
        | GuiListAct::OpenCollection(..)
        | GuiListAct::SetMarks(..)
        | GuiListAct::Rename(..)
        | GuiListAct::Reorder(..)
        | GuiListAct::Drop(..)
        | GuiListAct::Header(..)
        | GuiListAct::Choose(..)
        | GuiListAct::Layout(..)
        | GuiListAct::Search(_)
        | GuiListAct::OpenRowsInView(..) => None,
    }
}

/// Apply one summary-panel act (design D1 of `library-summary-panel`): the act
/// belongs to the panel the painted section carries, and only the destination
/// the window shows paints one, so an act that arrives with no painted panel
/// runs nothing. The destination resolves its own stable identity and writes
/// its own tab, mode, Hide played, and rolling window.
pub(super) fn resolve_summary(
    core: &mut GuiCore,
    painted: PaintedFrames<'_>,
    intent: &GuiSummaryIntent,
) {
    if painted
        .library
        .is_none_or(|section| section.summary.is_none())
    {
        return;
    }
    core.resolve_library_summary(&intent.act);
}
/// One list's multi-selection gesture (the Ctrl press, the Shift press, and the
/// drag box), returning whether the act was one. The act never runs a
/// destination's own press: a Ctrl press that opened the row would make
/// selecting it impossible.
///
/// The rows a range covers are the list's painted rows, which the ledger's
/// frames hold — a closed subtree's rows are no range. A list the core paints
/// no frame for keeps its own marks: the Snapcast screen's row set is the
/// window's (`SnapcastControls::marked`), and its acts resolve as they did.
fn resolve_marks(core: &mut GuiCore, painted: PaintedFrames<'_>, intent: &GuiListIntent) -> bool {
    let Some(order) = painted.order_of(&intent.list) else {
        return false;
    };
    match &intent.act {
        GuiListAct::SetMarks(keys) => {
            core.gui.list_marks.set(&intent.list, keys, &order);
            true
        }
        GuiListAct::Press(key) => match intent.press {
            GuiPressMode::Plain => {
                core.gui.list_marks.select(&intent.list, key);
                false
            }
            GuiPressMode::Toggle => {
                core.gui.list_marks.toggle(&intent.list, key, &order);
                true
            }
            GuiPressMode::Range => {
                core.gui.list_marks.extend_to(&intent.list, key, &order);
                true
            }
            // A right press picks the row and keeps a mark set that holds it,
            // so the menu act that follows covers the whole selection. The
            // destination's own press still runs, so the Hero follows the
            // pressed row.
            GuiPressMode::Context => {
                core.gui.list_marks.pick_for_context(&intent.list, key);
                false
            }
        },
        // Every other act is the destination's own: an activation, an open
        // control, a menu, a hover control, a rename, a reorder, a drop, a
        // header control, a dropdown choice, a layout switch, and the two
        // reports the window makes of what it paints touch no mark.
        GuiListAct::Activate(_)
        | GuiListAct::Toggle(..)
        | GuiListAct::OpenCollection(..)
        | GuiListAct::Menu(_)
        | GuiListAct::RowAction(..)
        | GuiListAct::Rename(..)
        | GuiListAct::Reorder(..)
        | GuiListAct::Drop(..)
        | GuiListAct::Header(..)
        | GuiListAct::Choose(..)
        | GuiListAct::Layout(..)
        | GuiListAct::Search(_)
        | GuiListAct::RowsInView(_)
        | GuiListAct::OpenRowsInView(_) => false,
    }
}

/// A Library list row's drop on the Queue (design D11): the row's own Enqueue
/// act, resolved by the same resolver its hover control reaches and re-anchored
/// at the slot the drop painted, so a drop does nothing the control would not.
fn resolve_list_drop(
    core: &mut GuiCore,
    key: &GuiRowKey,
    drop: &GuiListDrop,
) -> Option<ResolvedCommand> {
    let at = drop_insert_at(drop)?;
    core.resolve_library_list(&enqueue_row_act(key))?
        .queued_at(at)
        .map(ResolvedCommand::Library)
}

/// The act a drop re-points (design D11 step 3): the row's own Enqueue, the one
/// control every source row of a drop paints.
fn enqueue_row_act(key: &GuiRowKey) -> GuiListAct {
    GuiListAct::RowAction(key.clone(), GuiRowActionId::Enqueue)
}

/// The insertion point a drop names (design D11 steps 1 and 2): the Queue's
/// slot for the anchor row, the tail for the end of the Queue, and nothing for
/// another target list or an anchor the Queue is no row of. The Queue has no
/// group to land a row on, so `Onto` names no insertion point.
fn drop_insert_at(drop: &GuiListDrop) -> Option<QueueInsertAt> {
    if drop.target != queue_list_id() {
        return None;
    }
    match &drop.anchor {
        GuiRowAnchor::Before(key) => queue_row_slot(key).map(QueueInsertAt::Before),
        GuiRowAnchor::After(key) => queue_row_slot(key).map(QueueInsertAt::After),
        GuiRowAnchor::End => Some(QueueInsertAt::Tail),
        GuiRowAnchor::Onto(..) => None,
    }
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
        GuiListAct::SetMarks(keys) => Some(queue_row_box(queue, keys)),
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
        | GuiListAct::Search(_)
        | GuiListAct::Choose(..)
        | GuiListAct::OpenCollection(..)
        | GuiListAct::OpenRowsInView(..)
        // The Queue is no source of a cross-list drop.
        | GuiListAct::Drop(..) => None,
    }
}

/// The drag box's rows on the Queue: every row the box crossed is marked, and
/// the active row stays where it is, because a box picks rows and moves nothing
/// (the same rule the other lists' marks follow). The box is the whole
/// selection, so no mark it did not cross survives it — an empty box, a press on
/// the list's empty space, marks nothing. The keys name slots by their queue
/// position, so a row the queue no longer holds is no mark.
fn queue_row_box(queue: &mut QueueSurface, keys: &[GuiRowKey]) -> Msg {
    let slots: Vec<_> = keys.iter().filter_map(queue_row_slot).collect();
    queue.delegate_operation_with_viewport_len(
        MediaListOperation::SetMarks(slots),
        queue.viewport_height(),
    );
    Msg::Shell(Box::new(ShellRequest::QueueRowClick {
        slot_id: queue.selected_target().copied(),
    }))
}

/// A press on a queue row: it applies the selection the click requested — the
/// same mapping the TUI's row press makes — and sends the TUI single click's
/// App-side effects. A key the queue no longer holds names no row, so the
/// press runs nothing.
fn queue_row_click(queue: &mut QueueSurface, key: &GuiRowKey, press: GuiPressMode) -> Option<Msg> {
    let target = queue_row_slot(key)?;
    queue.item_index_of(target)?;
    // A right press keeps a mark set that holds the slot, so the menu act that
    // follows covers the whole selection; the plain, toggle, and range presses
    // are the clicks the row's modifiers ask for.
    let operation = match press {
        GuiPressMode::Plain => MediaListOperation::Select(target),
        GuiPressMode::Toggle => MediaListOperation::Toggle(target),
        GuiPressMode::Range => MediaListOperation::Range(target),
        GuiPressMode::Context => MediaListOperation::Context(target),
    };
    queue.delegate_operation_with_viewport_len(operation, queue.viewport_height());
    // The click names the pressed slot itself: a right press leaves the
    // surface's cursor where it was, and the App's cursor still follows the row
    // the press named.
    Some(Msg::Shell(Box::new(ShellRequest::QueueRowClick {
        slot_id: Some(target),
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

/// A drop that reorders the queue (design D13): one slot-run move of the rows
/// the queue still holds, in the order the drop carried them, to the anchor the
/// drop painted. A key the queue is no row of leaves the run, and a run the
/// queue holds none of sends nothing. The queue has no row to land after its
/// last one and no group to land a row on, so `End` and `Onto` name no move.
fn queue_reorder(queue: &QueueSurface, keys: &[GuiRowKey], anchor: &GuiRowAnchor) -> Option<Msg> {
    let at = match anchor {
        GuiRowAnchor::Before(anchor) => QueueInsertAt::Before(queue_row_slot(anchor)?),
        GuiRowAnchor::After(anchor) => QueueInsertAt::After(queue_row_slot(anchor)?),
        GuiRowAnchor::Onto(..) | GuiRowAnchor::End => return None,
    };
    let slot_ids = keys.iter().filter_map(queue_row_slot).collect::<Vec<_>>();
    if slot_ids.is_empty() {
        return None;
    }
    Some(Msg::Queue(QueueRequest::MoveSlots {
        link: queue.link(),
        slot_ids,
        at,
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
    if let GuiHeroAct::Body(GuiListAct::Drop(key, drop), _) = &intent.act {
        return resolve_hero_drop(core, key, drop);
    }
    core.resolve_library_hero(&intent.act)
}

/// A Hero body row's drop on the Queue (design D11): the body row's own
/// Enqueue act, resolved by the same resolver its hover control reaches and
/// re-anchored at the slot the drop painted.
fn resolve_hero_drop(
    core: &mut GuiCore,
    key: &GuiRowKey,
    drop: &GuiListDrop,
) -> Option<GuiLibraryCommand> {
    let at = drop_insert_at(drop)?;
    core.resolve_library_hero(&GuiHeroAct::Body(enqueue_row_act(key), GuiPressMode::Plain))?
        .queued_at(at)
}

/// Whether the Hero intent names a list the shown Hero paints (design D7): the
/// destination's own list, or its body list when it paints one.
fn paints_hero_list(section: &GuiLibrarySection, list: &GuiListId) -> bool {
    if section.list.id == *list {
        return true;
    }
    section
        .hero
        .as_ref()
        .and_then(|hero| hero.body.list())
        .is_some_and(|body| body.id == *list)
}

#[cfg(test)]
mod tests;
