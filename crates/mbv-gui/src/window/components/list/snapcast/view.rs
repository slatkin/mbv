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

use std::sync::Arc;

use dioxus_native::prelude::*;

use crate::bridge::frame::list::{GuiListId, GuiRowKey};
use crate::bridge::frame::snapcast::GuiSnapcastFrame;
use crate::bridge::intent::{GuiListAct, GuiListIntent};
use crate::window::components::list::viewport::{ListRows, ViewportWiring, list_viewport};
use crate::window::components::list::{ListRow, ListSink};
use crate::window::components::popup::PopupPlacement;
use crate::window::components::popup::menu::Menu;
use crate::window::components::popup::menu::MenuLook;
use crate::window::components::popup::menu::entry::{MenuEntry, MenuMark};
use crate::window::components::snapcast::{
    SnapcastControls, SnapcastPress, SnapcastTarget, StreamPicker, press_snapcast_row,
};
use crate::window::list_states::ListStates;
use crate::window::sections::SectionRef;

use super::heights::snapcast_heights;
use super::rows::snapcast_rows;
use super::source::{SnapcastCells, SnapcastSource};

/// The screen's one list identity: the frame mints no list identity, so the
/// window names the screen's list, and the pick and the scroll of the screen
/// live under it.
pub(super) fn snapcast_list_id() -> GuiListId {
    GuiListId::new("snapcast")
}

/// The level's look tokens (design D10): the group rows rest on the column's
/// fill, and their Snapclients on the raised panel's, as the mockup's group
/// bands read.
const TOKENS: &str = "--list-row-fill: var(--canvas-library-column); --list-row-fill-nested: var(--canvas-library-panel); --list-frame-divider: 0;";

/// The Snapcast screen's list: the rows over the base's viewport, and the open
/// stream pick over them.
#[component]
pub(crate) fn SnapcastView(
    frame: SectionRef<GuiSnapcastFrame>,
    controls: SnapcastControls,
) -> Element {
    let picker = controls.picker;
    let states = consume_context::<ListStates>();
    let id = snapcast_list_id();
    let state = states.state(&id);
    let heights = snapcast_heights();

    // The screen's acts (design D7, D11): the pick is the window's, so a press
    // records it and the frame carries nothing; the row menu, the rename, and
    // the marks are task 7.7's.
    let select_states = states.clone();
    let select_id = id.clone();
    let on_intent = use_callback(move |intent: GuiListIntent| {
        if let GuiListAct::Press(key) = intent.act {
            select_states.select(&select_id, Some(key));
        }
    });
    let sink = ListSink::new(id.clone(), on_intent, use_callback(|key: GuiRowKey| key));

    // The painted rows and the source over them (design D6, D11).
    let built: Vec<ListRow<GuiRowKey, SnapcastCells>> = snapcast_rows(&frame, &controls);
    let cached = ListRows::new(built, heights, None);
    let rows: Arc<[ListRow<GuiRowKey, SnapcastCells>]> = Arc::clone(&cached.rows);
    let source = SnapcastSource::new(id.clone(), Arc::clone(&rows), sink, state.selected.clone());

    // The two DOM reports (design D11): the measured viewport and the native
    // offset. The measurement scrolls the picked row back into view.
    let selected = state.selected.clone();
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
        padding: "4px 8px",
        on_measure,
        on_scroll,
        report_rows_in_view: false,
    };

    let menu = picker
        .cloned()
        .map(|open| stream_menu(&frame, &controls, picker, &open));
    let mut close_picker = picker;
    rsx! {
        div {
            class: "relative flex h-full min-h-0 min-w-0 flex-1 flex-col",
            style: "{TOKENS}",
            "data-snapcast-list": "",
            onpointerdown: move |_| {
                if close_picker.peek().is_some() {
                    close_picker.set(None);
                }
            },
            {list_viewport(&wiring)}
            if let Some(menu) = menu {
                {menu}
            }
        }
    }
}

/// The open stream pick: the Snapserver's streams at the press's point, each
/// with its status and a mark on the group's current stream. A press on one
/// moves the group to that stream and closes the pick; a press inside the card
/// does not close it.
fn stream_menu(
    frame: &SectionRef<GuiSnapcastFrame>,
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
        .map(|stream| MenuEntry {
            label: stream.id.clone(),
            mark: Some(MenuMark::Radio(
                current.as_deref() == Some(stream.id.as_str()),
            )),
            tag: stream.status.clone(),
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
