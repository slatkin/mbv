//! SNAPCAST LIST's screen header strip (Snapcast fidelity pass 2026-12-02): the
//! mark, the screen's name, the Snapserver's address, the Service state's pill,
//! and the local Snapclient's toggle.
//!
//! The strip paints only while the Service is Ready: the not-Ready states show
//! their own panel in the body in place of the screen's content (spec
//! `gui-snapcast-screen` *The screen shows the Service state when it is not
//! Ready*). The address and the toggle's label drop while the pane is narrow,
//! so the strip fits the window's least width.
//!
//! The strip's type is the one scale (D1 of `gui-ui-refresh`): the screen's
//! name is a screen title, so it paints the title role and no longer the mono
//! face; the host is a caption at the small prose role; the state pill is a
//! label; and the Snapclient toggle's label is control text at the body role.

use dioxus_native::prelude::*;

use crate::bridge::frame::snapcast::GuiSnapcastFrame;
use crate::gui_core::GuiSnapcastCommand;
use crate::window::components::control::switch::Switch;
use crate::window::components::snapcast::CONNECT_TO_SNAPSERVER_LABEL;
use crate::window::components::snapcast::SnapcastControls;
use crate::window::service_mark::{ServiceMark, ServiceMarkIcon};
use crate::window::tokens::TypeRole;
use crate::window::truncate::Truncate;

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
    let title = TypeRole::Title.css();
    let host_role = TypeRole::SmallProse;
    let host_css = format!("{} color: var(--canvas-source);", host_role.css());
    let pill = TypeRole::Label.css();
    let toggle = TypeRole::Body.css();
    rsx! {
        div {
            class: "flex flex-none items-center",
            style: "gap: 12px; padding: 18px 28px 14px;",
            "data-snapcast-header": "",
            ServiceMarkIcon { mark: ServiceMark::Snapcast, size: 26 }
            h1 {
                style: "{title} margin: 0; color: var(--canvas-heading);",
                "SNAPCAST"
            }
            if let Some(host) = host.filter(|_| !narrow) {
                Truncate {
                    text: host.clone(),
                    css: host_css.clone(),
                    style: host_role.text_style(),
                    attrs: vec![Attribute::new("data-snapcast-host", host, None, false)],
                }
            }
            span {
                style: "padding: 2px 8px; border-radius: 10px; background: var(--canvas-success-fill); border: 1px solid var(--canvas-success-border); color: var(--canvas-accent); {pill}",
                "data-snapcast-state-pill": "{label}",
                "{label}"
            }
            div { class: "flex-1" }
            if !narrow {
                span {
                    style: "{toggle} color: var(--canvas-muted);",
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
