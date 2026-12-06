//! The Library Status bar (`replace-tauri-with-blitz` task 7.1, the port of
//! `LibraryStatusBar`; add-gui-library-panel design D10; design D9 of
//! `move-playback-header-into-queue-footer`; BAR BASE's `library-status` look,
//! `gui-component-architecture` task 4.12): one 40 px band under the Library
//! column, in the canvas's status-bar form — the canvas's mono type, 16 px
//! side padding, its top border, and its list-column fill.
//!
//! No Search field paints here (user request 2026-11-19): the top bar paints
//! it at its right end, as `LibrarySearchControl` — a Search icon at rest,
//! which its press expands into the field, hint, and results (user request
//! 2026-11-30). That control owns the field's mount, its
//! keyboard hold, and its results dropdown; see
//! [`crate::window::components::library_search_control`] and
//! [`crate::window::library::search`]. The keys that act on the results route
//! through the Library key router while the field holds the keyboard, so no
//! component interprets a key. The field mounts wherever the top bar paints
//! the control, so `Ctrl+K` arms it there and keeps its core effect wherever
//! the control paints nothing.
//!
//! The location is the bar's one content: the destination, the selected
//! collection names, and the picked item's artist or title
//! ([`crate::window::library::status`]), flush right and joined by the canvas's
//! separator. The bar paints no key hints.
//!
//! The frame's `GuiStatusBar` carries the armed prefix, the same fact the
//! Queue footer's line paints. While it is armed, the bar paints the badge at
//! its left edge, and the location stays. The bar shows no toast: toasts show
//! as floating cards over the window, never in this line. The bar paints no
//! interactive region of its own: a point on it resolves to no target, as the
//! canvas's bar carries none, and it reports no layout contribution.

use dioxus_native::prelude::*;

use crate::bridge::frame::chrome::GuiStatusBar;
use crate::bridge::frame::library::GuiLibrarySection;
use crate::window::components::bar::{
    Bar, BarGap, BarGroup, BarInk, BarLook, BarPill, BarSlot, BarText,
};
use crate::window::components::control::pill::{PillKind, PillTone};
use crate::window::sections::SectionRef;

/// The props of the Library Status bar (the `LibraryStatusBar` props,
/// in order).
#[derive(Props, Debug, Clone, PartialEq)]
pub struct LibraryStatusBarProps {
    /// The Library section: its location segments, which the core mints from
    /// the active destination, so the bar names no destination itself. `None`
    /// while no destination is active. The handle is the one the panel paints
    /// from (`share-gui-sections-by-rc` design D3), so a bar repaint clones no
    /// list's rows.
    #[props(default)]
    pub section: Option<SectionRef<GuiLibrarySection>>,
    /// The armed prefix (design D10): it paints at the bar's left edge while
    /// armed.
    pub status: GuiStatusBar,
}

/// The Library Status bar: the canvas status bar band, the armed prefix at the
/// left edge, and the location flush at the right. The Search field it once
/// led its left side with is the top bar's right end now (user request
/// 2026-11-19).
#[component]
pub fn LibraryStatusBar(props: LibraryStatusBarProps) -> Element {
    // The location line the canvas paints: the core's segments, joined by the
    // canvas's separator.
    let location = props
        .section
        .as_deref()
        .map(|section| section.location.join(" › "))
        .unwrap_or_default();
    let prefix = if props.status.prefix_armed {
        vec![BarSlot::Pill(
            BarPill::new("PREFIX", PillKind::Label)
                .tone(PillTone::Accent)
                .attrs(vec![Attribute::new(
                    "data-library-status-prefix",
                    "",
                    None,
                    false,
                )]),
        )]
    } else {
        Vec::new()
    };
    let lead = vec![BarSlot::Group(BarGroup::new(prefix, BarGap::Md))];
    // The location, then the Speaker control at the bar's right end (design D8
    // of `local-audio-output`): the status row carries its one control there.
    let trail = vec![
        BarSlot::Text(BarText::ink(location, BarInk::Muted).attrs(vec![
            Attribute::new("class", "overflow-hidden", None, false),
            Attribute::new("data-library-status-location", "", None, false),
        ])),
        BarSlot::Speaker,
    ];
    rsx! {
        Bar {
            look: BarLook::LibraryStatus,
            lead,
            trail,
            attrs: vec![Attribute::new("data-library-status", "", None, false)],
        }
    }
}
