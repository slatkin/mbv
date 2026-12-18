//! The panel's folded queue (task 5.7, the port of `FoldedQueue`;
//! add-tauri-gui-client row 6.6, design D10): the expanded artboard after
//! the `q` toggle. The canvas replaces the queue's rows with one line — the
//! remaining count, the queue finish clock, and the control that expands
//! the queue again.
//!
//! The expand control sends the `queueFold` target as its own act, the id the
//! core's one `q` toggle runs from (the canvas paints no header fold control;
//! `q` folds the queue), and reports no region (`gui-component-architecture`
//! task 10.5). The line keeps the queue box's fill and its two-column inset,
//! so the fold does not move the neighbouring bands' edges.

use dioxus_native::prelude::*;

use crate::bridge::frame::theme::GuiRole;
use crate::bridge::layout::{QueuePlaybackTargetId, RegionTarget};
use crate::window::components::control::glyph::ControlGlyph;
use crate::window::components::control::icon_button::{IconButton, IconButtonLook, IconButtonTone};
use crate::window::playhead::{Playhead, queue_finish_text};
use crate::window::sections::Sections;
use crate::window::theme::role_var;
use crate::window::tokens::TypeRole;

/// The folded queue's one line: the Queue label, the remaining count, the
/// finish clock at the trailing edge, and the expand control.
#[component]
pub fn FoldedQueue() -> Element {
    let sections = consume_context::<Sections>();
    let playhead = consume_context::<Playhead>();

    let summary = sections.summary.cloned();
    // The queue's finish clock, `None` while no finish facts hold or the
    // summary carries no tail (design D5).
    let queue_finish = queue_finish_text(playhead.finish.cloned(), summary.tail_secs);
    // The line's type (D1 of `gui-ui-refresh`): the Queue label is a section
    // label, so it paints the label role, and the remaining count and the finish
    // clock are numbers, so they keep the mono face at the small number role.
    let label_style = format!(
        "{} color: {};",
        TypeRole::Label.css(),
        role_var(GuiRole::TextMuted)
    );
    let remaining_style = format!(
        "{} color: {};",
        TypeRole::SmallNumber.css(),
        role_var(GuiRole::TextSecondary)
    );
    let finish_style = format!(
        "{} color: {};",
        TypeRole::SmallNumber.css(),
        role_var(GuiRole::TextMuted)
    );

    rsx! {
        // The folded queue's one line, on the queue box's fill and its
        // two-column inset: the Queue label, the remaining count, the
        // finish clock at the trailing edge, and the expand control.
        div {
            class: "flex shrink-0 items-center overflow-hidden whitespace-nowrap",
            style: "height: var(--mbv-cell-row); margin-inline: calc(var(--mbv-cell-col) * 2); padding-inline: calc(var(--mbv-cell-col) * 2); gap: var(--mbv-cell-col); background: var(--mbv-queuePanel);",
            span {
                style: "{label_style}",
                "Queue"
            }
            span {
                class: "tabular-nums",
                style: "{remaining_style}",
                "data-remaining": "",
                "{summary.remaining}"
            }
            span { class: "flex-1" }
            if let Some(finish) = queue_finish {
                span {
                    class: "tabular-nums",
                    style: "{finish_style}",
                    "data-finish-clock": "",
                    "{finish}"
                }
            }
            // The line's one interactive target: the expand control. The line
            // itself is informational, so it reports none.
            IconButton {
                glyph: ControlGlyph::ChevronDown,
                label: "Expand queue".to_owned(),
                tooltip: "Expand queue".to_owned(),
                look: IconButtonLook::Chevron,
                tone: IconButtonTone::Muted,
                target: Some(RegionTarget::QueuePlayback(QueuePlaybackTargetId::QueueFold)),
                attrs: vec![Attribute::new("data-target", "queueFold", None, false)],
            }
        }
    }
}
