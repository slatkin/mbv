//! SNAPCAST LIST's screen header strip (Snapcast fidelity pass 2026-12-02): the
//! mark, the screen's name, the Snapserver's address, the Service state's pill,
//! and the connected counts, as the mockup's Ready screen header reads.
//!
//! The strip paints only while the Service is Ready: the not-Ready states show
//! their own panel in the body in place of the screen's content (spec
//! `gui-snapcast-screen` *The screen shows the Service state when it is not
//! Ready*). The counts are the connected groups and their connected
//! Snapclients, the rows the screen paints under the strip.

use dioxus_native::prelude::*;

use crate::bridge::frame::snapcast::GuiSnapcastFrame;
use crate::gui_core::GuiSnapcastCommand;
use crate::window::components::control::switch::Switch;
use crate::window::components::snapcast::SnapcastControls;
use crate::window::service_mark::{ServiceMark, ServiceMarkIcon};

/// The screen's header strip: the mark at 26 px, the screen's name, the host
/// and port, the state pill, the Play here toggle, and how many groups and
/// speakers show.
pub(super) fn screen_header(frame: &GuiSnapcastFrame, controls: &SnapcastControls) -> Element {
    let host = frame.host.clone();
    let label = frame.state_label;
    let groups = count(frame.groups.len(), "group");
    let speakers: usize = frame.groups.iter().map(|group| group.clients.len()).sum();
    let speakers = count(speakers, "speaker");
    let play_here = frame.play_here;
    let command = controls.command;
    rsx! {
        div {
            class: "flex flex-none items-center",
            style: "gap: 12px; padding: 18px 28px 14px;",
            "data-snapcast-header": "",
            ServiceMarkIcon { mark: ServiceMark::Snapcast, size: 26 }
            h1 {
                class: "font-mono",
                style: "margin: 0; font-size: 18px; font-weight: 700; letter-spacing: 0.14em; color: var(--canvas-heading);",
                "SNAPCAST"
            }
            if let Some(host) = host {
                span {
                    class: "font-mono",
                    style: "font-size: 13px; color: var(--canvas-source);",
                    "data-snapcast-host": "{host}",
                    "{host}"
                }
            }
            span {
                class: "font-mono",
                style: "padding: 2px 8px; border-radius: 10px; background: var(--canvas-success-fill); border: 1px solid var(--canvas-success-border); color: var(--canvas-accent); font-size: 11px;",
                "data-snapcast-state-pill": "{label}",
                "{label}"
            }
            div { class: "flex-1" }
            span {
                style: "font-size: 12px; color: var(--canvas-muted);",
                "Play here"
            }
            Switch {
                label: "Play here".to_owned(),
                checked: play_here,
                onpress: Callback::new(move |()| {
                    command.call(GuiSnapcastCommand::PlayHere { on: !play_here });
                }),
                attrs: vec![Attribute::new("data-snapcast-play-here", "", None, false)],
            }
            span {
                class: "font-mono",
                style: "font-size: 12px; color: var(--canvas-muted);",
                "data-snapcast-counts": "",
                "{groups} · {speakers}"
            }
        }
    }
}

/// One count and its noun, in the noun's number: "1 group", "3 groups".
fn count(number: usize, noun: &str) -> String {
    if number == 1 {
        format!("1 {noun}")
    } else {
        format!("{number} {noun}s")
    }
}
