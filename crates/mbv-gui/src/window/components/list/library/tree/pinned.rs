//! TREE's pinned rows (`tree-accordion-library-roots` design D3): the rows of
//! the open nodes a scrolled tree keeps at the top of its viewport. The rail's
//! scope (design D7) starts from the same first-row-in-view walk, so it lives
//! here too.
//!
//! The chain is data the tree already holds — the cached painted rows, their
//! layout, and the painted open facts — so the walk runs on each scroll tick
//! with no DOM measurement and no rebuild. [`pinned_chain`] and
//! [`rail_region`] are pure; the band that paints what it names, and the rail,
//! read them.

use std::collections::HashMap;

use dioxus_native::prelude::*;

use crate::bridge::frame::list::{GuiRowActionsFrame, GuiRowKey, GuiRowRole};
use crate::bridge::intent::GuiListAct;
use crate::window::components::list::host::{RowHandlers, SubtreeFacts, row_body, subtree_facts};
use crate::window::components::list::sink::RowSender;
use crate::window::components::list::viewport::{
    ListScroll, RowHeights, RowLayout, clamp_scroll_top_to, set_scroll_top, wheel_scroll_top,
};
use crate::window::components::list::{ListRow, RowFill, RowState};

use super::TreeExtra;

/// The painted rows the band keeps at the top for the scroll offset `top`, as
/// their indexes in `rows`, outermost first (design D3).
///
/// The band starts at the first painted row whose bottom edge is below `top`:
/// that row is the one the viewport's top edge covers, so its open ancestors are
/// the nodes the user has scrolled past. Each ancestor is the nearest earlier
/// painted row at its depth, and only an expandable row the tree painted open
/// counts. The walk keeps an ancestor only while its own top is above the band
/// the rows it already pinned fill — a band that grows by one row height per
/// pinned row — and runs from the outermost ancestor down, so one pass settles
/// it. A node whose last row the viewport has scrolled past is nobody's
/// ancestor, so its row drops.
///
/// Every pinned row is an ancestor of the row in view, so the walk steps back no
/// more than that row's depth, after one binary search for it.
pub(super) fn pinned_chain(
    rows: &[ListRow<GuiRowKey, TreeExtra>],
    open: &HashMap<GuiRowKey, bool>,
    layout: &RowLayout,
    top: f32,
) -> Vec<usize> {
    let Some(in_view) = first_row_below(layout, top) else {
        return Vec::new();
    };
    let mut innermost_first = ancestors_of(rows, open, in_view);
    innermost_first.reverse();
    let mut band = 0.0;
    let mut chain = Vec::with_capacity(innermost_first.len());
    for index in innermost_first {
        let Some((row_top, height)) = layout.span(index) else {
            break;
        };
        // The band has already covered this row, or the pointer cannot see it:
        // every deeper ancestor sits lower, so none of them pins either.
        if row_top >= top + band {
            break;
        }
        chain.push(index);
        band += height;
    }
    chain
}

/// The height the band covers above `key`'s row once a jump puts that row at the
/// viewport's top (design D3): the rows [`pinned_chain`] names for that offset,
/// each at the height its span paints, outermost first. The rail's jump subtracts
/// it, so its target lands below the band rather than under it. A key no row
/// carries covers nothing, as an offset with no ancestor in view does.
pub(super) fn pinned_band_height(
    rows: &[ListRow<GuiRowKey, TreeExtra>],
    open: &HashMap<GuiRowKey, bool>,
    layout: &RowLayout,
    key: &GuiRowKey,
) -> f32 {
    let Some(top) = rows
        .iter()
        .position(|row| &row.key == key)
        .and_then(|index| layout.span(index))
        .map(|(top, _)| top)
    else {
        return 0.0;
    };
    pinned_chain(rows, open, layout, top)
        .iter()
        .filter_map(|index| layout.span(*index))
        .map(|(_, height)| height)
        .sum()
}

/// The painted rows the letter rail covers (`tree-accordion-library-roots`
/// design D7): the region of the open collection the first row in view belongs
/// to, and every painted row for a tree that paints no collection row.
///
/// `None` means the list paints no rail: the frame has collection rows, and the
/// first row in view belongs to no open one. The first row in view is the row
/// [`pinned_chain`] starts from, and its collection is the nearest earlier-or-same
/// row at depth 0, where a Music frame puts them (design D5) — so an open
/// collection's own row being first in view is inside it, while a closed
/// collection's row is inside no collection at all. A collection's region runs
/// from its own row to the next depth-0 row, so a letter with no artist in the
/// collection is disabled and a press stays inside it.
pub(super) fn rail_region<'a>(
    rows: &'a [ListRow<GuiRowKey, TreeExtra>],
    open: &HashMap<GuiRowKey, bool>,
    layout: &RowLayout,
    top: f32,
) -> Option<&'a [ListRow<GuiRowKey, TreeExtra>]> {
    // A tree with no collection row has no scope to read: its rail covers the
    // rows it paints, as a name-sorted list's does.
    if !rows.iter().any(|row| row.role == GuiRowRole::Collection) {
        return Some(rows);
    }
    let in_view = first_row_below(layout, top)?;
    let collection = rows
        .get(..=in_view)?
        .iter()
        .rposition(|row| row.depth == 0)
        .map(|start| &rows[start..])?;
    let row = collection.first()?;
    if row.role != GuiRowRole::Collection || open.get(&row.key).copied() != Some(true) {
        return None;
    }
    let end = collection[1..]
        .iter()
        .position(|row| row.depth == 0)
        .map_or(collection.len(), |offset| offset + 1);
    Some(&collection[..end])
}

/// The painted open ancestors of the row at `index`, innermost first: one row at
/// each depth below the row's own, from the nearest earlier painted row at that
/// depth, and only while that row is expandable and open.
fn ancestors_of(
    rows: &[ListRow<GuiRowKey, TreeExtra>],
    open: &HashMap<GuiRowKey, bool>,
    index: usize,
) -> Vec<usize> {
    let mut ancestors = Vec::new();
    let mut want = rows.get(index).map_or(0, |row| row.depth);
    let mut cursor = index;
    while want > 0 && cursor > 0 {
        want -= 1;
        while cursor > 0 {
            cursor -= 1;
            let row = &rows[cursor];
            if row.depth == want {
                if row.expandable && open.get(&row.key).copied() == Some(true) {
                    ancestors.push(cursor);
                }
                break;
            }
            // No row of this depth paints above the cursor, so no row deeper
            // into the row in view has an ancestor either.
            if row.depth < want {
                return ancestors;
            }
        }
    }
    ancestors
}

/// The first painted row whose bottom edge is below `bound`, `None` once every
/// row ends above it. The bottom edges are non-decreasing in paint order — a
/// Thumbnails tile row's tiles share one display row — so one partition point
/// finds the row the top edge covers.
fn first_row_below(layout: &RowLayout, bound: f32) -> Option<usize> {
    let mut low = 0;
    let mut high = layout.len();
    while low < high {
        let middle = low + (high - low) / 2;
        if layout
            .span(middle)
            .is_some_and(|(top, height)| top + height > bound)
        {
            high = middle;
        } else {
            low = middle + 1;
        }
    }
    (low < layout.len()).then_some(low)
}

/// The band's inputs (design D3): the rows the tree paints with the layout over
/// them, the painted open facts, the heights they paint at, the scroll store and
/// the offset they are read at, the list's painted height, the sink the band's
/// press sends through, the window's pick, and the width of the rail beside the
/// viewport, which the band does not cover.
pub(super) struct BandWiring<'a> {
    /// The rows the tree paints, in paint order.
    pub rows: &'a [ListRow<GuiRowKey, TreeExtra>],
    /// The layout over those rows.
    pub layout: &'a RowLayout,
    /// The painted open fact of each row that opens.
    pub open: &'a HashMap<GuiRowKey, bool>,
    /// The heights the rows paint at.
    pub heights: RowHeights,
    /// The list's scroll position: the offset the chain is read at, and the
    /// measured viewport that a wheel and a press hold their offset inside.
    pub scroll: ListScroll,
    /// The list's painted height.
    pub total: f32,
    /// The list's scroll store, which the band's wheel and press write.
    pub store: Signal<ListScroll>,
    /// The list's sink: a pinned row's press sends its `Toggle` through it.
    pub sender: RowSender,
    /// The window's pick, which fills the row it names.
    pub pick: Option<GuiRowKey>,
    /// The band's own horizontal insets, in logical pixels: the scroller's
    /// padding at each side, plus the rail beyond the right one. They come from
    /// the values the scroller itself pads with, so a pinned row starts and ends
    /// where the same row does in the list and a letter stays pressable beside
    /// it.
    pub inset: (f32, f32),
}

/// The band over the list's first rows (`tree-accordion-library-roots` design
/// D3): the rows of the open path the viewport has scrolled past, painted at the
/// viewport's top with an opaque fill. It takes no layout space, so the list's
/// scroll range does not change.
///
/// The band is not inside the scroller, and Blitz sends a wheel event only up the
/// DOM ancestors, so the band moves the scroll store itself, by the distance the
/// scrollbar's track moves it. Each row paints through the row painter as its
/// list row does, wrapped in a press target alone: the band carries no region
/// mark and arms no hover control, so a right-click over it resolves to no
/// target.
pub(super) fn pinned_band(wiring: &BandWiring<'_>) -> Element {
    let reveal: Signal<Option<Event<MountedData>>> = use_signal(|| None);
    let chain = pinned_chain(
        wiring.rows,
        wiring.open,
        wiring.layout,
        wiring.scroll.scroll_top,
    );
    if chain.is_empty() {
        return rsx! {};
    }
    let store = wiring.store;
    let total = wiring.total;
    let view = wiring.scroll;
    let on_wheel = move |event: WheelEvent| {
        set_scroll_top(store, wheel_scroll_top(total, view, event.data().delta()));
    };
    // The rows above a pinned row are its own open ancestors, so the press
    // scrolls the row under the height they paint at (design D4).
    let mut above = 0.0;
    let mut band = Vec::with_capacity(chain.len());
    for index in chain {
        let row = &wiring.rows[index];
        let open = wiring.open.get(&row.key).copied();
        let height = wiring.heights.of(row);
        let top = wiring.layout.span(index).map_or(0.0, |(top, _)| top);
        band.push(rsx! {
            PinnedRow {
                row: row.clone(),
                state: RowState {
                    fill: if wiring.pick.as_ref() == Some(&row.key) {
                        RowFill::Selected
                    } else {
                        RowFill::Rest
                    },
                    cursor: false,
                    open,
                    carried: false,
                    drop_target: false,
                },
                subtree: subtree_facts(wiring.rows, index, open),
                height,
                top,
                above,
                store: wiring.store,
                total: wiring.total,
                view: wiring.scroll,
                sender: wiring.sender.clone(),
                reveal,
            }
        });
        above += height;
    }
    let (left, right) = wiring.inset;
    rsx! {
        div {
            "data-tree-pinned-band": "",
            // The band is absolute over the viewport's column, below the list's
            // own scrollbar and above the rows. Its left and right are the
            // scroller's own padding plus the rail, so its rows sit exactly where
            // the rows they stand in for sit.
            style: "position: absolute; top: 0; left: {left}px; right: {right}px; z-index: 1; background: var(--list-row-fill);",
            onwheel: on_wheel,
            for row in band {
                {row}
            }
        }
    }
}

/// One pinned row's props (design D3, D4): the row as its list row paints it,
/// where it sits in the painted rows and in the band, and the list facts its
/// press reads.
#[derive(Props, Debug, Clone, PartialEq)]
pub(super) struct PinnedRowProps {
    /// The row to paint.
    pub row: ListRow<GuiRowKey, TreeExtra>,
    /// The window's facts about it.
    pub state: RowState,
    /// What the rows' depths say about it.
    pub subtree: SubtreeFacts,
    /// The height it paints at, in logical pixels.
    pub height: f32,
    /// Its top edge in the painted rows, in logical pixels.
    pub top: f32,
    /// The height the band's rows above it paint at, in logical pixels.
    pub above: f32,
    /// The list's scroll store, which the press writes.
    pub store: Signal<ListScroll>,
    /// The list's painted height, which holds the press's offset in its range.
    pub total: f32,
    /// The list's scroll position, whose measured viewport the press holds its
    /// offset inside.
    pub view: ListScroll,
    /// The list's sink: the press sends its `Toggle` through it.
    pub sender: RowSender,
    /// The band's one cursor reveal: no pinned row is a cursor.
    pub reveal: Signal<Option<Event<MountedData>>>,
}

/// One pinned row (`tree-accordion-library-roots` design D3, D4): the row as the
/// list paints it, wrapped in the band's press target alone.
///
/// A press closes the node and puts its row under the pinned rows of its own open
/// ancestors; it sends no `Press`, so nothing is picked and the Hero stays. It
/// takes no double-click and no menu, and the band arms no drag.
#[component]
pub(super) fn PinnedRow(props: PinnedRowProps) -> Element {
    let PinnedRowProps {
        row,
        state,
        subtree,
        height,
        top,
        above,
        store,
        total,
        view,
        sender,
        reveal,
    } = props;
    let pressed = row.key.clone();
    let press = Callback::new(move |_event: MouseEvent| {
        // The act first, so the rows the close drops are already gone when the
        // list settles the row under its ancestors.
        sender.send(GuiListAct::Toggle(pressed.clone(), false));
        set_scroll_top(
            store,
            clamp_scroll_top_to(total, top - above, view.viewport_height),
        );
    });
    let handlers = RowHandlers {
        press,
        double: Callback::new(|()| {}),
        context: Callback::new(|_event: MouseEvent| {}),
    };
    // The band arms no hover control, so its row paints no hover swap either.
    let mut body_row = row;
    body_row.hover_actions = GuiRowActionsFrame {
        actions: Vec::new(),
        toggle: false,
    };
    let title = body_row.cells.title.clone();
    let body = row_body(&body_row, state, subtree, height, reveal, &handlers, None);
    rsx! {
        div {
            "data-tree-pinned": "{title}",
            style: "height: {height}px;",
            {body}
        }
    }
}
