//! TREE's collection row (`tree-accordion-library-roots` design D5): the
//! top-level row one Music collection paints above its own artist tree.
//!
//! The row is the base row with the open look and nothing of its own: no swatch,
//! no art, and no well, so the artist roots under an open collection keep their
//! own rail and their own leaf wells. Its open state reads at the title's own
//! tone and weight and at the chevron the branch rows paint, and its one control
//! is the toggle the base builds — the base arms no other hover control, no
//! menu, and no drag on this role (`role_offers_actions`).
//!
//! The row's rail is its own group's join: the open rail rises at the list's
//! left edge while the collection shows children, and the rows under it paint
//! the muted group rail.

use dioxus_native::prelude::*;

use crate::window::components::list::host::{
    ROW_DIVIDER_PX, ROW_GAP_PX, ROW_PADDING_PX, face_class, paints_actions, row_fill,
    row_host_style, row_markers, row_rails, tail_border,
};
use crate::window::components::list::row::LevelRow;
use crate::window::components::tree_row::TREE_ROW_FONT_PX;
use crate::window::theme::canvas_var;
use crate::window::truncate::{TextStyle, Truncate};

use super::TreeExtra;
use super::branch::{OPEN_TITLE_WEIGHT, REST_TITLE_WEIGHT, state_mark};

/// The collection row: the open look's title and chevron in the base row's box,
/// with the group's rail.
pub(super) fn collection(paint: &LevelRow<'_, TreeExtra>) -> Element {
    let row = paint.row;
    let state = paint.state;
    let subtree = paint.subtree;
    let handlers = paint.handlers;
    let mut reveal = paint.reveal;
    let actions = paint.actions.clone();
    let open = state.open == Some(true);

    // The row's fill (design D5): the top-level row's own precedence. It lives on
    // the host as `--row-fill`, so the row button and its hover control paint the
    // same fill.
    let fill = row_fill(state, false);

    // The row box (design D5): the base row's padding and divider, and the open
    // parent's gap where its own divider would sit.
    let divider = if subtree.shows_children {
        0.0
    } else {
        ROW_DIVIDER_PX
    };
    let border = tail_border(subtree);
    let row_style = format!(
        "height: 100%; box-sizing: border-box; padding: 0 {ROW_PADDING_PX}px; gap: {ROW_GAP_PX}px; border: 0; {border} border-radius: 0; text-align: left; font-size: {TREE_ROW_FONT_PX}px; cursor: pointer; background: var(--row-fill);"
    );

    // The open look (design D5): an open collection paints the brighter heading
    // tone at the open weight, as an open branch row does.
    let title_tone = canvas_var(if open { "heading" } else { "text" });
    let title_weight = if open {
        OPEN_TITLE_WEIGHT
    } else {
        REST_TITLE_WEIGHT
    };
    let title_css = format!("color: {title_tone}; font-weight: {title_weight};");
    let mark = row
        .expandable
        .then(|| state_mark(open, paints_actions(&row.hover_actions)));
    let rail = row_rails(row.role, row.depth, subtree.shows_children);
    let row_class = face_class(row.expandable);
    let press = handlers.press;
    let double = handlers.double;
    let context = handlers.context;
    rsx! {
        div {
            class: "row-hover-host row-hover-row",
            style: "{row_host_style(&fill, divider)}",
            button {
                "type": "button",
                class: "{row_class}",
                style: "{row_style}",
                onclick: move |event: MouseEvent| press.call(event),
                ondoubleclick: move |_| double.call(()),
                oncontextmenu: move |event: MouseEvent| context.call(event),
                onmounted: move |event: Event<MountedData>| reveal.set(Some(event)),
                ..row_markers(row, state),
                Truncate {
                    text: row.cells.title.clone(),
                    class: "min-w-0 flex-1",
                    css: title_css,
                    style: TextStyle::sans(TREE_ROW_FONT_PX, title_weight),
                    attrs: vec![Attribute::new("data-list-title", "", None, false)],
                }
                if let Some(mark) = mark {
                    {mark}
                }
                {rail}
            }
            {actions}
        }
    }
}
