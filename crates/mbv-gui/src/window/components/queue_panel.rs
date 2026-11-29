//! The Queue panel (`replace-tauri-with-blitz` task 5.5, the port of
//! `QueuePanel`): the canvas header (`QueueHeader`), the delineated fixed
//! 40 px rows of the QUEUE list level, and the canvas footer line, which is
//! `QueueFooter`'s. The rows are the level's now (`gui-component-architecture`
//! task 10.2): the panel mounts [`QueueView`] over the frame's whole row list,
//! and the level's viewport owns the native scroll, the virtual window, the
//! hover, the pointer markers, the play marks, and the drag's ghost and
//! insertion line. The panel measures the list box and reports the whole rows
//! it fits through the layout reporter's own contribution
//! (`gui-component-architecture` task 10.5): the panel reports no region set,
//! and the capacity stays the number the core's page keys and wheel clamp
//! read.
//!
//! The rows report no region: the level's rows carry the pointer markers and
//! their own acts, so a row's press, double click, menu, and drag reach the
//! core as one [`GuiListIntent`].
//!
//! The open row menu's entries (MENU's canvas look, presentation-only) send
//! their `rowMenuEntry` indices as their own acts (`row_targets`), as the open
//! Queue chooser's entries do, so a press reaches the core once and the press
//! stops at the row. Each chooser entry names the identity the window painted:
//! the local queue's own, or the peer entry.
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
use crate::bridge::layout::{ListId, ListRows, QueueTargetId, RegionTarget};
use crate::window::channel::CoreLink;
use crate::window::components::list::QueueView;
use crate::window::components::popup::PopupPlacement;
use crate::window::components::popup::menu::entry::{MenuEntry, MenuFlag};
use crate::window::components::popup::menu::{Menu, MenuLook};
use crate::window::components::queue_chooser_menu::QueueChooserMenuState;
use crate::window::components::queue_header::QueueHeader;
use crate::window::input::f32_from_f64;
use crate::window::layout::{LayoutContribution, LayoutKey, LayoutReporter, length_moved};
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

/// The list box's `onresize` handler (task 10.5, D5): the border box the event
/// names is the box the rows fill, so its whole rows are the capacity the
/// core's page keys read. It replaces the epoch-driven effect's client-rect
/// read; the border box is already CSS pixels, and a height that moves by half
/// a pixel or less reports nothing (D5).
fn capacity_resize(
    key: LayoutKey,
    mut reporter: LayoutReporter,
    mut last_height: Signal<Option<f32>>,
) -> impl FnMut(Event<ResizeData>) + 'static {
    move |event: Event<ResizeData>| {
        let Ok(border) = event.data().get_border_box_size() else {
            return;
        };
        let height = f32_from_f64(border.height);
        if !length_moved(last_height.cloned(), height) {
            return;
        }
        last_height.set(Some(height));
        reporter.report_layout(
            key,
            LayoutContribution {
                lists: vec![ListRows {
                    list: ListId::Queue,
                    whole_rows: whole_rows(height),
                }],
            },
        );
    }
}

#[cfg(test)]
mod tests;

/// The Queue panel (task 5.5). The panel reads the `queue`, `summary`,
/// and `overlay` sections, and its one layout contribution carries the list
/// box's capacity; the box's own `onresize` handler re-measures it (D5).
#[component]
pub fn QueuePanel() -> Element {
    let sections = consume_context::<Sections>();
    let link = consume_context::<CoreLink>();
    let lists = consume_context::<ListStates>();

    // The list box's capacity (task 10.5): the rows the box fits reach the core
    // through the layout reporter's own contribution — the panel reports no
    // region set — and the box's `onresize` handler reports it again on every
    // change of the box's border box. An unmounted panel retracts the
    // contribution.
    let mut reporter = consume_context::<LayoutReporter>();
    let capacity_key = use_hook(LayoutKey::next);
    let capacity_height: Signal<Option<f32>> = use_signal(|| None);
    let capacity_resize = capacity_resize(capacity_key, reporter.clone(), capacity_height);
    use_drop(move || reporter.retract_layout(capacity_key));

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

    // The header's controls send their own acts (design D8), so none of them
    // reports a region. The open row menu's entries send their own acts, one
    // per painted row in row order, and the open Queue chooser's entries do
    // the same, each naming the identity the window paints — a local queue's
    // own, or the peer entry.
    let menu_targets: Vec<RegionTarget> =
        menu_open.as_ref().map_or_else(Vec::new, |(_, entries)| {
            (0..entries.len())
                .map(|index| RegionTarget::Queue(QueueTargetId::RowMenuEntry(index)))
                .collect()
        });
    let chooser_targets = chooser_menu.as_ref().map_or_else(Vec::new, |menu| {
        menu.entries
            .iter()
            .map(|entry| {
                let target = match entry.queue {
                    Some(raw) => QueueTargetId::QueueChooserEntry(raw),
                    None => QueueTargetId::QueueChooserPeer,
                };
                RegionTarget::Queue(target)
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
                    close_enabled: !summary.header.close_disabled,
                    rename_enabled: !summary.header.rename_disabled,
                    chooser_state: chooser_menu,
                    chooser_targets,
                }
                // The list box: the QUEUE level's viewport under the header's
                // gap. The box is the element the capacity measures, so its
                // measured height is the rows' own box — the scroller fills it
                // and carries no vertical padding.
                div {
                    class: "relative flex min-h-0 flex-1 flex-col",
                    style: "margin-top: {LIST_TOP_GAP_PX}px;",
                    onresize: capacity_resize,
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
                    // send their own acts, so a press on one reaches the core
                    // once and stops at the row.
                    Menu {
                        look: MenuLook::RowActions,
                        placement: PopupPlacement {
                            top: Some(menu_top.unwrap_or_default()),
                            right: Some("var(--mbv-cell-col)".to_owned()),
                            ..PopupPlacement::default()
                        },
                        entries,
                        row_targets: menu_targets,
                        label: Some("Row actions".to_owned()),
                    }
                }
            }
        }
    }
}
