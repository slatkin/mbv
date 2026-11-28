//! LIST BASE's row host (design D3, D6, D7): the one painter of a list row.
//!
//! The host paints every row a level's source carries, by the row's role — a
//! top-level or flat row (`Root`, and a `Leaf` at the top level), a nested
//! parent (`Branch`), a nested leaf (`Leaf` below the top level), a `Heading`, a
//! `Spacer`, and a `Field` draft row. It owns the cell layout (the art thumb,
//! the number, the title, the subtitle, the typed facts, and the trailing
//! text), the play mark through [`RowPlay`], the selection, marked, active, and
//! striped fills, the divider, and the tree guides. A level's own cells paint
//! through its [`RowExtra`], which the host composes inside the row.
//!
//! Every fact the host paints is data: the neutral row the core minted, the
//! window's [`RowState`] (design D11), and the two subtree facts the shell
//! derives from the rows — a row that closes an open subtree takes the divider
//! its parent gave up, and an open parent that shows children starts its own
//! guide. The host sends its acts through the level's [`RowSender`] as the
//! neutral intents of design D7: a press, an activation, a toggle, a menu
//! request, and a row action. No destination fact reaches it.
//!
//! The host paints no height: the row's `li` owns it (the viewport's
//! [`RowHeights`](super::viewport::RowHeights)), and the host fills it. The one
//! height it reads places an open parent's guide start.
//!
//! The row's hover is the stylesheet's: the host paints the `row-hover-host`,
//! `row-hover-row`, `row-hover-face`, and `row-hover-trail` hooks, and the
//! stylesheet reveals the hover controls on the host's `:hover` (design D3).
//! The controls paint through the shared `RowHoverActions` part in the frame's
//! action order. The row that is the list's cursor reveals itself through the
//! window's one cursor reveal.

mod cells;
mod guides;
mod hover_actions;
mod thumb;

#[cfg(test)]
mod tests;

use dioxus_native::prelude::*;

use crate::bridge::frame::list::{GuiRowActionsFrame, GuiRowKey, GuiRowRole};
use crate::bridge::intent::GuiPressMode;
use crate::window::components::cursor_reveal::cursor_reveal;
use crate::window::components::gesture::DragGesture;
use crate::window::components::list::private::RowPainter;
use crate::window::components::list::row::{LevelRow, RowFill, RowState};
use crate::window::components::list::sink::RowSender;
use crate::window::components::list::{ListRow, RowExtra};
use crate::window::components::play_mark::episode_progress;
use crate::window::components::play_mark::{PlayCluster, RowPlay};
use crate::window::components::tree_row::{
    LEAF_ROW_FONT_PX, LEAF_ROW_FONT_WEIGHT, TREE_ROW_FONT_PX,
};
use crate::window::input::f32_from_f64;
use crate::window::library::LIBRARY_ROW_TITLE_WEIGHT;
use crate::window::menu_anchor::MenuAnchor;
use crate::window::theme::canvas_var;

pub(super) use guides::{SubtreeFacts, subtree_facts};

use cells::{
    flat_title_block, leaf_title, number_cell, parent_title, parent_trail, plain_trail, trail_class,
};

/// The row box's left and right padding, in logical pixels (design D3).
const ROW_PADDING_PX: f32 = 8.0;

/// The divider width under a row, in logical pixels (design D3). The colour is
/// the `--list-row-divider` token.
const ROW_DIVIDER_PX: f32 = 1.0;

/// The gap between a top-level row's thumb and its text, in logical pixels.
const ROW_GAP_PX: f32 = 12.0;

/// The gap between a nested row's parts, in logical pixels.
const NESTED_GAP_PX: f32 = 8.0;

/// The selection's corner radius on a nested row, in logical pixels (design
/// D3): a top-level row keeps square corners.
const SELECTED_RADIUS_PX: f32 = 4.0;

/// One row's host: the row's neutral facts, the window's state, the two subtree
/// facts, the row's height, and the level's sender.
///
/// The host is a component, so its cursor reveal is a hook of the row's own
/// scope, never a hook of the shell's loop.
#[component]
pub(super) fn RowHost<Extra: RowExtra + RowPainter>(
    row: ListRow<GuiRowKey, Extra>,
    state: RowState,
    subtree: SubtreeFacts,
    height: f32,
    sender: RowSender,
    /// Whether the host paints the drag ghost's card rather than a row (design
    /// D9): the ghost keeps the base's look unless the level paints its own.
    #[props(default)]
    ghost: bool,
) -> Element {
    let reveal = cursor_reveal(state.cursor);
    match row.role {
        GuiRowRole::Spacer => spacer(),
        GuiRowRole::Heading => heading(&row.cells.title),
        GuiRowRole::Field => field(&row, subtree, height),
        GuiRowRole::Root | GuiRowRole::Branch | GuiRowRole::Leaf => {
            // The three acts and the hover controls, shared by the level's own
            // painter and the base's two (design D3, D7): one construction,
            // whichever painter the level names.
            let handlers = RowHandlers::new(&row, state, &sender);
            let actions = hover_actions::hover_actions(
                &row.hover_actions,
                &row.key,
                state.open.unwrap_or(false),
                &row.cells.title,
                &sender,
            );
            let paint = LevelRow {
                row: &row,
                state,
                height,
                handlers: &handlers,
                actions: actions.clone(),
                ghost,
            };
            match Extra::paint_row(&paint) {
                Some(painted) => painted,
                None if row.depth == 0 => {
                    flat(&row, state, subtree, height, reveal, &handlers, actions)
                }
                None => nested(&row, state, subtree, height, reveal, &handlers, actions),
            }
        }
    }
}

/// A spacer row: the gap the projection decided between two sections. It paints
/// no cell, no press, and no art.
fn spacer() -> Element {
    rsx! {
        div {
            style: "height: 100%;",
            "aria-hidden": "true",
            "data-list-row": "spacer",
        }
    }
}

/// A letter or section heading: the muted line the list paints between letter
/// groups or between the sections of a grouped body. It paints no press (design
/// D3). Its type look is the level's `--list-heading-*` token values (design
/// D10): the default is the letter heading's mono line, and a level whose
/// headings name sections sets the section values at its root.
fn heading(text: &str) -> Element {
    rsx! {
        div {
            class: "flex items-end",
            style: "height: 100%; padding: var(--list-heading-padding); font-family: var(--list-heading-family); font-size: var(--list-heading-size); font-weight: var(--list-heading-weight); letter-spacing: var(--list-heading-spacing); text-transform: var(--list-heading-transform); color: var(--list-heading-tone);",
            "data-list-row": "heading",
            "data-list-heading": "{text}",
            "{text}"
        }
    }
}

/// The draft field row: the box the level's FIELD BASE paints its input in. It
/// paints no cell, no press, and no hover control (design D3); the guide under
/// its parent crosses it while the parent shows children, and the level's own
/// cells — the input itself — paint inside the box.
fn field<Extra: RowExtra>(
    row: &ListRow<GuiRowKey, Extra>,
    subtree: SubtreeFacts,
    height: f32,
) -> Element {
    let inset = guides::inset(row.depth);
    let guide = guides::row_guides(GuiRowRole::Field, row.depth, height, subtree.shows_children);
    let input = row.extra.paint(&row.cells);
    rsx! {
        div {
            class: "relative flex",
            style: "height: 100%; padding: 4px {ROW_PADDING_PX}px 4px {inset}px;",
            "data-list-row": "field",
            {input}
            {guide}
        }
    }
}

/// A top-level or flat row (design D3): the art thumb, the title over its
/// subtitle and typed facts, the trailing text, and the row divider. A tree
/// parent paints none of its divider while it shows children, and starts its
/// guide under its thumb instead.
fn flat<Extra: RowExtra>(
    row: &ListRow<GuiRowKey, Extra>,
    state: RowState,
    subtree: SubtreeFacts,
    height: f32,
    reveal: Signal<Option<Event<MountedData>>>,
    handlers: &RowHandlers,
    actions: Option<Element>,
) -> Element {
    let divider = if subtree.shows_children {
        0.0
    } else {
        ROW_DIVIDER_PX
    };
    let fill = row_fill(state, false);
    let row_style = format!(
        "height: 100%; box-sizing: border-box; padding: 0 {ROW_PADDING_PX}px; gap: {ROW_GAP_PX}px; border: 0; border-bottom: {divider}px solid var(--list-row-divider); border-radius: 0; text-align: left; font-size: {TREE_ROW_FONT_PX}px; cursor: pointer; background: var(--row-fill);"
    );
    let row_class = face_class(row.expandable);
    let play = row.play.as_ref();
    let row_play = play.map(RowPlay::of_row);
    let (title_css, title_weight) =
        cells::title(play, &canvas_var("text"), LIBRARY_ROW_TITLE_WEIGHT);
    let subtitle_tone = row_play.map_or_else(
        || canvas_var("muted"),
        |play| play.secondary_tone().to_owned(),
    );
    let title = flat_title_block(&row.cells, &title_css, title_weight, &subtitle_tone);
    let mark = play.and_then(RowPlay::mark_of_row);
    let trail = {
        let tone = trail_tone(row_play);
        let class = trail_class(paints_actions(&row.hover_actions));
        let text_class = if row_play.is_some() {
            trail_class(false)
        } else {
            class
        };
        plain_trail(row.cells.trailing.as_ref(), &tone, text_class)
            .map(|text| cluster(row_play, mark, class, text))
    };
    let thumb = thumb::row_thumb(
        row.art.as_ref(),
        play.and_then(episode_progress).map(f32::from),
        row_play.and_then(RowPlay::thumb_opacity),
    );
    let guide = guides::row_guides(row.role, row.depth, height, subtree.shows_children);
    let extra = row.extra.paint(&row.cells);
    let mut reveal = reveal;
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
                {thumb}
                {title}
                if let Some(trail) = trail {
                    {trail}
                }
                {extra}
                {guide}
            }
            {actions}
        }
    }
}

/// A nested row (design D3): a `Branch` paints the nested parent look (a title
/// and a typed date), and a `Leaf` paints the nested leaf look (a number cell, a
/// mono title, and a runtime). A row that closes an open subtree paints the
/// divider its parent gave up; the guides follow the row's depth.
fn nested<Extra: RowExtra>(
    row: &ListRow<GuiRowKey, Extra>,
    state: RowState,
    subtree: SubtreeFacts,
    height: f32,
    reveal: Signal<Option<Event<MountedData>>>,
    handlers: &RowHandlers,
    actions: Option<Element>,
) -> Element {
    let parent = row.role == GuiRowRole::Branch;
    let divider = if subtree.tail { ROW_DIVIDER_PX } else { 0.0 };
    let fill = row_fill(state, true);
    let radius = if state.is_selected() {
        SELECTED_RADIUS_PX
    } else {
        0.0
    };
    let font_px = if parent {
        TREE_ROW_FONT_PX
    } else {
        LEAF_ROW_FONT_PX
    };
    let inset = guides::inset(row.depth);
    let border = if subtree.tail {
        format!("border-bottom: {ROW_DIVIDER_PX}px solid var(--list-row-divider);")
    } else {
        String::new()
    };
    let row_style = format!(
        "height: 100%; box-sizing: border-box; padding: 0 {ROW_PADDING_PX}px; padding-left: {inset}px; gap: {NESTED_GAP_PX}px; border: 0; {border} border-radius: {radius}px; text-align: left; font-size: {font_px}px; cursor: pointer; background: var(--row-fill);"
    );
    let row_class = face_class(row.expandable);
    let play = row.play.as_ref();
    let row_play = play.map(RowPlay::of_row);
    let level_tone = if parent {
        canvas_var("text")
    } else {
        canvas_var("muted")
    };
    let level_weight = if parent { 400.0 } else { LEAF_ROW_FONT_WEIGHT };
    let (title_css, title_weight) = cells::title(play, &level_tone, level_weight);
    let class = trail_class(paints_actions(&row.hover_actions));
    let text_class = if row_play.is_some() {
        trail_class(false)
    } else {
        class
    };
    let trail = if parent {
        parent_trail(
            row.cells.trailing.as_ref(),
            state.is_selected(),
            text_class,
            row_play.and_then(RowPlay::trail_tone),
        )
    } else {
        let tone = trail_tone(row_play);
        plain_trail(row.cells.trailing.as_ref(), &tone, text_class)
    };
    let trail = trail.map(|text| cluster(row_play, row_play, class, text));
    let body: Element = if parent {
        let title = parent_title(&row.cells, &title_css, title_weight);
        rsx! {
            {title}
        }
    } else {
        let number = number_cell(&row.cells);
        let title = leaf_title(&row.cells, &title_css, title_weight, play.is_some());
        rsx! {
            {number}
            {title}
        }
    };
    let guide = guides::row_guides(row.role, row.depth, height, subtree.shows_children);
    let extra = row.extra.paint(&row.cells);
    let mut reveal = reveal;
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
                {body}
                if let Some(trail) = trail {
                    {trail}
                }
                {extra}
                {guide}
            }
            {actions}
        }
    }
}

/// The row's acts (design D7): a press, a double-click, and a right-press. A
/// tree parent's double-click toggles it; every other row's activates it. A
/// right-press picks the row as a press does and opens its menu, which the core
/// resolves — the window keeps the pointer point the popover paints at, because
/// the core never sees a coordinate.
#[derive(Clone, Debug)]
pub struct RowHandlers {
    /// The row's press: it picks the row, in the selection the click's
    /// modifiers request.
    pub press: Callback<MouseEvent>,
    /// The row's double-click: the toggle of a tree parent, or the activation.
    pub double: Callback<()>,
    /// The row's right-press: it opens the row's menu, which the core resolves.
    pub context: Callback<MouseEvent>,
}

impl RowHandlers {
    /// The row's three acts, each stamped with the list and the core's row key.
    pub fn new<Extra: RowExtra>(
        row: &ListRow<GuiRowKey, Extra>,
        state: RowState,
        sender: &RowSender,
    ) -> Self {
        let key = row.key.clone();
        let open = state.open.unwrap_or(false);
        let expandable = row.expandable;
        let double_key = key.clone();
        let double_sender = sender.clone();
        let context_sender = sender.clone();
        let anchor = try_consume_context::<MenuAnchor>();
        Self {
            press: press(sender, key.clone()),
            double: Callback::new(move |()| {
                let act = if expandable {
                    crate::bridge::intent::GuiListAct::Toggle(double_key.clone(), !open)
                } else {
                    crate::bridge::intent::GuiListAct::Activate(double_key.clone())
                };
                double_sender.send(act);
            }),
            context: Callback::new(move |event: MouseEvent| {
                event.prevent_default();
                // A right-press picks the row first, as the row part's
                // context press does, so the Hero follows the pressed row.
                context_sender.send(crate::bridge::intent::GuiListAct::Press(key.clone()));
                let coordinates = event.client_coordinates();
                if let Some(anchor) = anchor {
                    anchor.open(f32_from_f64(coordinates.x), f32_from_f64(coordinates.y));
                }
                context_sender.send(crate::bridge::intent::GuiListAct::Menu(key.clone()));
            }),
        }
    }
}

/// The row's press callback: it sends `Press` for the row's key, with the
/// selection the click's modifiers request.
fn press(sender: &RowSender, key: GuiRowKey) -> Callback<MouseEvent> {
    let sender = sender.clone();
    // A drag's release raises a click too, and that click is the drag's, not a
    // press on the row it ends over (design D9): the window's gesture records
    // the release, and the row sends nothing for it. A list painted outside a
    // tree that provides the gesture has no drag to hold back.
    let gesture = try_consume_context::<DragGesture>();
    Callback::new(move |event: MouseEvent| {
        if gesture.is_some_and(|gesture| gesture.took_release()) {
            return;
        }
        sender.send_press(key.clone(), press_mode(event.modifiers()));
    })
}

/// The selection a click's modifiers request (design D7): Ctrl toggles the
/// row's mark, Shift extends the selection, and a bare click selects. Ctrl wins
/// when both are held, as the TUI's click recognizer decides.
fn press_mode(modifiers: Modifiers) -> GuiPressMode {
    if modifiers.contains(Modifiers::CONTROL) {
        GuiPressMode::Toggle
    } else if modifiers.contains(Modifiers::SHIFT) {
        GuiPressMode::Range
    } else {
        GuiPressMode::Plain
    }
}

/// The row's painted markers: its role, its open state as a tree parent, and a
/// selection mark while the selection holds it. They name the row type in the
/// painted structure; the pointer marker on the list item names the row's key.
fn row_markers<Extra: RowExtra>(
    row: &ListRow<GuiRowKey, Extra>,
    state: RowState,
) -> Vec<Attribute> {
    let mut attrs = vec![Attribute::new(
        "data-list-row",
        role_name(row.role),
        None,
        false,
    )];
    if let Some(open) = state.open {
        attrs.push(Attribute::new(
            "aria-expanded",
            if open { "true" } else { "false" },
            None,
            false,
        ));
    }
    if state.is_selected() {
        attrs.push(Attribute::new("data-list-selected", "", None, false));
    }
    attrs
}

/// The role's word in the painted structure.
pub(super) fn role_name(role: GuiRowRole) -> &'static str {
    match role {
        GuiRowRole::Root => "root",
        GuiRowRole::Branch => "branch",
        GuiRowRole::Leaf => "leaf",
        GuiRowRole::Heading => "heading",
        GuiRowRole::Spacer => "spacer",
        GuiRowRole::Field => "field",
    }
}

/// The row button's classes: the hover face, and the clipping the pair of the
/// row's own semantics needs.
fn face_class(expandable: bool) -> &'static str {
    if expandable {
        "row-hover-face relative flex w-full items-center"
    } else {
        "row-hover-face relative flex w-full items-center overflow-hidden"
    }
}

/// Whether the row paints hover controls: any action or the toggle.
fn paints_actions(actions: &GuiRowActionsFrame) -> bool {
    !actions.actions.is_empty() || actions.toggle
}

/// The host box's style: the row's fill as `--row-fill`, which the row button
/// and the hover controls' cover both read, and the divider's width as
/// `--row-divider`, which the cover stops above.
pub(super) fn row_host_style(fill: &str, divider_px: f32) -> String {
    format!("height: 100%; --row-fill: {fill}; --row-divider: {divider_px}px;")
}

/// The row's fill (design D3, D10): the active fill, then the selection or the
/// mark, then the stripe, then the level's rest fill. The level changes the
/// values of the four tokens at its root; the mechanic stays here.
pub(super) fn row_fill(state: RowState, nested: bool) -> String {
    match state.fill {
        RowFill::Active => "var(--list-row-fill-active)".to_owned(),
        RowFill::Selected | RowFill::Marked => "var(--list-row-fill-selected)".to_owned(),
        RowFill::Striped => "var(--list-row-fill-striped)".to_owned(),
        RowFill::Rest if nested => "var(--list-row-fill-nested)".to_owned(),
        RowFill::Rest => "var(--list-row-fill)".to_owned(),
    }
}

/// The trailing text's tone (design D3, D4): the play state's trail tone on a
/// played row, the muted tone otherwise.
fn trail_tone(play: Option<RowPlay>) -> String {
    play.and_then(RowPlay::trail_tone)
        .map_or_else(|| canvas_var("muted"), str::to_owned)
}

/// The row's trailing end (design D3): a row that carries a play state paints
/// the one trailing cluster — the mark, then the trailing text — and the
/// cluster carries the hover swap, so the mark and the text hide together while
/// the hover controls show. A row that carries no play state keeps the bare
/// trailing text. `mark` is the mark the row paints, `None` while the row paints
/// its own progress run in the mark's slot.
fn cluster(
    play: Option<RowPlay>,
    mark: Option<RowPlay>,
    class: &'static str,
    text: Element,
) -> Element {
    match play {
        Some(_) => rsx! {
            PlayCluster { class, play: mark, {text} }
        },
        None => text,
    }
}
