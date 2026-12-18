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
//!
//! The names are labels, so they paint the label role (D1 of `gui-ui-refresh`):
//! the mono face in caps at the scale's tracking, and no size, weight, or face
//! of their own.

use dioxus_native::prelude::*;

use crate::bridge::frame::list::GuiListFrame;
use crate::window::tokens::TypeRole;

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
    let names = TypeRole::Label.css();
    rsx! {
        div {
            class: "flex-none",
            style: "padding: 8px 12px 0;",
            "data-workspace-header": "",
            if frame.notice.is_none() && look == WorkspaceLook::Table {
                div {
                    class: "grid items-center",
                    style: "{fit.grid()} height: {WORKSPACE_HEADER_HEIGHT}px; padding: 0 12px; border-bottom: 1px solid var(--canvas-border); {names} color: var(--canvas-type-label);",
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
