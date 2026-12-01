//! The Settings screen's status line (`replace-tauri-with-blitz` task 8.3,
//! the port of `SettingsStatusBar`; add-gui-settings-screen design D9, the
//! canvas's status bar, design D13; BAR BASE's `settings-status` look,
//! `gui-component-architecture` task 4.12): the 36 px band that closes the
//! screen, painting the shared Status bar projection's armed prefix, because
//! neither the footer line nor the Library Status bar shows while the screen is
//! open. The left side is the screen's fixed key hints in the canvas's source
//! tone while prefix mode is not armed; the right side is the shown section. The
//! line shows no toast: toasts show as floating cards over the screen.

use dioxus_native::prelude::*;

use crate::bridge::frame::chrome::GuiStatusBar;
use crate::window::components::bar::{
    Bar, BarGap, BarGroup, BarHint, BarInk, BarLook, BarPill, BarSlot, BarText,
};
use crate::window::components::control::pill::{PillKind, PillTone};

/// The screen's fixed keys (design D11), which `[keys]` does not configure,
/// so the text is fixed.
const HINTS: &[(&str, &str)] = &[
    ("↑↓", "move"),
    ("⏎", "open"),
    ("space", "toggle"),
    ("tab", "pane"),
    ("esc", "back"),
];

/// A Mini screen's keys (the narrow window, 400 px when pinned): the five
/// wide keys do not fit beside the section name, and the band clips its hint
/// run at the trailing edge, which cut the back hint. Mini keeps the cursor
/// move, the pane switch (Mini shows one pane at a time), and the back key.
const MINI_HINTS: &[(&str, &str)] = &[("↑↓", "move"), ("tab", "pane"), ("esc", "back")];

/// The props of the status line (the `SettingsStatusBar` props, in
/// order).
#[derive(Props, Debug, Clone, PartialEq)]
pub struct SettingsStatusBarProps {
    /// The frame's Status bar facts: the armed prefix.
    pub status: GuiStatusBar,
    /// The shown section's sidebar label.
    pub section: String,
    /// Whether the screen is Mini, which paints the narrow key set.
    pub mini: bool,
}

/// The one status line.
#[component]
pub fn SettingsStatusBar(props: SettingsStatusBarProps) -> Element {
    let left = if props.status.prefix_armed {
        vec![BarSlot::Pill(
            BarPill::new("PREFIX", PillKind::Label)
                .tone(PillTone::Accent)
                .attrs(vec![Attribute::new(
                    "data-settings-status-prefix",
                    "",
                    None,
                    false,
                )]),
        )]
    } else {
        let keys = if props.mini { MINI_HINTS } else { HINTS };
        let hints = keys
            .iter()
            .map(|(key, label)| {
                BarSlot::Hint(BarHint::new(key, label).attrs(vec![Attribute::new(
                    "data-settings-hint",
                    "",
                    None,
                    false,
                )]))
            })
            .collect();
        vec![BarSlot::Group(BarGroup::new(hints, BarGap::Md))]
    };
    let lead = vec![BarSlot::Group(BarGroup::new(left, BarGap::Md).attrs(vec![
        Attribute::new("data-settings-status-hints", "", None, false),
    ]))];
    let trail = vec![BarSlot::Text(
        BarText::ink(props.section, BarInk::Muted).attrs(vec![Attribute::new(
            "data-settings-status-section",
            "",
            None,
            false,
        )]),
    )];
    rsx! {
        Bar {
            look: BarLook::SettingsStatus,
            lead,
            trail,
            attrs: vec![Attribute::new("data-settings-status", "", None, false)],
        }
    }
}
