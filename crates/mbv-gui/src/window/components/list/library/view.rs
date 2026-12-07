//! LIBRARY LIST's view (design D1, D2, D4, D6, D7, D10, D11): the level's one
//! entry, over one neutral frame.
//!
//! The view builds the list's data — its filtered rows, its heights, its rail,
//! its notice, its sink — and paints the base's viewport with it, the rail
//! beside the scroller, and the header band above both. The scroll position,
//! the filter text, the pick, and the open nodes come from the window's list
//! map, and the three DOM reports go back into it: the measured viewport, the
//! native offset, and the rows in view (which the base sends to the core as the
//! row art scope's report, design D6).
//!
//! The level's look is a value at this root (design D10): a lettered list keeps
//! the base's letter-heading tokens, and a list whose headings are section names
//! paints the section tokens, which is the look Home's headings paint today. The
//! rail's tokens are the level's own. No colour, size, or radius is named
//! outside a token.

use std::sync::Arc;

use dioxus_native::prelude::*;

use crate::bridge::frame::list::{GuiListFrame, GuiRowKey};
use crate::bridge::intent::{GuiListAct, GuiListHeaderAct, GuiListIntent};
use crate::window::channel::CoreLink;
use crate::window::components::list::library::grid::library_rows;
use crate::window::components::list::library::header::library_list_header;
use crate::window::components::list::library::heights::library_heights;
use crate::window::components::list::library::rail::LibraryLetterRail;
use crate::window::components::list::library::rows::rail_entries;
use crate::window::components::list::library::source::{LibraryListSource, painted_pick};
use crate::window::components::list::viewport::{
    ViewportWiring, list_viewport, reset_scroll_top, use_list_rows,
};
use crate::window::components::list::{ListRow, ListSink};
use crate::window::list_states::{ListStates, PaintedLayout};
use crate::window::sections::SectionRef;

/// The scroller's padding inside a list that paints a rail, and inside one that
/// paints none: a rail list keeps its rows off the rail's edge alone, and a list
/// with no rail keeps them off both.
pub(super) const RAIL_PADDING: &str = "8px 0 8px 8px";
pub(super) const SHELL_PADDING: &str = "8px 8px 8px 8px";

/// The shell's padding, in logical pixels, at each of its sides: the value
/// [`SHELL_PADDING`] spells in CSS, in the one place a reader can add it up.
pub(super) const SHELL_PADDING_PX: f32 = 8.0;

/// The row width a list's scroller leaves, in logical pixels, from the width
/// the shell measured: the scroller's own horizontal padding comes off, because
/// the row inside it spends no padding of its own for the fit to reserve
/// (gui-library-first-layout design D8). A rail list pads its rows off the rail
/// edge alone — the rail is painted outside the scroller, so its right side
/// takes none — and a list with no rail pads both sides.
#[must_use]
pub(super) fn row_width(measured: f32, lettered: bool) -> f32 {
    let horizontal = if lettered {
        SHELL_PADDING_PX
    } else {
        2.0 * SHELL_PADDING_PX
    };
    (measured - horizontal).max(0.0)
}

/// The section-heading look a list whose frame carries no rail paints: the
/// heading cells' type values, which the base's heading reads (design D10).
pub(super) const SECTION_HEADING_TOKENS: &str = "--list-heading-padding: 0 8px 4px; --list-heading-family: inherit; --list-heading-weight: 600; --list-heading-spacing: 0.06em; --list-heading-transform: uppercase; --list-heading-tone: var(--canvas-muted);";

/// The height a list's painted content takes when nothing caps it (task 6.4c):
/// its one notice line, its rows at the level's heights, and the shell's
/// padding. A consumer that shows a list in a card sizes the card to this
/// height, so the card holds the rows it painted and the list's own scroller
/// holds the rest — the Search results dropdown's rule, which paints a list in
/// the dropdown instead of a scroller of its own. A Thumbnails list's heights
/// come from its measured width ([`grid`](super::grid)), which this rule holds
/// none of, so it sizes no Thumbnails list; the lists it sizes offer no List
/// layout.
#[must_use]
pub fn library_list_content_height(frame: &GuiListFrame) -> f32 {
    let heights = library_heights(frame);
    let rows: f32 = frame.rows.iter().map(|row| heights.height(row.role)).sum();
    let notice = frame
        .notice
        .as_ref()
        .map_or(0.0, |_| super::super::notice::NOTICE_HEIGHT_PX);
    notice + rows + 2.0 * SHELL_PADDING_PX
}

/// One Library destination's list (design D1, D4): the header band, the rows
/// over native scroll, and the letter rail where the frame carries one.
#[component]
pub fn LibraryListView(section: SectionRef<GuiListFrame>) -> Element {
    let states = consume_context::<ListStates>();
    let link = consume_context::<CoreLink>();
    let frame = &*section;
    let id = frame.id.clone();
    let state = states.state(&id);
    let heights = library_heights(frame);
    let lettered = frame.letters.is_some();

    // The list's acts (design D7): every row and control sends one act for this
    // list, so no painter names a destination. A sort reorders the whole list,
    // so the list returns to its first row as the old painters did
    // (gui-flat-list-sort design D7): the offset is the window's own (design
    // D11), and the rows are the core's.
    // Every callback here is the scope's one (`use_callback`): a plain
    // `Callback::new` registers a new entry with the scope owner per render and
    // frees it only when the scope drops, so a re-rendering view would leak one
    // per render.
    let send = use_callback({
        let link = CoreLink::clone(&link);
        let id = id.clone();
        let sort_states = states.clone();
        let sort_id = id.clone();
        move |act: GuiListAct| {
            if matches!(act, GuiListAct::Header(GuiListHeaderAct::Sort(_))) {
                reset_scroll_top(sort_states.store(&sort_id));
            }
            link.list(GuiListIntent::new(id.clone(), act));
        }
    });
    // The window writes the row its own press picked (design D11): the measure
    // scrolls the pressed row into view. The fill itself is the core's pick,
    // which the frame carries (design D6), so the act still goes to the core
    // and the next frame moves the fill with the Hero.
    let on_intent = use_callback({
        let link = CoreLink::clone(&link);
        let pick_states = states.clone();
        let pick_id = id.clone();
        move |intent: GuiListIntent| {
            if let GuiListAct::Press(key) = &intent.act {
                pick_states.select(&pick_id, Some(key.clone()));
            }
            link.list(intent);
        }
    });
    let key_row = use_callback(|key: GuiRowKey| key);
    let sink = ListSink::new(id.clone(), on_intent, key_row);

    // The painted rows and the rail over them (design D6, D11): the frame's
    // rows, narrowed by the list's filter text. Both are a function of the
    // frame's revision and the filter, so a scroll — which re-renders this view
    // through the list map — paints the rows that revision already built.
    // The row width the columns fit into (design D8): the scroller's measured
    // border box less its horizontal padding, so a width change rebuilds the
    // row model in the next frame. A Thumbnails list reads the same width for
    // its grid (design D9): its rows are display rows, and a display row states
    // its own height from that width.
    let rows_width = row_width(states.scroll(&id).viewport_width, lettered);
    let cached = use_list_rows(
        (
            SectionRef::clone(&section),
            state.filter.clone(),
            rows_width,
        ),
        heights,
        None,
        || library_rows(frame, &state.filter, rows_width),
    );
    let rows: Arc<[ListRow<GuiRowKey, ()>]> = Arc::clone(&cached.rows);
    // The painted facts the window's movement keys measure against (design D3):
    // a flat list has no open facts, so the key step reads the layout alone.
    states.publish_painted(
        &id,
        PaintedLayout {
            layout: cached.layout.clone(),
            open: None,
        },
    );
    let source = LibraryListSource::new(
        id.clone(),
        Arc::clone(&rows),
        frame.notice.clone(),
        painted_pick(frame, &state),
        state.clone(),
        lettered,
        sink,
    );

    // The three DOM reports (design D11): the measured viewport, the native
    // offset, and the rows in view.
    let measure_states = states.clone();
    let measure_id = id.clone();
    let measure_rows = Arc::clone(&rows);
    let measure_layout = cached.layout.clone();
    let selected = state.selected.clone();
    let on_measure = use_callback(move |(width, height): (f32, f32)| {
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
    let on_scroll = use_callback(move |top: f32| {
        scroll_states.set_scroll(&scroll_id, total, top);
    });
    // Whether the rows report their art set (gui-delineated-rows design D7): a
    // list whose rows paint a thumb fetches it, and a list whose rows paint none
    // — the Search results — reports nothing, so the core is asked for no art
    // it would never paint.
    let reports_art = frame.rows.iter().any(|row| row.art.is_some());
    let wiring = ViewportWiring {
        source: &source,
        cached: &cached,
        heights,
        scroll: states.scroll(&id),
        store: states.store(&id),
        padding: if lettered {
            RAIL_PADDING
        } else {
            SHELL_PADDING
        },
        on_measure,
        on_scroll,
        report_rows_in_view: reports_art,
    };

    // The rail (design D6): a name-sorted list's letters, each anchored on its
    // first painted row; a press scrolls that row into view. The jump is the
    // scope's callback whether or not the frame carries letters, so the hook
    // order stays fixed across a list that gains them.
    let jump_states = states.clone();
    let jump_id = id.clone();
    let jump_rows = Arc::clone(&rows);
    let jump_layout = cached.layout.clone();
    let jump = use_callback(move |key: GuiRowKey| {
        jump_states.reveal(&jump_id, &jump_rows, &jump_layout, &key);
    });
    let rail = frame.letters.as_ref().map(|letters| {
        let entries = rail_entries(&rows, letters, frame.header.layout.unwrap_or_default());
        (!entries.is_empty()).then(|| {
            rsx! {
                LibraryLetterRail {
                    letters: entries,
                    jump,
                }
            }
        })
    });
    let rail = rail.flatten();

    // The base or the rail, inside the row that holds both.
    let shell = rsx! {
        div {
            class: "flex min-h-0 flex-1",
            style: "overflow: hidden;",
            {list_viewport(&wiring)}
            {rail}
        }
    };

    let tokens = if lettered { "" } else { SECTION_HEADING_TOKENS };
    rsx! {
        div {
            class: "flex min-h-0 min-w-0 flex-1 flex-col",
            style: "{tokens}",
            "data-library-list": "",
            {library_list_header(frame, &state, &states, send)}
            {shell}
        }
    }
}
