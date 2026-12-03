//! SNAPCAST LIST's view (`gui-component-architecture` design D1, D2, D4, D6,
//! D7, D10, D11; `add-snapcast-service` task 7.5): the level's one entry, over
//! the screen's frame.
//!
//! The view builds the screen's data — its rows, its heights, its sink, its
//! picked row — and paints the base's viewport with it, over the level's own
//! look tokens. The scroll position and the pick come from the window's list
//! map (design D11), and the two DOM reports go back into it: the measured
//! viewport and the native offset. The list reports no rows in view: its rows
//! paint no art.
//!
//! The one open stream pick paints here too (design D11): a group row's stream
//! control records the group and the press's point, and the view paints the
//! Snapserver's streams at that point, each with its status. A press outside
//! the pick closes it.
//!
//! The screen's two gestures (task 7.7) resolve against the frame here: a
//! double-click on a group row or a Snapclient row opens that row's rename
//! draft, and the base's drag drop becomes the move its anchor names.

use std::sync::Arc;

use dioxus_native::prelude::*;
use mbv_core::service_runtime::ServiceState;

use crate::bridge::frame::list::{GuiListId, GuiRowKey};
use crate::bridge::frame::snapcast::GuiSnapcastFrame;
use crate::bridge::intent::{GuiListAct, GuiListIntent};
use crate::window::channel::CoreLink;
use crate::window::components::gesture::{DragGesture, DragPoint};
use crate::window::components::list::viewport::{ViewportWiring, list_viewport, use_list_rows};
use crate::window::components::list::{ListRow, ListSink};
use crate::window::components::popup::PopupPlacement;
use crate::window::components::popup::menu::Menu;
use crate::window::components::popup::menu::MenuLook;
use crate::window::components::popup::menu::entry::{MenuEntry, MenuFlag, MenuMark};
use crate::window::components::snapcast::state_view::{SnapcastStatePanel, ThisMachineNotice};
use crate::window::components::snapcast::{
    RowMenu, SnapcastControls, SnapcastPress, SnapcastTarget, StreamPicker, press_snapcast_row,
};
use crate::window::list_states::ListStates;
use crate::window::menu_anchor::MenuAnchor;
use crate::window::sections::SectionRef;

use super::acts::{drag_move, rename_start};
use super::header::screen_header;
use super::heights::snapcast_heights;
use super::menu::{menu_row_keys, row_menu};
use super::rows::snapcast_rows;
use super::source::{SnapcastCells, SnapcastSource};
use crate::window::components::snapcast::track_width;

/// The screen's one list identity: the frame mints no list identity, so the
/// window names the screen's list, and the pick and the scroll of the screen
/// live under it.
/// The pane width below which the header drops the host, the Play here label,
/// and the counts: at 400 px the strip's cells would otherwise overflow.
const NARROW_HEADER_PX: f32 = 560.0;

pub(crate) fn snapcast_list_id() -> GuiListId {
    GuiListId::new("snapcast")
}

/// The window point a pointer event carries, in the window's logical pixels.
fn pointer_point(event: &PointerEvent) -> DragPoint {
    let point = event.data.client_coordinates();
    DragPoint::from_client(point.x, point.y)
}

/// The level's look tokens (design D10; Snapcast fidelity pass 2026-12-02): the
/// rows rest on the card fill the card painter names, the section labels paint
/// the mockup's mono line, and the frame paints no divider of its own.
const TOKENS: &str = "--list-row-fill: var(--canvas-library-column); --list-row-fill-nested: var(--canvas-library-panel); --list-frame-divider: 0; --list-heading-padding: 0 8px; --list-heading-size: 11px; --list-heading-spacing: 0.14em; --list-heading-tone: var(--canvas-type-label);";

/// The Snapcast screen's list: the rows over the base's viewport, and the open
/// stream pick over them.
#[component]
pub(crate) fn SnapcastView(
    frame: SectionRef<GuiSnapcastFrame>,
    controls: SnapcastControls,
    /// The pane's width in logical pixels: the volume track takes the room the
    /// row's other controls leave, and the header drops its secondary cells
    /// when the pane is narrow.
    #[props(default = 900.0)]
    library_column: f32,
) -> Element {
    let mut track = controls.track;
    let mut narrow_signal = controls.narrow;
    use_effect(use_reactive(&(library_column,), move |(pane,)| {
        track.set(track_width(pane));
        narrow_signal.set(pane < NARROW_HEADER_PX);
    }));
    let narrow = library_column < NARROW_HEADER_PX;
    let picker = controls.picker;
    let row_menu_open = controls.row_menu;
    let states = consume_context::<ListStates>();
    let anchor = try_consume_context::<MenuAnchor>();
    // The row drag's driver (design D9): a row's press arms the window's one
    // drag and captures nothing, and this section is the element that sees the
    // motion past the threshold, captures the pointer, and drives the armed
    // drag's motion and release — the same driver the Queue's list root
    // carries. `None` in a tree that provides no gesture, as the level's
    // headless tests do.
    let gesture = try_consume_context::<DragGesture>();
    let drag_link = try_consume_context::<CoreLink>();
    // The element the drag captures the pointer on, and whether the press
    // under way armed this section's drag.
    let mut drag_mounted: Signal<Option<Event<MountedData>>> = use_signal(|| None);
    let mut drag_here: Signal<bool> = use_signal(|| false);
    let id = snapcast_list_id();
    let state = states.state(&id);
    let heights = snapcast_heights();

    // The screen's acts (design D7, D11): the pick is the window's, so a press
    // records it and the frame carries nothing. A right press opens the row
    // menu of a row that has one (design D8, task 7.7), at the point the press
    // opened.
    let menu_keys: Vec<GuiRowKey> = menu_row_keys(&frame);
    let select_states = states.clone();
    let select_id = id.clone();
    let mut open_row_menu = row_menu_open;
    let mut clear_draft = controls.latency_draft;
    let mut open_rename = controls.rename;
    let act_frame = frame.clone();
    let act_marked = controls.marked;
    let act_controls = controls.clone();
    let on_intent = use_callback(move |intent: GuiListIntent| match intent.act {
        GuiListAct::Press(key) => {
            select_states.select(&select_id, Some(key));
        }
        GuiListAct::Activate(key) => {
            if let Some(draft) = rename_start(&act_frame, &key) {
                open_rename.set(Some(draft));
            }
        }
        GuiListAct::Reorder(dragged, anchor) => {
            let marked = act_marked.peek().clone();
            if let Some(command) = drag_move(&act_frame, &dragged, &anchor, &marked) {
                act_controls.command.call(command);
            }
        }
        GuiListAct::Menu(key) => {
            if !menu_keys.contains(&key) {
                return;
            }
            let point = anchor.and_then(|anchor| {
                let point = anchor.point();
                // The row menu is the one menu this press opened, so the
                // pointer point that served it is closed with it.
                anchor.close();
                point
            });
            open_row_menu.set(Some(RowMenu {
                key,
                x: point.map_or(0.0, |point| point.x),
                y: point.map_or(0.0, |point| point.y),
            }));
            clear_draft.set(None);
        }
        GuiListAct::Toggle(..)
        | GuiListAct::Rename(..)
        | GuiListAct::RowAction(..)
        | GuiListAct::Choose(..)
        | GuiListAct::RowsInView(_)
        | GuiListAct::OpenRowsInView(_)
        | GuiListAct::Header(_) => {}
    });
    let sink = ListSink::new(id.clone(), on_intent, use_callback(|key: GuiRowKey| key));

    // The painted rows and the source over them (design D6, D11). The marks
    // are read here, so the rows repaint when the set changes; the pick is read
    // here too, because a group's head paints the picked look while the pick
    // rests on any of its rows.
    let marked = controls.marked.read().clone();
    let selected = state.selected.clone();
    // The rows are a function of the frame's revision, the pick, and the
    // marks, so a scroll — which re-renders this view through the list map —
    // paints the rows that revision already built, and the drag has row boxes
    // to resolve its drop against.
    let cached = use_list_rows(
        (SectionRef::clone(&frame), selected.clone(), marked.clone()),
        heights,
        Some(&sink),
        || snapcast_rows(&frame, &controls, selected.as_ref()),
    );
    let rows: Arc<[ListRow<GuiRowKey, SnapcastCells>]> = Arc::clone(&cached.rows);
    let source = SnapcastSource::new(
        id.clone(),
        Arc::clone(&rows),
        sink,
        state.selected.clone(),
        marked,
    );

    // The two DOM reports (design D11): the measured viewport and the native
    // offset. The measurement scrolls the picked row back into view.
    let measure_states = states.clone();
    let measure_id = id.clone();
    let measure_rows = Arc::clone(&rows);
    let measure_layout = cached.layout.clone();
    let on_measure = Callback::new(move |height: f32| {
        measure_states.measure(
            &measure_id,
            &measure_rows,
            &measure_layout,
            selected.as_ref(),
            height,
        );
    });
    let scroll_states = states.clone();
    let scroll_id = id.clone();
    let total = cached.layout.total();
    let on_scroll = Callback::new(move |top: f32| {
        scroll_states.set_scroll(&scroll_id, total, top);
    });
    let wiring = ViewportWiring {
        source: &source,
        cached: &cached,
        heights,
        scroll: states.scroll(&id),
        store: states.store(&id),
        padding: "4px 20px 20px",
        on_measure,
        on_scroll,
        report_rows_in_view: false,
    };

    let menu = picker
        .cloned()
        .map(|open| stream_menu(&frame, &controls, picker, &open));
    let row_card = row_menu_open
        .cloned()
        .and_then(|open| row_menu(&frame, &controls, &open));
    // A press inside the section but outside the two cards closes them, as the
    // window root's press closes them anywhere else (`close_open_cards`). A
    // press inside a card stops this handler, so it keeps its card open.
    let section = controls.clone();
    let close_cards = move |_: PointerEvent| section.close_open_cards();
    // The screen's two out-of-list facts (task 7.6): the state the Service is
    // in, which replaces the rows, and this machine's Snapclient while
    // play-here is on and the server does not list it.
    let not_ready = frame.state != ServiceState::Ready;
    let machine_offline = frame
        .this_machine
        .clone()
        .filter(|machine| !machine.connected);
    let state_panel = not_ready.then(|| {
        rsx! {
            SnapcastStatePanel {
                state: frame.state,
                label: frame.state_label,
                host: frame.host.clone(),
                command: controls.command,
            }
        }
    });
    // The Ready screen's header strip, over the body the rows paint in: the
    // mark, the screen's name, the address, the state pill, and the counts.
    let header = (!not_ready).then(|| screen_header(&frame, &controls, narrow));
    let notice = machine_offline.map(|machine| {
        rsx! {
            ThisMachineNotice { id: machine.id }
        }
    });
    rsx! {
        div {
            class: "relative flex h-full min-h-0 min-w-0 flex-1 flex-col",
            style: "{TOKENS}",
            "data-snapcast-list": "",
            onmounted: move |event: Event<MountedData>| drag_mounted.set(Some(event)),
            onpointerdown: move |event: PointerEvent| {
                // A press inside the section but outside the two cards closes
                // them, as the window root's press closes them anywhere else
                // (`close_open_cards`). A press inside a card stops this
                // handler, so it keeps its card open.
                close_cards(event);
                // The row's own press ran first and armed the window's drag: a
                // captured drag a new press cancels (design D4), and only an
                // armed press is this section's to drive.
                if let Some(mut gesture) = gesture
                    && gesture.captured()
                {
                    gesture.cancel();
                }
                drag_here.set(gesture.is_some_and(|gesture| gesture.armed()));
            },
            onpointermove: move |event: PointerEvent| {
                if !*drag_here.peek() {
                    return;
                }
                // A motion with no primary button held means the release never
                // reached this section: the arm is stale, so the section ends
                // it and leaves the motion to the window.
                if !event
                    .data
                    .held_buttons()
                    .contains(dioxus_html::input_data::MouseButton::Primary)
                {
                    drag_here.set(false);
                    if let Some(mut gesture) = gesture {
                        gesture.cancel();
                    }
                    return;
                }
                let Some(mut gesture) = gesture else {
                    return;
                };
                if !gesture.armed() {
                    // The drag was cancelled while this section still claimed
                    // it: there is none left to drive.
                    drag_here.set(false);
                    return;
                }
                let at = pointer_point(&event);
                let starts = gesture.starts_at(at);
                gesture.pointer_move(at);
                // This section's drag is driven here, so the activity report
                // the window root makes for every motion is this section's to
                // make for the motion it keeps.
                if let Some(link) = &drag_link {
                    link.pointer_activity();
                }
                event.stop_propagation();
                if starts && let Some(mounted) = drag_mounted.cloned() {
                    gesture.capture(mounted, event.pointer_id());
                }
            },
            onpointerup: move |event: PointerEvent| {
                if !*drag_here.peek() {
                    return;
                }
                drag_here.set(false);
                let Some(mut gesture) = gesture else {
                    return;
                };
                gesture.pointer_up(pointer_point(&event));
            },
            onlostpointercapture: move |_event: PointerEvent| {
                drag_here.set(false);
                if let Some(mut gesture) = gesture {
                    gesture.cancel();
                }
            },
            onclick: move |event: MouseEvent| {
                // The release that ended a drag raises its click on this
                // section, the capture's target: the drag's click is not the
                // section's, so the section ignores it (design D4).
                if gesture.is_some_and(|gesture| gesture.took_release()) {
                    event.stop_propagation();
                }
            },
            if let Some(state_panel) = state_panel {
                {state_panel}
            } else {
                if let Some(header) = header {
                    {header}
                }
                if let Some(notice) = notice {
                    {notice}
                }
                {list_viewport(&wiring)}
            }
            if let Some(menu) = menu {
                {menu}
            }
            if let Some(row_card) = row_card {
                {row_card}
            }
        }
    }
}

/// The open stream pick: the Snapserver's streams at the press's point, each
/// with its status and a mark on the group's current stream, and the row the
/// keyboard cursor rests on. A press on one moves the group to that stream and
/// closes the pick; a press inside the card does not close it.
fn stream_menu(
    frame: &GuiSnapcastFrame,
    controls: &SnapcastControls,
    picker: Signal<Option<StreamPicker>>,
    open: &StreamPicker,
) -> Element {
    let current = frame
        .groups
        .iter()
        .find(|group| group.id == open.group_id)
        .and_then(|group| group.stream_id.clone());
    let entries: Vec<MenuEntry> = frame
        .streams
        .iter()
        .enumerate()
        .map(|(position, stream)| MenuEntry {
            label: stream.id.clone(),
            mark: Some(MenuMark::Radio(
                current.as_deref() == Some(stream.id.as_str()),
            )),
            tag: stream.status.clone(),
            flags: if position == open.selected {
                vec![MenuFlag::Current]
            } else {
                Vec::new()
            },
            ..MenuEntry::default()
        })
        .collect();
    let stream_ids: Vec<String> = frame
        .streams
        .iter()
        .map(|stream| stream.id.clone())
        .collect();
    let select_controls = controls.clone();
    let group_id = open.group_id.clone();
    let mut select_picker = picker;
    let on_select = Callback::new(move |index: usize| {
        if let Some(stream_id) = stream_ids.get(index) {
            let target = SnapcastTarget::Group(group_id.clone());
            press_snapcast_row(&select_controls, &target, SnapcastPress::Stream(stream_id));
        }
        select_picker.set(None);
    });
    rsx! {
        div {
            class: "fixed",
            style: "left: 0; top: 0; width: 0; height: 0; z-index: 30;",
            onpointerdown: move |event: PointerEvent| event.stop_propagation(),
            Menu {
                look: MenuLook::RowActions,
                placement: PopupPlacement {
                    top: Some(format!("{}px", open.y)),
                    left: Some(format!("{}px", open.x)),
                    ..PopupPlacement::default()
                },
                entries,
                on_select: Some(on_select),
                label: Some("Streams".to_owned()),
            }
        }
    }
}
