//! The Settings screen's status line (`replace-tauri-with-blitz` task 8.3,
//! the port of `SettingsStatusBar`; add-gui-settings-screen design D9, the
//! canvas's status bar, design D13): the 36 px band that closes the screen,
//! painting the shared Status bar projection's armed prefix, because neither
//! the footer line nor the Library Status bar shows while the screen is open.
//! The left side is the screen's fixed key hints in the canvas's source tone
//! while prefix mode is not armed; the right side is the shown section. The
//! line shows no toast: toasts show as floating cards over the screen.

use dioxus_native::prelude::*;

use crate::bridge::frame::chrome::GuiStatusBar;
use crate::window::components::control::pill::{Pill, PillKind, PillTone};

/// The screen's fixed keys (design D11), which `[keys]` does not configure,
/// so the text is fixed.
const HINTS: &[(&str, &str)] = &[
    ("↑↓", "move"),
    ("⏎", "open"),
    ("space", "toggle"),
    ("tab", "pane"),
    ("esc", "back"),
];

/// The props of the status line (the `SettingsStatusBar` props, in
/// order).
#[derive(Props, Debug, Clone, PartialEq)]
pub struct SettingsStatusBarProps {
    /// The frame's Status bar facts: the armed prefix.
    pub status: GuiStatusBar,
    /// The shown section's sidebar label.
    pub section: String,
}

/// The one status line.
#[component]
pub fn SettingsStatusBar(props: SettingsStatusBarProps) -> Element {
    rsx! {
        div {
            class: "flex flex-none items-center justify-between overflow-hidden font-mono whitespace-nowrap",
            style: "height: 36px; padding-inline: 16px; font-size: 12px; border-top: 1px solid var(--canvas-border); background: var(--canvas-library-panel);",
            "data-settings-status": "",
            span {
                class: "flex items-center overflow-hidden",
                style: "gap: 12px;",
                "data-settings-status-hints": "",
                if props.status.prefix_armed {
                    Pill {
                        label: "PREFIX".to_owned(),
                        kind: PillKind::Label,
                        tone: PillTone::Accent,
                        attrs: vec![Attribute::new(
                            "data-settings-status-prefix",
                            "",
                            None,
                            false,
                        )],
                    }
                }
                if !props.status.prefix_armed {
                    span {
                        class: "flex items-center",
                        style: "gap: 12px; color: var(--canvas-muted);",
                        for hint in HINTS {
                            {
                                let (key, label) = *hint;
                                rsx! {
                                    span {
                                        key: "{key}",
                                        "data-settings-hint": "",
                                        span { style: "color: var(--canvas-source);", "{key}" }
                                        " {label}"
                                    }
                                }
                            }
                        }
                    }
                }
            }
            span {
                class: "overflow-hidden",
                style: "color: var(--canvas-muted);",
                "data-settings-status-section": "",
                "{props.section}"
            }
        }
    }
}

#[cfg(test)]
mod tests;
