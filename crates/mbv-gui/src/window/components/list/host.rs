//! LIST BASE's row host (design D3, D6, D7): the one painter of a list row.
//!
//! The host paints every row a level's source carries. A `Spacer`, a `Field`
//! draft row, and a `Heading` that opens nothing paint the base's box. Every
//! other role is a row the level paints — and an expandable `Heading` with
//! them, because it heads a section (change `artist-page-album-sections` design
//! D6): the host builds the row's acts, hover controls, and paint facts, and
//! asks the level's [`RowPainter::paint_row`]; a level that names no painter
//! paints the shared flat body. The host owns the cell layout (the art
//! thumb, the number, the title, the subtitle, the typed facts, and the
//! trailing text), the play mark through [`RowPlay`], the selection, marked,
//! active, and striped fills, the hover, and the acts. It owns no tree look:
//! the tree level paints its rows through its own painter. A flat row takes the
//! tree root row's style — its insets, no divider, and its trailing meta — so a
//! Library row reads the same on every screen, and only the row's List layout
//! sets its height, its art box, and its description line.
//!
//! A level's own cells paint through its [`RowExtra`], which the host composes
//! inside the row.
//!
//! The row's art box and its description line follow the row's own List layout
//! fact (gui-library-first-layout design D9): a Large row paints a media-shaped
//! art box and one description line under the title block's content, and a
//! Compact row paints the 72 × 40 box and no line. The host reads the fact; it
//! never infers a layout from the row's shape.
//!
//! Every fact the host paints is data: the neutral row the core minted and the
//! window's [`RowState`] (design D11). The host sends its acts through the
//! level's [`RowSender`] as the neutral intents of design D7: a press, an
//! activation, a toggle, a menu request, and a row action. No destination fact
//! reaches it.
//!
//! The host paints no height: the row's `li` owns it (the viewport's
//! [`RowHeights`](super::viewport::RowHeights)), and the host fills it.
//!
//! The row's hover is the stylesheet's: the host paints the `row-hover-host`,
//! `row-hover-row`, `row-hover-face`, and `row-hover-trail` hooks, and the
//! stylesheet reveals the hover controls on the host's `:hover` (design D3).
//! The controls paint through the shared `RowHoverActions` part in the frame's
//! action order. The row that is the list's cursor reveals itself through the
//! window's one cursor reveal.

mod cells;
mod hover_actions;
mod thumb;
mod tile;

#[cfg(test)]
mod tests;

use dioxus_native::prelude::*;

use crate::bridge::frame::list::{GuiRowActionsFrame, GuiRowKey, GuiRowRole};
use crate::bridge::intent::GuiPressMode;
use crate::gui_core::GuiListLayout;
use crate::window::components::cursor_reveal::cursor_reveal;
use crate::window::components::gesture::DragGesture;
use crate::window::components::list::private::RowPainter;
use crate::window::components::list::row::{
    LevelRow, RowFill, RowState, role_name, role_offers_actions,
};
use crate::window::components::list::sink::RowSender;
use crate::window::components::list::{ListRow, RowExtra};
use crate::window::components::play_mark::episode_progress;
use crate::window::components::play_mark::{PlayCluster, RowPlay};
use crate::window::components::row_hover_actions::HoverActionsLook;
use crate::window::input::f32_from_f64;
use crate::window::library::LIBRARY_ROW_TITLE_WEIGHT;
use crate::window::menu_anchor::MenuAnchor;
use crate::window::theme::{EfToken, canvas_var, ef_var};
use crate::window::tokens::TypeRole;

// The shared parts a level's own painter reads: the cell layouts, the hover
// controls, and the art box's icon.
pub(super) use cells::{
    fact_cell, flat_title_block, leaf_title, plain_trail, row_ink, title, title_role, trail_class,
    trail_width,
};
pub(super) use hover_actions::hover_actions;
pub(super) use thumb::{TREE_THUMB_WIDTH_PX, media_of, thumb_icon, thumb_width, tree_row_thumb};

/// The row box's left and right padding, in logical pixels (design D3; change
/// `tree-list-visual-hierarchy` design D2): the one inset a flat row, a tree's
/// depth-0 root, and a band's label start at.
pub(super) const ROW_PADDING_PX: f32 = 14.0;

/// The divider width under a row, in logical pixels (design D3). The colour is
/// the `--list-row-divider` token.
pub(super) const ROW_DIVIDER_PX: f32 = 1.0;

/// The gap between a top-level row's thumb and its text, in logical pixels.
pub(super) const ROW_GAP_PX: f32 = 12.0;

/// The width a top-level row's title keeps beside its Fact columns, in logical
/// pixels (gui-library-first-layout design D8): the title's share of the row
/// while a Description column takes the rest, and the title's minimum in the
/// row width a destination's columns fit into.
pub(super) const TITLE_MINIMUM_PX: f32 = 200.0;

/// One row's host: the row's neutral facts, the window's state, the row's
/// height, and the level's sender.
///
/// The host is a component, so its cursor reveal is a hook of the row's own
/// scope, never a hook of the shell's loop.
#[component]
pub(super) fn RowHost<Extra: RowExtra + RowPainter>(
    row: ListRow<GuiRowKey, Extra>,
    state: RowState,
    height: f32,
    sender: RowSender,
) -> Element {
    let reveal = cursor_reveal(state.cursor);
    match row.role {
        GuiRowRole::Spacer => spacer(),
        // A heading that opens nothing paints the base's muted line. An
        // expandable heading heads a section, so the level paints it through
        // its own `paint_row` hook: the artist page's album header opens and
        // closes its section, and sends no list act (change
        // `artist-page-album-sections` design D6).
        GuiRowRole::Heading if !row.expandable => heading(&row.cells.title),
        GuiRowRole::Field => field(&row),
        // Every other role is a row that takes a press: the level paints it
        // through its painter, and the shared flat body paints the row of a
        // level that names no painter (gui-tree-row-neutral-heights D3).
        _ => {
            // The three acts and the hover controls, shared by the level's own
            // painter and the base's two (design D3, D7): one construction,
            // whichever painter the level names.
            let handlers = RowHandlers::new(&row, state, &sender);
            let actions = hover_actions::hover_actions(
                &row.hover_actions,
                row.role,
                &row.key,
                state.open.unwrap_or(false),
                &row.cells.title,
                &sender,
                HoverActionsLook::Row,
            );
            row_body(&row, state, height, reveal, &handlers, actions)
        }
    }
}

/// One row's look, painted for the acts `handlers` carries and the hover controls
/// `actions` (design D3): the level's own painter when it names one, else the
/// base's tile or its flat body. The row host builds the acts and the controls
/// from the level's facts and calls this; a caller that arms no other gesture
/// brings its own (`tree-accordion-library-roots` design D3: a pinned band's row,
/// which takes a press alone and paints no hover control).
pub(super) fn row_body<Extra: RowExtra + RowPainter>(
    row: &ListRow<GuiRowKey, Extra>,
    state: RowState,
    height: f32,
    reveal: Signal<Option<Event<MountedData>>>,
    handlers: &RowHandlers,
    actions: Option<Element>,
) -> Element {
    let paint = LevelRow {
        row,
        state,
        height,
        handlers,
        actions: actions.clone(),
        reveal,
    };
    match Extra::paint_row(&paint) {
        Some(painted) => painted,
        // A Thumbnails tile paints the base's tile look (design D9): the art
        // box in the item's shape, the title band beneath it, and the row's
        // mark, so a level names no tile painter.
        None => match row.tile {
            Some(tile_box) => tile::tile(&paint, tile_box),
            None => flat(row, state, reveal, handlers, actions),
        },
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
pub(super) fn heading(text: &str) -> Element {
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
/// paints no cell, no press, and no hover control (design D3), and the level's
/// own cells — the input itself — paint inside the box.
fn field<Extra: RowExtra>(row: &ListRow<GuiRowKey, Extra>) -> Element {
    let input = row.extra.paint(&row.cells);
    rsx! {
        div {
            class: "relative flex",
            style: "height: 100%; padding: 4px {ROW_PADDING_PX}px;",
            "data-list-row": "field",
            {input}
        }
    }
}

/// A flat row (design D3, D8): the art thumb, the title over its subtitle and
/// typed facts, the Fact columns the level's fit gave it, and the trailing end
/// with the play mark's one place. It paints the tree root row's style: no
/// divider, the shared inset, and the tree's trailing meta, so a flat list and
/// a tree list read as one surface (user request 2026-12-14).
fn flat<Extra: RowExtra>(
    row: &ListRow<GuiRowKey, Extra>,
    state: RowState,
    reveal: Signal<Option<Event<MountedData>>>,
    handlers: &RowHandlers,
    actions: Option<Element>,
) -> Element {
    let fill = row_fill(state, false);
    let row_style = format!(
        "height: 100%; box-sizing: border-box; padding: 0 {ROW_PADDING_PX}px; gap: {ROW_GAP_PX}px; border: 0; border-radius: 0; text-align: left; {} cursor: pointer; background: var(--row-fill);",
        TypeRole::BodyMedium.css()
    );
    let row_class = face_class(row.expandable);
    let play = row.play.as_ref();
    let row_play = play.map(RowPlay::of_row);
    // The window's selection of the row: a selected row paints its text in the
    // primary one, because the selection's blue fill drops every grey and every
    // data-type hue under 4.5:1 (design D3 of `gui-ui-refresh`).
    let selected = state.is_selected();
    let (title_css, title_weight) = cells::title(
        play,
        &canvas_var("text"),
        LIBRARY_ROW_TITLE_WEIGHT,
        selected,
    );
    let subtitle_tone = row_play.map_or_else(
        || canvas_var("muted"),
        |play| play.secondary_tone().to_owned(),
    );
    // The title block gives up its flexing while a Description column takes the
    // row's remaining width (gui-library-first-layout design D8): it keeps its
    // own minimum as a basis instead, so the description truly takes the rest.
    let description_column = row
        .fact_columns
        .iter()
        .any(|cell| cell.column.is_flexible());
    let title_basis = description_column.then_some(TITLE_MINIMUM_PX);
    // The Large layout's description line (gui-library-first-layout design D9):
    // one line under the title block's content, on a Large item row that carries
    // a description, and on no other row. The layout is the row's own fact, so
    // the line never follows a description alone.
    let description = (row.layout == GuiListLayout::Large)
        .then_some(row.description.as_deref())
        .flatten()
        .filter(|text| !text.is_empty());
    let title = flat_title_block(
        &row.cells,
        &title_css,
        title_weight,
        &subtitle_tone,
        title_basis,
        description,
        selected,
    );
    let mark = play.and_then(RowPlay::mark_of_row);
    // The trailing text steps aside only for the controls that cover it (design
    // D3): a row whose only control is its toggle — a Shows section row — keeps
    // its count in view, and the toggle sits clear of it (the `--row-hover-end`
    // inset below).
    let covered = !row.hover_actions.actions.is_empty();
    let trail = {
        let tone = trail_tone(row_play, selected);
        let class = trail_class(covered);
        let text_class = if row_play.is_some() {
            trail_class(false)
        } else {
            class
        };
        let text = plain_trail(row.cells.trailing.as_ref(), tone, text_class);
        cluster(row_play, mark, class, text)
    };
    let thumb = thumb::row_thumb(
        row.art.as_ref(),
        row.layout,
        play.and_then(episode_progress).map(f32::from),
        row_play.and_then(RowPlay::thumb_opacity),
    );
    let extra = row.extra.paint(&row.cells);
    let host_style = match toggle_hover_end(row) {
        Some(end) => format!("{} --row-hover-end: {end}px;", row_host_style(&fill, 0.0)),
        None => row_host_style(&fill, 0.0),
    };
    let mut reveal = reveal;
    let press = handlers.press;
    let double = handlers.double;
    let context = handlers.context;
    rsx! {
        div {
            class: "row-hover-host row-hover-row",
            style: "{host_style}",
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
                // The visible Fact columns, in the destination's order: every
                // one paints its box, so a list's columns align down its rows
                // (gui-library-first-layout design D8).
                for cell in row.fact_columns.iter() {
                    {cells::fact_cell(cell, selected)}
                }
                if let Some(trail) = trail {
                    {trail}
                }
                {extra}
            }
            {actions}
        }
    }
}

/// The row's acts (design D7): a press, a double-click, and a right-press. A
/// tree parent's double-click toggles it; every other row's activates it. A
/// right-press picks the row as a press does and opens its menu, which the core
/// resolves — the window keeps the pointer point the popover paints at, because
/// the core never sees a coordinate. A collection row's right-press is no
/// gesture at all: it opens no menu (design D5).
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
        Self::of_row(row.key.clone(), row.role, row.expandable, state, sender)
    }

    /// The row's three acts from the row's own facts (design D7): the constructor
    /// a painter that holds the neutral row and no [`ListRow`] uses — the summary
    /// panel's cards paint the frame's row directly.
    pub fn of_row(
        key: GuiRowKey,
        role: GuiRowRole,
        expandable: bool,
        state: RowState,
        sender: &RowSender,
    ) -> Self {
        let open = state.open.unwrap_or(false);
        let offers_menu = role_offers_actions(role);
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
                // A collection row opens no menu (design D5): the right-press
                // picks nothing and opens nothing.
                if !offers_menu {
                    return;
                }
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

/// The row's painted markers: its role, its open state as a tree parent, a
/// selection mark while the selection holds it, the carried mark while the
/// armed drag carries it, and the drop-target mark while an `Onto` drag
/// hovers the group the row belongs to (gui-native-drag-and-drop design D7).
/// They name the row type in the painted structure; the pointer marker on the
/// list item names the row's key.
pub(super) fn row_markers<Extra: RowExtra>(
    row: &ListRow<GuiRowKey, Extra>,
    state: RowState,
) -> Vec<Attribute> {
    role_markers(row.role, state)
}

/// The markers of a row of `role` (design D3): a painter that holds the neutral
/// row and no [`ListRow`] — the summary panel's cards — names its role here.
pub(super) fn role_markers(role: GuiRowRole, state: RowState) -> Vec<Attribute> {
    let mut attrs = vec![Attribute::new(
        "data-list-row",
        role_name(role),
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
    if state.carried {
        attrs.push(Attribute::new("data-list-carried", "", None, false));
    }
    if state.drop_target {
        attrs.push(Attribute::new("data-drop-target", "", None, false));
    }
    attrs
}

/// The row button's classes: the hover face, and the clipping the pair of the
/// row's own semantics needs.
pub(super) fn face_class(expandable: bool) -> &'static str {
    if expandable {
        "row-hover-face relative flex w-full items-center"
    } else {
        "row-hover-face relative flex w-full items-center overflow-hidden"
    }
}

/// Whether the row paints hover controls: any action or the toggle.
pub(super) fn paints_actions(actions: &GuiRowActionsFrame) -> bool {
    !actions.actions.is_empty() || actions.toggle
}

/// The hover controls' right inset, in CSS pixels, on a row whose only control
/// is its toggle: the row keeps its trailing text in view, so the control moves
/// left of the text instead of covering it. The inset is the text's width plus
/// its own trailing padding and the same gap again. `None` on every other row,
/// whose controls cover the trailing end as the shared look has them do. A
/// level's own painter reads it too: the tree's root row keeps the same rule
/// (change `tree-list-visual-hierarchy` design D6).
pub(super) fn toggle_hover_end<Extra>(row: &ListRow<GuiRowKey, Extra>) -> Option<f32> {
    if !row.hover_actions.actions.is_empty() || !row.hover_actions.toggle {
        return None;
    }
    let trailing = row
        .cells
        .trailing
        .as_ref()
        .filter(|segment| !segment.text.is_empty())?;
    Some(trail_width(&trailing.text) + 2.0 * ROW_PADDING_PX)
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

/// The trailing text's tone (design D3, D4; change `tree-list-visual-hierarchy`
/// design D3): the play state's trail tone on a played row, and the tree's meta
/// grey otherwise, so a flat row's meta and a tree row's read alike. A selected
/// row paints the primary text, which carries 4.5:1 on its blue fill where the
/// greys do not (design D3 of `gui-ui-refresh`).
pub(super) fn trail_tone(play: Option<RowPlay>, selected: bool) -> &'static str {
    let tone = play
        .and_then(RowPlay::trail_tone)
        .unwrap_or(ef_var(EfToken::Grey0));
    row_ink(selected, tone)
}

/// The row's trailing end (design D3, D8): a row that carries a play state
/// paints the one trailing cluster — the mark, then the trailing text — and the
/// cluster carries the hover swap, so the mark and the text hide together while
/// the hover controls show. The mark place paints even when the row carries no
/// trailing text, because it never drops from the row (design D8). A row that
/// carries no play state keeps the bare trailing text, and a row with neither
/// paints nothing. `mark` is the mark the row paints, `None` while the row
/// paints its own progress run in the mark's slot.
pub(super) fn cluster(
    play: Option<RowPlay>,
    mark: Option<RowPlay>,
    class: &'static str,
    text: Option<Element>,
) -> Option<Element> {
    match play {
        Some(_) => Some(rsx! {
            PlayCluster { class, play: mark, {text} }
        }),
        None => text,
    }
}
