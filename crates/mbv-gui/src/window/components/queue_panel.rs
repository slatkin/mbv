//! The Queue panel (`replace-tauri-with-blitz` task 5.5, the port of
//! `QueuePanel`): the canvas header (`QueueHeader`), the delineated fixed
//! 40 px rows of the QUEUE list level, and the canvas footer line, which is
//! `QueueFooter`'s. The rows are the level's now (`gui-component-architecture`
//! task 10.2): the panel mounts [`QueueView`] over the frame's whole row list,
//! and the level's viewport owns the native scroll, the virtual window, the
//! hover, the pointer markers, the play marks, and the drag's ghost and
//! insertion line. The panel measures the list box and reports the whole rows
//! it fits through its one region set (design D1 of
//! `gui-tech-debt-simplification`).
//!
//! The regions report in paint order: the header's controls resolve to their
//! `queueChooser`, `newQueue`, `closeQueue`, `renameQueue`, and `filter`
//! targets, and the footer band's playback target follows (the player block's
//! regions). The rows report none: the level's rows carry the pointer markers
//! and their own acts, so a row's press, double click, menu, and drag reach the
//! core as one [`GuiListIntent`]. The switcher always paints and so always
//! claims a pointer; the close and rename controls claim one only while they
//! act, so the panel marks them only then.
//!
//! The open row menu's entries (MENU's canvas look, presentation-only) report
//! their `rowMenuEntry` indices through this panel's region set's overlay 0, and
//! the open Queue chooser's entries (`QueueChooserMenu`, presentation-only)
//! report through overlay 1 — the same technique `TrackChips` uses for its
//! popover rows — so they land after every region the panel reports and win the
//! hit map where the menu or the dropdown paints over a row beneath it. Each
//! chooser entry names the identity the window painted: the local queue's own,
//! or the peer entry.
//!
//! The open Queue chooser's dropdown (task 8.3) is `QueueChooserMenu`'s: the
//! panel builds it from the overlay and mounts it in the header's switcher
//! anchor (the header carries no chooser facts). The footer totals are the
//! Queue footer line's (task 8.5).
//!
//! The rows' look is the redesign's (design D9 of `gui-queue-panel-redesign`,
//! design D3 of `gui-delineated-rows`), and it lives in the level
//! (`list/queue/`): the row states come through the queue column's `--ef-*`
//! tokens (design D1), so no theme slot or TUI palette value moves (U13). The
//! recessed box names the chrome's `queuePanel` resting fill —
//! `Surface::QueuePanel` — whose property the theme leaves undefined on purpose
//! (`window/theme.rs::write_chrome`), so the box paints no fill of its own and
//! the queue column's backdrop shows through, as it painted in the reference
//! build.

use dioxus_native::prelude::*;

use crate::bridge::frame::overlay::GuiOverlayFrame;
use crate::bridge::frame::queue::{GuiQueue, GuiQueueRow, queue_list_id};
use crate::bridge::intent::GuiListIntent;
use crate::bridge::layout::{ListId, QueueTargetId, RegionTarget};
use crate::window::channel::CoreLink;
use crate::window::components::list::QueueView;
use crate::window::components::popup::PopupPlacement;
use crate::window::components::popup::menu::entry::{MenuEntry, MenuFlag};
use crate::window::components::popup::menu::{Menu, MenuLook};
use crate::window::components::queue_chooser_menu::QueueChooserMenuState;
use crate::window::components::queue_header::QueueHeader;
use crate::window::layout::region_set::{MarkHandler, use_region_set};
use crate::window::list_states::ListStates;
use crate::window::pointer_target::PointerZone;
use crate::window::sections::Sections;

/// The space between the queue header and the list box's first row. It is the
/// list wrapper's top margin, not the scroller's padding: the measured box (the
/// capacity the core's page keys read) then starts at the first row, and the
/// open row menu's offset counts the same gap.
const LIST_TOP_GAP_PX: u16 = 8;

/// The canvas's fixed queue row height in logical pixels (design D3 of
/// `gui-delineated-rows`), as the level's own `queue_heights` names it: the
/// list box's capacity and the open row menu's anchor edge count one stride.
const ROW_HEIGHT_PX: u16 = 40;

/// The canvas's row-menu overlap into its anchor row, in logical pixels (the
/// `Menus.dc.html` menu sits over the row's bottom edge, not under it).
const MENU_OVERLAP_PX: u16 = 6;

/// The painted index of the item row holding `slot`, if it is a painted row.
fn slot_index(queue: &GuiQueue, slot: u64) -> Option<usize> {
    queue
        .rows
        .iter()
        .position(|row| matches!(row, GuiQueueRow::Item { slot: held, .. } if *held == slot))
}

/// The open row menu's top edge: the header row's height plus the bottom edge
/// of the row the menu opened on — the overlay's `anchorSlot`, which the core
/// names (hover and cursor can move while the menu is up) — less the canvas's
/// 6 px overlap into that row (`Menus.dc.html` sits the 230 px menu over its
/// anchor row's bottom edge, not under it) and less the QUEUE list's native
/// scroll offset (`gui-component-architecture` task 10.2): the rows scroll
/// under the panel, so the anchor row's bottom edge moves with the list's
/// `scroll_top` and the menu follows it. The edge stops at the list box's top,
/// so a menu whose anchor scrolled out of the box holds at the first row's top.
/// A `0` fallback holds the menu at the header while the anchor is not a
/// painted row.
fn menu_top(queue: &GuiQueue, anchor_slot: u64, scroll_top: f32) -> String {
    let stride = usize::from(ROW_HEIGHT_PX);
    let overlap = usize::from(MENU_OVERLAP_PX);
    let offset = mbv_emby_model::saturating_i64_from_f64(f64::from(scroll_top));
    let scroll = usize::try_from(offset).unwrap_or(0);
    let below = slot_index(queue, anchor_slot).map_or(0, |index| {
        let bottom = usize::from(LIST_TOP_GAP_PX) + (index + 1) * stride - overlap;
        bottom.saturating_sub(scroll)
    });
    format!("calc(var(--canvas-queue-header-height) + {below}px)")
}

/// The whole rows a list box of `height` CSS pixels fits (the former client
/// report's `wholeRows`): the capacity the core's queue viewport reads. The
/// rows sit flush, so a box fits `floor(height / row height)` of them, and only
/// a box shorter than a row fits none.
fn whole_rows(height: f32) -> usize {
    let stride = f32::from(ROW_HEIGHT_PX);
    let rows = mbv_emby_model::saturating_i64_from_f64(f64::from((height / stride).floor()));
    usize::try_from(rows).unwrap_or(0)
}

#[cfg(test)]
mod tests;

/// The Queue panel (task 5.5). The panel reads the `queue`, `summary`,
/// and `overlay` sections; its one region set reports each paint that moved a
/// region, and the layout epoch — the `ResizeObserver` the former effect
/// watched (D9) — re-reports on every layout change.
#[component]
pub fn QueuePanel() -> Element {
    let sections = consume_context::<Sections>();
    let link = consume_context::<CoreLink>();
    let lists = consume_context::<ListStates>();

    // Each paint that moved a region reports (design D1): the panel's one region
    // set watches the `queue`, `summary`, and `overlay` sections, and the
    // layout epoch through the set's own read. Reading the overlay registers
    // the menu's entries, which appear and disappear with that frame section,
    // so a closed menu's overlay retracts. The header's controls are the base
    // contribution, the open row menu's entries overlay 0, and the open Queue
    // chooser's entries overlay 1, in that order.
    let watch_queue = sections.queue;
    let watch_summary = sections.summary;
    let watch_overlay = sections.overlay;
    let region_set = use_region_set(2, move || {
        let _queue = watch_queue.cloned();
        let _summary = watch_summary.cloned();
        let _overlay = watch_overlay.cloned();
    });

    // The queue section travels as one handle (`share-gui-sections-by-rc`
    // design D3): a render clones the handle, never the rows.
    let queue = sections.queue.cloned();
    let summary = sections.summary.cloned();
    let overlay = sections.overlay.cloned();

    // The open row menu, or `None` while another overlay (or none) is up.
    let menu = match overlay.as_ref() {
        Some(frame @ GuiOverlayFrame::RowMenu { .. }) => Some(frame.clone()),
        _ => None,
    };
    let menu_open = menu.clone().and_then(|frame| match frame {
        GuiOverlayFrame::RowMenu {
            cursor, entries, ..
        } => Some((
            cursor,
            entries
                .iter()
                .enumerate()
                .map(|(index, entry)| MenuEntry {
                    flags: if index == cursor {
                        vec![MenuFlag::Current]
                    } else {
                        Vec::new()
                    },
                    ..MenuEntry::from(entry)
                })
                .collect::<Vec<_>>(),
        )),
        _ => None,
    });
    // The open row menu follows the QUEUE list's native scroll (task 10.2): the
    // rows scroll under the panel, so the anchor row moves with the list. The
    // offset is read only while a menu is up, so a scroll marks this panel only
    // then.
    let menu_scroll = menu
        .is_some()
        .then(|| lists.scroll(&queue_list_id()).scroll_top);
    let menu_top = menu.as_ref().map(|frame| match frame {
        GuiOverlayFrame::RowMenu { anchor_slot, .. } => {
            menu_top(&queue, *anchor_slot, menu_scroll.unwrap_or(0.0))
        }
        _ => String::new(),
    });
    // The open Queue chooser, or `None` while another overlay (or none) is up:
    // the core's cursor, the entries in paint order, and the rename draft. The
    // header's switcher anchor paints the card from these facts; the entries'
    // regions stay this panel's to report (design D8).
    let chooser_menu = QueueChooserMenuState::from_overlay(overlay.as_ref());
    // The recessed box's fill: the chrome's `queuePanel` resting fill at
    // every state (user decision 2026-11-15). The property is undefined
    // on purpose (`window/theme.rs::write_chrome`), so the box paints no fill
    // of its own and the backdrops behind it show.
    let box_background = "var(--mbv-queuePanel)";

    // The Queue list's acts (design D7): the level's rows send their neutral
    // acts by the panel's list id, and the core resolves them.
    let send = Callback::new(move |intent: GuiListIntent| link.list(intent));

    // The marks, in the report's order (design D1): the header's controls first
    // — the Queue switcher, the new-queue control, the close control, the
    // rename control, and the filter (design D7 of `gui-queue-panel-redesign`)
    // — then the footer band's playback target. The switcher and the filter
    // always paint, so they always report; a control that does not act claims
    // no pointer, so the close and rename controls are marked only while they
    // act, and the header attaches their marks only then.
    let chooser_mark = region_set.mark(RegionTarget::Queue(QueueTargetId::QueueChooser));
    let new_queue_mark = region_set.mark(RegionTarget::Queue(QueueTargetId::NewQueue));
    let close_mark = (!summary.header.close_disabled)
        .then(|| region_set.mark(RegionTarget::Queue(QueueTargetId::CloseQueue)));
    let rename_mark = (!summary.header.rename_disabled)
        .then(|| region_set.mark(RegionTarget::Queue(QueueTargetId::RenameQueue)));
    let filter_mark = region_set.mark(RegionTarget::Queue(QueueTargetId::Filter));
    // The open row menu's entries mark overlay 0, one per painted row in row
    // order, and the open Queue chooser's entries mark overlay 1 the same way,
    // each naming the identity the window paints — a local queue's own, or the
    // peer entry. A closed menu marks none, so its overlay retracts.
    let menu_marks: Vec<MarkHandler> = menu_open.as_ref().map_or_else(Vec::new, |(_, entries)| {
        (0..entries.len())
            .map(|index| {
                region_set.mark_over(0, RegionTarget::Queue(QueueTargetId::RowMenuEntry(index)))
            })
            .collect()
    });
    let chooser_marks = chooser_menu.as_ref().map_or_else(Vec::new, |menu| {
        menu.entries
            .iter()
            .map(|entry| {
                let target = match entry.queue {
                    Some(raw) => QueueTargetId::QueueChooserEntry(raw),
                    None => QueueTargetId::QueueChooserPeer,
                };
                region_set.mark_over(1, RegionTarget::Queue(target))
            })
            .collect()
    });

    rsx! {
        // The TUI's queue panel arrangement (the `queue_panel_geometry`
        // structure), in cell units, with the canvas's queue header inside
        // the recessed box: the placement spans the full queue column, and
        // the box (`QueuePanel` fill, with the header row at its top and its
        // one-row bottom spacer) sits two columns inside it —
        // `queue_list_box` insets from `placement.x + 2`, the same +2 columns
        // the playback band's `queue_panel_inset` sits at, so every band edge
        // aligns. The canvas footer line below the box is `QueueFooter`'s.
        div {
            class: "flex h-full flex-col",
            div {
                class: "relative flex min-h-0 flex-1 flex-col",
                style: "margin-inline: calc(var(--mbv-cell-col) * 2); background: {box_background};",
                "data-queue-box": "",
                // The Queue zone (`gui-pointer-target-interaction` D1): the
                // header, the filter, and the rows. The footer band under the
                // box carries the same marker (`queue_footer.rs`), and the
                // player block above it carries none — a key over the player
                // block keeps only the global chords.
                "data-pointer-zone": PointerZone::Queue.token(),
                QueueHeader {
                    summary: summary.clone(),
                    chooser_open: chooser_menu.is_some(),
                    chooser: chooser_mark,
                    filter: filter_mark,
                    new_queue: new_queue_mark,
                    close: close_mark,
                    rename: rename_mark,
                    chooser_state: chooser_menu,
                    chooser_marks,
                }
                // The list box: the QUEUE level's viewport under the header's
                // gap. The box is the element the core's capacity reads, so its
                // measured height is the rows' own box — the scroller fills it
                // and carries no vertical padding.
                div {
                    class: "relative flex min-h-0 flex-1 flex-col",
                    style: "margin-top: {LIST_TOP_GAP_PX}px;",
                    onmounted: region_set.mark_list(ListId::Queue, whole_rows),
                    QueueView {
                        queue: queue.clone(),
                        id: queue_list_id(),
                        send,
                    }
                }
                // The recessed box's one-row bottom spacer: its own fill, so
                // the rows never touch the box's edges.
                div { style: "height: var(--mbv-cell-row);" }
                if let Some((_, entries)) = menu_open {
                    // The open row menu (design D15): the frame's entries and
                    // key hints, dropped over the bottom edge of the row the
                    // menu opened on, as the canvas places it. Its entries
                    // report through the set's overlay 0, last over the rows
                    // beneath (the module comment names why).
                    Menu {
                        look: MenuLook::RowActions,
                        placement: PopupPlacement {
                            top: Some(menu_top.unwrap_or_default()),
                            right: Some("var(--mbv-cell-col)".to_owned()),
                            ..PopupPlacement::default()
                        },
                        entries,
                        row_marks: menu_marks,
                        label: Some("Row actions".to_owned()),
                    }
                }
            }
        }
    }
}
