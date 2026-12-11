//! SNAPCAST LIST's screen header strip (Snapcast fidelity pass 2026-12-02): the
//! mark, the screen's name, the Snapserver's address, the Service state's pill,
//! and the local Snapclient's toggle.
//!
//! The strip paints only while the Service is Ready: the not-Ready states show
//! their own panel in the body in place of the screen's content (spec
//! `gui-snapcast-screen` *The screen shows the Service state when it is not
//! Ready*). The address and the toggle's label drop while the pane is narrow,
//! so the strip fits the window's least width.

use dioxus_native::prelude::*;

use crate::bridge::frame::snapcast::GuiSnapcastFrame;
use crate::gui_core::GuiSnapcastCommand;
use crate::window::components::control::switch::Switch;
use crate::window::components::snapcast::CONNECT_TO_SNAPSERVER_LABEL;
use crate::window::components::snapcast::SnapcastControls;
use crate::window::service_mark::{ServiceMark, ServiceMarkIcon};
use crate::window::truncate::{TextStyle, Truncate};

/// The toggle's label: the local Snapclient's connection to the Snapserver,
/// which the Owner process runs (user requirement 2026-12-02).
const TOGGLE_LABEL: &str = CONNECT_TO_SNAPSERVER_LABEL;

/// The screen's header strip: the mark at 26 px, the screen's name, the host
/// and port, the state pill, and the local Snapclient's toggle.
pub(super) fn screen_header(
    frame: &GuiSnapcastFrame,
    controls: &SnapcastControls,
    narrow: bool,
) -> Element {
    let host = frame.host.clone();
    let label = frame.state_label;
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
            if let Some(host) = host.filter(|_| !narrow) {
                Truncate {
                    text: host.clone(),
                    class: "font-mono".to_owned(),
                    css: "font-size: 13px; color: var(--canvas-source);".to_owned(),
                    style: TextStyle::mono(13.0, 400.0),
                    attrs: vec![Attribute::new("data-snapcast-host", host, None, false)],
                }
            }
            span {
                class: "font-mono",
                style: "padding: 2px 8px; border-radius: 10px; background: var(--canvas-success-fill); border: 1px solid var(--canvas-success-border); color: var(--canvas-accent); font-size: 11px;",
                "data-snapcast-state-pill": "{label}",
                "{label}"
            }
            div { class: "flex-1" }
            if !narrow {
                span {
                    style: "font-size: 12px; color: var(--canvas-muted);",
                    "data-snapcast-play-here-label": "",
                    "{TOGGLE_LABEL}"
                }
            }
            Switch {
                label: TOGGLE_LABEL.to_owned(),
                checked: play_here,
                onpress: Callback::new(move |()| {
                    command.call(GuiSnapcastCommand::PlayHere { on: !play_here });
                }),
                attrs: vec![Attribute::new("data-snapcast-play-here", "", None, false)],
            }
        }
    }
}
