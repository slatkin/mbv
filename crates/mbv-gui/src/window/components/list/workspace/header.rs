//! WORKSPACE's header (design D4): the body frame's own header facts over the
//! table — the column header row the table paints above its rows.
//!
//! A Hero's list band paints the column header row and a grouped body does not
//! (change `artist-page-album-sections` design D2): the `Table` look's rows sit
//! under the names of their columns, while a grouped body's rows are a plain
//! number, title, and duration, which needs no names above them.
//!
//! The band paints no heading line of its own: a body's heading is the word the
//! HERO section over the table paints (`hero/frame.rs`'s `body_title`), so the
//! title cannot drift from the section header that carries it. The band paints
//! no dropdown either: every body list the window mounts here carries no choice,
//! because the Hero bodies own their own controls, so a choice band would be a
//! control no frame can reach. A loading notice replaces only the column header
//! row, as the former table's loading line did.
//!
//! The column header row takes no press: `#`, `TITLE`, and `TIME` name the
//! columns, and no control hides in them (design D4).

use dioxus_native::prelude::*;

use crate::bridge::frame::list::GuiListFrame;

use super::fit::WorkspaceFit;
use super::heights::WORKSPACE_HEADER_HEIGHT;
use super::view::WorkspaceLook;

/// The header band and the column header row (design D4): the columns' names,
/// which yield to a notice line. The names follow the table's own fit (design
/// D12), so `TIME` goes exactly when the rows' duration goes, and `#` and
/// `TITLE` always stay. A grouped body paints no names at all (design D2).
pub(super) fn workspace_header(
    frame: &GuiListFrame,
    fit: WorkspaceFit,
    look: WorkspaceLook,
) -> Element {
    rsx! {
        div {
            class: "flex flex-none flex-col",
            style: "gap: 8px; padding: 8px 12px 0;",
            "data-workspace-header": "",
            if frame.notice.is_none() && look == WorkspaceLook::Table {
                div {
                    class: "grid items-center font-mono",
                    style: "{fit.grid()} height: {WORKSPACE_HEADER_HEIGHT}px; padding: 0 12px; border-bottom: 1px solid var(--canvas-border); font-size: 12px; letter-spacing: 0.08em; color: var(--canvas-type-label);",
                    "data-workspace-columns": "",
                    span { "#" }
                    span { "TITLE" }
                    if fit.shows_duration() {
                        span { style: "text-align: right;", "TIME" }
                    }
                }
            }
        }
    }
}
