//! The Home list (`replace-tauri-with-blitz` task 7.7, the port of
//! `LibraryHomeList`; add-gui-library-panel design D12, the
//! USER-APPROVED GUI Home design; gui-delineated-rows design D1, D2): the flat
//! list in the Music list slot — the sections' heading rows and the item rows,
//! which paint through the shared top-level row part with its art thumb, their
//! trailing text, and their resume run. No letter rail: Home paints none.
//!
//! The rows paint at the fixed heights of [`crate::window::library::home_list`]
//! over native scroll, and only the rows in view paint, so a long list stays
//! fast. The interaction state is the window content's own in
//! [`crate::window::library::home`] (design D1), the scroll offset and the
//! viewport are the Home list's scroll store (design D9); this component paints
//! that state and reports the two facts only the DOM holds. A press selects the
//! row, and a double-click plays it (design D12). The list keeps no cursor: the
//! keys act on the row the pointer marks (`gui-pointer-target-interaction`
//! D2). The rows it paints are also the row art set the core fetches
//! (gui-delineated-rows design D7).

use dioxus_native::prelude::*;

use crate::bridge::frame::library::home_row_key;
use crate::bridge::frame::library::{GuiHomeRowIdFrame, GuiHomeRowKindFrame};
use crate::bridge::library::GuiRowArtScopeFrame;
use crate::window::components::library_list_column::{
    ListColumnBody, ListColumnWiring, library_list_column,
};
use crate::window::components::library_list_header::LibraryListHeaderProps;
use crate::window::components::library_list_header::LibraryListHeading;
use crate::window::components::list_frame_notices::{ListFrameNoticeLine, ListFrameNoticesProps};
use crate::window::components::list_row::{FlatRow, LibraryRowThumb, LibraryTrailPart};
use crate::window::library::home_list::{HomeItemRow, HomeListRow};
use crate::window::library::parts::{library_home_detail, library_home_list};
use crate::window::library::state::LibraryState;
use crate::window::pointer_target::PointerList;

/// The row one item row's right-click menu opens for (design D8, D15): the
/// Home row's stable identity, which the core resolves through the Home
/// sources. A `Continue watching` row is Emby content and a `Recently added`
/// row names its own Service's item, so both carry a menu. An `Upcoming` row
/// is display-only (gui-collection-dropdown design D9), and it paints through
/// the Shows list, not this one.
fn home_menu_row(id: &GuiHomeRowIdFrame) -> crate::gui_core::GuiLibraryMenuRow {
    let row = match id {
        GuiHomeRowIdFrame::Continue(item_id) => {
            crate::gui_core::GuiHomeRowId::Continue(item_id.clone())
        }
        GuiHomeRowIdFrame::Recent(content_id) => {
            crate::gui_core::GuiHomeRowId::Recent(content_id.clone())
        }
    };
    crate::gui_core::GuiLibraryMenuRow::Home(row)
}

/// The hover Shuffle press of a Home row (gui-row-hover-actions design D3):
/// only a `Collection` row's menu carries the shuffle entry, so only that row
/// offers the control. The press runs the row menu's own entry through
/// [`LibraryState::shuffle_press`], as the row's right-press does.
fn home_hover_shuffle(item: &HomeItemRow, library: &LibraryState) -> Option<Callback<()>> {
    (item.item_kind == GuiHomeRowKindFrame::Collection)
        .then(|| library.shuffle_press(home_menu_row(&item.row_id)))
}

/// One painted row of the flat list: the section
/// heading, the spacer between two non-empty sections, or the item row.
fn paint_home_row(
    row: &HomeListRow,
    library: &LibraryState,
    selected: Option<&GuiHomeRowIdFrame>,
) -> Element {
    match row {
        // The section heading (gui-delineated-rows design D2): the muted
        // uppercase label over its rows.
        HomeListRow::Heading { text, height, .. } => rsx! {
            div {
                class: "flex items-end",
                style: "height: {height}px; padding: 0 8px 4px; font-size: 12px; font-weight: 600; text-transform: uppercase; letter-spacing: 0.06em; color: var(--canvas-muted);",
                "data-library-home-heading": "{text}",
                "{text}"
            }
        },
        // The spacer between two non-empty sections (design D12).
        HomeListRow::Spacer { height, .. } => rsx! {
            div { style: "height: {height}px;", "aria-hidden": "true" }
        },
        HomeListRow::Item { id, row: item, .. } => {
            paint_home_item_row(id, item, row, library, selected)
        }
    }
}

/// One painted item row: the shared top-level row part over the carried row —
/// its art thumb, the two-line name, the trailing text, and the resume run
/// inside the thumb (gui-delineated-rows design D1). The row passes its own
/// play state, so the part derives the title's tone and the run's length. Its
/// hover offers Play and Add on every row and Shuffle on a `Collection` row
/// alone (gui-row-hover-actions design D3), each through the Home play, queue,
/// and row-menu shuffle paths.
fn paint_home_item_row(
    id: &str,
    item: &HomeItemRow,
    row: &HomeListRow,
    library: &LibraryState,
    selected: Option<&GuiHomeRowIdFrame>,
) -> Element {
    // The core's selected row paints the raised fill: the selection is what the
    // Hero shows, so its row stays marked, as every Library list's selected row
    // is.
    let selected_row = selected.is_some_and(|picked| home_row_key(picked) == id);
    let press_row = row.clone();
    let press_library = library.clone();
    let play_id = item.row_id.clone();
    let play_library = library.clone();
    let hover_play_id = item.row_id.clone();
    let hover_play_library = library.clone();
    let hover_queue_id = item.row_id.clone();
    let hover_queue_library = library.clone();
    let hover_shuffle = home_hover_shuffle(item, library);
    let menu_row = Some(home_menu_row(&item.row_id));
    let menu_library = library.clone();
    rsx! {
        FlatRow {
            attr: "home",
            kind: "item".to_owned(),
            id: id.to_owned(),
            title: item.title.clone(),
            subtitle: item.subtitle.clone(),
            // The trailing text rides the row's right-hand gutter: the Continue
            // watching time left, or the Recently added row's date (design D9).
            trail: item.trailing.clone(),
            trail_part: LibraryTrailPart::Date,
            play: Some(item.state.clone()),
            selected: selected_row,
            thumb: Some(LibraryRowThumb {
                art: item.art.clone(),
                media: item.media,
            }),
            on_press: Callback::new(move |()| press_library.press_home_row(&press_row)),
            on_play: Callback::new(move |()| play_library.play_home_row(play_id.clone())),
            on_hover_play: Some(Callback::new(move |()| {
                hover_play_library.play_home_row(hover_play_id.clone());
            })),
            on_hover_queue: Some(Callback::new(move |()| {
                hover_queue_library.queue_home_row(hover_queue_id.clone());
            })),
            on_hover_shuffle: hover_shuffle,
            on_context: Some(Callback::new(move |(x, y): (f32, f32)| {
                menu_library.open_row_menu_at(menu_row.clone(), x, y);
            })),
        }
    }
}

/// The Home list: the header,
/// the load and empty lines, and the flat list's rows over native scroll.
#[component]
pub fn LibraryHomeList() -> Element {
    let library = consume_context::<LibraryState>();

    // The carried Home content and the core's selection (design D12): the
    // clones subscribe the list to the frames that carry them, as the Music
    // list's read does; the row model borrows the frame from the section
    // store's own storage through the memo's revision key.
    let carried = library.sections.library_list.cloned();
    let detail_section = library.sections.library_detail.cloned();
    let frame = library_home_list(carried.as_deref());
    let detail = library_home_detail(detail_section.as_deref());

    // The interaction state and the scroll store this list paints (design
    // D1, D9). The state clone subscribes this render to its changes.
    let home_ui = library.home_ui.cloned();
    let scroll = library.scrolls.home.cloned();

    // The painted rows of the flat list (design D12): the same model
    // [`crate::window::library::home`] builds from the carried content,
    // narrowed by the filter's text.
    let filter = home_ui.filter.clone();
    let rows = library.home_rows(&filter);

    // The list's two DOM facts report to the scroll store (design D9), the
    // rows in view report to the core for its row art fetches (design D7),
    // and the rows paint over the interaction state this render read. The
    // column's wiring is the one scaffold every list paints through (design
    // D14); Home paints no rail, so its rows fill the column themselves.
    let measure_library = library.clone();
    let scroll_library = library.clone();
    let art_library = library.clone();
    let paint_library = library.clone();
    let wiring = ListColumnWiring {
        rows: rows.as_ref(),
        view: scroll,
        attr: "home",
        list: PointerList::Home,
        padding: "8px 8px 8px 8px",
        on_measure: Callback::new(move |height: f32| measure_library.measure_home_list(height)),
        on_scroll: Callback::new(move |top: f32| scroll_library.scroll_home_list(top)),
        rows_in_view: Some(Callback::new(move |ids: Vec<String>| {
            art_library.report_rows_in_view(GuiRowArtScopeFrame::Home, ids);
        })),
    };

    let filter_library = library.clone();
    let accept_library = library.clone();
    // The header's Refresh button (gui-list-header-buttons design D7): Home
    // names no album id and the core reloads its content in place.
    let refresh_library = library.clone();
    // The header's facts (design D15): Home keeps its text title
    // (gui-library-header-service-marks design D5), the whole destination is
    // the default scope so it paints no label, and the `/` filter field
    // narrows it.
    let header = LibraryListHeaderProps {
        heading: LibraryListHeading::Title("Home".into()),
        label: String::new(),
        label_attr: None,
        collections: None,
        view: None,
        sort: None,
        on_refresh: Callback::new(move |()| refresh_library.refresh_library_list()),
        refreshing: carried.as_ref().is_some_and(|list| list.refreshing),
        tree: None,
        filter: filter.clone(),
        placeholder: "Filter home".to_owned(),
        aria_label: "Filter home".to_owned(),
        on_input: Callback::new(move |value: String| filter_library.set_home_filter(value)),
        on_accept: Callback::new(move |()| accept_library.accept_destination_filter()),
    };

    // The Home content has not landed yet (design D12), or it holds nothing to
    // play: one line per state.
    let notices = frame.map(|frame| ListFrameNoticesProps {
        loading: frame
            .loading
            .then(|| ListFrameNoticeLine::loading("data-library-home-loading")),
        empty: (!frame.loading && frame.rows.is_empty())
            .then(|| ListFrameNoticeLine::new("data-library-home-empty", "Nothing to play")),
        failed: None,
    });

    let paint_selected = detail.and_then(|detail| detail.selected.clone());
    library_list_column(
        &wiring,
        move |row: &HomeListRow| paint_home_row(row, &paint_library, paint_selected.as_ref()),
        header,
        notices,
        ListColumnBody::Shell,
    )
}

#[cfg(test)]
mod tests;
