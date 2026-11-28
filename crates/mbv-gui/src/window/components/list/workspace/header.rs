//! WORKSPACE's header (design D4): the body frame's own header facts over the
//! table — the dropdowns the frame carries (the Shows body's season choice)
//! as MENU data — and the column header row the table paints above its rows.
//!
//! The band paints no heading line of its own: a body's heading is the word
//! the HERO section over the table paints (`view`'s [`body_title`]), so the
//! title cannot drift from the section header that carries it. A loading
//! notice replaces the whole band, as the former table's loading line did.
//!
//! The column header row takes no press: `#`, `TITLE`, and `TIME` name the
//! columns, and no control hides in them (design D4).

use dioxus_native::prelude::*;

use crate::bridge::frame::list::GuiListFrame;
use crate::bridge::intent::GuiListAct;
use crate::window::components::library_dropdown::{LibraryDropdown, LibraryDropdownProps};
use crate::window::components::list::library::choice_dropdown;
use crate::window::list_states::{ListState, ListStates};

use super::heights::WORKSPACE_HEADER_HEIGHT;
use super::row::GRID_COLUMNS;

/// The header band and the column header row (design D4): the frame's
/// dropdowns, then the columns' names.
pub(super) fn workspace_header(
    frame: &GuiListFrame,
    state: &ListState,
    states: &ListStates,
    send: Callback<GuiListAct>,
) -> Element {
    if frame.notice.is_some() {
        return rsx! {};
    }
    let dropdowns: Vec<LibraryDropdownProps> = frame
        .header
        .choices
        .iter()
        .map(|choice| choice_dropdown(choice, state, &frame.id, states, send))
        .collect();
    rsx! {
        div {
            class: "flex flex-none flex-col",
            style: "gap: 8px; padding: 8px 12px 0;",
            "data-workspace-header": "",
            if !dropdowns.is_empty() {
                div {
                    class: "flex flex-wrap items-center",
                    style: "gap: 8px;",
                    for dropdown in dropdowns {
                        LibraryDropdown { ..dropdown }
                    }
                }
            }
            div {
                class: "grid items-center font-mono",
                style: "{GRID_COLUMNS} height: {WORKSPACE_HEADER_HEIGHT}px; padding: 0 12px; border-bottom: 1px solid var(--canvas-border); font-size: 12px; letter-spacing: 0.08em; color: var(--canvas-type-label);",
                "data-workspace-columns": "",
                span { "#" }
                span { "TITLE" }
                span { style: "text-align: right;", "TIME" }
            }
        }
    }
}
