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
//! draft, and the base's drag drop becomes the move its anchor names. The window
//! root captures the pointer and drives the row drag
//! (`gui-native-drag-and-drop` design D2).

use std::borrow::Cow;
use std::sync::Arc;

use dioxus_native::prelude::*;
use mbv_core::service_runtime::ServiceState;

use crate::bridge::frame::list::{GuiListId, GuiRowKey};
use crate::bridge::frame::snapcast::GuiSnapcastFrame;
use crate::bridge::intent::{GuiListAct, GuiListDrop, GuiListIntent, GuiRowAnchor};
use crate::window::components::list::viewport::{
    Collapse, ViewportWiring, list_viewport, use_list_rows,
};
use crate::window::components::list::{ListRow, ListSink};
use crate::window::components::list_drag::resolve::{DropAccepts, DropKind, ListBox, RowBoxes};
use crate::window::components::list_drag::{
    DragKind, DragSourceSpec, DropTargetSpec, ListDragSession, use_drop_target,
};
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
use super::source::{SnapcastCells, SnapcastSource, carried_rows, drop_boxes, send_drop};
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

/// The level's look tokens (design D10; Snapcast fidelity pass 2026-12-02): the
/// rows rest on the card fill the card painter names, the section labels paint
/// the mockup's mono line — the label role of the one scale (D1 of
/// `gui-ui-refresh`), so the level names no size, weight, face, or tracking —
/// and the frame paints no divider of its own.
const TOKENS: &str = "--list-row-fill: var(--canvas-library-column); --list-row-fill-nested: var(--canvas-library-panel); --list-frame-divider: 0; --list-heading-padding: 0 8px; --list-heading-family: var(--type-label-family); --list-heading-size: var(--type-label-size); --list-heading-weight: var(--type-label-weight); --list-heading-spacing: var(--type-label-tracking); --list-heading-transform: var(--type-label-case); --list-heading-tone: var(--canvas-type-label);";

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
        GuiListAct::Reorder(keys, anchor) => {
            // The session sends every carried row; the drag's own row is the
            // first key, and `drop_group` reads the `Onto` anchor as the group
            // the release hovered (design D16).
            let Some(dragged) = keys.first() else {
                return;
            };
            let marked = act_marked.peek().clone();
            if let Some(command) = drag_move(&act_frame, dragged, &anchor, &marked) {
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
        // The multi-selection resolves in `core_thread::intents`, ahead of every
        // destination's resolver.
        GuiListAct::SetMarks(..)
        | GuiListAct::Toggle(..)
        | GuiListAct::Rename(..)
        | GuiListAct::RowAction(..)
        | GuiListAct::Choose(..)
        | GuiListAct::RowsInView(_)
        | GuiListAct::OpenRowsInView(_)
        | GuiListAct::OpenCollection(_)
        | GuiListAct::Layout(_)
        | GuiListAct::Header(_)
        // The screen is no source of a cross-list drop.
        | GuiListAct::Drop(..) => {}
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

    // The drop target the list registers with the window's session
    // (gui-native-drag-and-drop design D4, D16): a drop lands on one row — the
    // group row, or the Snapclient row of the group — and the screen takes only
    // its own `Reorder` drags. The row table names each row's group as its drop
    // key, and the level's own no-op rule is `drag_move(..).is_none()`: a drop
    // that moves nothing shows no hover and sends nothing.
    let session = try_consume_context::<ListDragSession>();
    let viewport: Signal<ListBox> = use_signal(ListBox::default);
    let boxes: Signal<RowBoxes> = use_signal(RowBoxes::default);
    {
        let box_rows = Arc::clone(&rows);
        let box_groups = frame.groups.clone();
        let mut boxes = boxes;
        use_effect(use_reactive(&box_rows, move |rows| {
            boxes.set(drop_boxes(&rows, heights, &box_groups));
        }));
    };
    let noop_frame = SectionRef::clone(&frame);
    let noop_marks = controls.marked;
    let noop = use_callback(move |(carried, anchor): (Vec<GuiRowKey>, GuiRowAnchor)| {
        let marked = noop_marks.peek().clone();
        match carried.first() {
            Some(dragged) => drag_move(&noop_frame, dragged, &anchor, &marked).is_none(),
            None => true,
        }
    });
    use_drop_target(DropTargetSpec {
        list: id.clone(),
        kind: DropKind::Onto,
        accepts: DropAccepts::SelfOnly,
        viewport,
        scroll: states.store(&id),
        boxes,
        noop: Some(noop),
    });

    // The level's drag source (design D3, D16): the rows a press carries —
    // every marked Snapclient row in paint order — and the drop that sends the
    // `Reorder` through this level's sink. The rows rule is the scope's one
    // callback, rebuilt with this render's rows and marks; the drop sender is a
    // plain closure over the sink, so a drag that keeps it after this list
    // unmounts still reaches it (design D2).
    let carried_from = Arc::clone(&rows);
    let carried_marks = marked.clone();
    let carries = use_callback(move |pressed: GuiRowKey| {
        carried_rows(&carried_from, &carried_marks, &pressed)
    });
    let drop_sink = sink.clone();
    let drop_list = id.clone();
    let on_drop = move |carried: Vec<GuiRowKey>, drop: GuiListDrop| {
        send_drop(&drop_sink, &drop_list, carried, drop);
    };
    let drag = DragSourceSpec::new(DragKind::Reorder, carries, on_drop);

    // The rows the armed drag carries, which the rows paint as carried, and
    // the group an `Onto` drag hovers, whose rows paint `data-drop-target`
    // (gui-native-drag-and-drop design D7). The reads subscribe this view, so
    // the arm and the hover repaint the rows.
    let carried = session.as_ref().and_then(ListDragSession::carried);
    let drop_target = session
        .as_ref()
        .and_then(ListDragSession::hover)
        .filter(|hover| hover.target == id)
        .and_then(|hover| match hover.anchor {
            GuiRowAnchor::Onto(key) => Some(key),
            GuiRowAnchor::Before(..) | GuiRowAnchor::After(..) | GuiRowAnchor::End => None,
        });
    let source = SnapcastSource::new(
        id.clone(),
        Arc::clone(&rows),
        sink,
        selected.clone(),
        marked,
        &frame,
        drag,
        carried,
        drop_target,
    );

    // The two DOM reports (design D11): the measured viewport and the native
    // offset. The measurement scrolls the picked row back into view.
    let measure_states = states.clone();
    let measure_id = id.clone();
    let measure_rows = Arc::clone(&rows);
    let measure_layout = cached.layout.clone();
    let on_measure = Callback::new(move |(width, height): (f32, f32)| {
        measure_states.measure(
            &measure_id,
            &measure_rows,
            &measure_layout,
            selected.as_ref(),
            width,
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
        collapse: Collapse::default(),
        source: &source,
        cached: &cached,
        heights,
        scroll: states.scroll(&id),
        store: states.store(&id),
        viewport,
        padding: Cow::Borrowed("4px 20px 20px"),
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
            onpointerdown: move |event: PointerEvent| close_cards(event),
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
