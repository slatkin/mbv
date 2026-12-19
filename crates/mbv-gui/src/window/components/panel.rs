//! PANEL BASE (`gui-component-architecture` design D1, D2, D10; invariant 38):
//! the window's one panel. Every panel shape the window paints — the player
//! panel's expanded artboard, its compact strip, its collapsed rail, and the
//! two column dividers — paints through this level, so one frame, one divider,
//! one rail, and one strip serve them all.
//!
//! A shape takes data: the measured container size and the Library panel's
//! visibility for the panel entry, the artwork a state paints, the next item's
//! title, and the divider's side, width, and acts. It takes no `Element`, no
//! children, and no closure that returns one (design D2), so no consumer hands
//! the level its own markup.
//!
//! The panel's four states are the window's [`GuiPanelState`] (`window/panel.rs`,
//! the measurement of the container and the Client core's two toggles). The
//! base paints the state it is given and changes nothing: the collapse and the
//! fold are the core's `z` and `q` (`gui-client`).
//!
//! The look lives in `assets/app.css`, keyed by the `data-panel` attribute a
//! shape paints with its [`style::PanelLook`] name (design D10): each look sets
//! only the panel tokens' values at its own root, and the level's inline styles
//! name no colour, size, or radius but read those tokens through [`style`].

mod divider;
mod rail;
mod strip;
mod style;

pub use divider::{DividerName, DividerSide, PanelDivider, PanelDividerProps};
pub(crate) use style::{pin_edge_attrs, pin_edge_style};

use dioxus_native::prelude::*;

use crate::bridge::frame::GuiPanelToggles;
use crate::bridge::layout::LayoutSize;
use crate::window::components::folded_queue::FoldedQueue;
use crate::window::components::library_top_bar::{LibraryTopBar, LibraryTopBarProps};
use crate::window::components::queue_footer::QueueFooter;
use crate::window::components::queue_panel::QueuePanel;
use crate::window::components::queue_playback_panel::QueuePlaybackPanel;
use crate::window::panel::{self, GuiPanelState};
use crate::window::sections::Sections;

#[cfg(test)]
mod tests;

/// The props of the player panel (the `Panel` props, in order).
#[derive(Props, Debug, Clone, PartialEq)]
pub struct PanelProps {
    /// The panel container's measured painted size (design D10), as `App`
    /// measures and reports it.
    pub container: LayoutSize,
    /// Whether the Library panel shows beside this one (design D10).
    #[props(default)]
    pub library_visible: bool,
    /// Whether the window is pinned (gui-pin-window design D7 *Rail*). A pinned
    /// window paints the collapse even with no Library panel beside this one.
    #[props(default)]
    pub pinned: bool,
    /// The reduced Mini tab bar, mounted inside the Queue panel below the
    /// playback/title block and above the queue toolbar while the Queue shows
    /// alone in Mini view so the artwork stays flush with the window border.
    #[props(default)]
    pub mini_bar: Option<LibraryTopBarProps>,
}

/// The toggles the panel paints: the collapse applies while the Library panel
/// shows beside this one (design D10) or while the window is pinned (design D7
/// *Rail*). An unpinned queue-only window has nothing to give the freed width
/// to, so a rail there would leave the rest of the window blank; a pinned
/// window's width is the rail's own. The queue fold is the panel's own and
/// passes through.
fn painted_toggles(
    toggles: GuiPanelToggles,
    library_visible: bool,
    pinned: bool,
) -> GuiPanelToggles {
    GuiPanelToggles {
        collapsed: toggles.collapsed && (library_visible || pinned),
        ..toggles
    }
}

/// The player panel (task 5.1). The panel reads the `panel`, `summary`, and
/// `playback` sections; the state the panel paints follows the container size
/// prop and the `panel` section's toggles.
#[component]
pub fn Panel(props: PanelProps) -> Element {
    let sections = consume_context::<Sections>();

    // The state the panel paints: the toggles and the container size (design
    // D10).
    let toggles = painted_toggles(sections.panel.cloned(), props.library_visible, props.pinned);
    let layout = panel::panel_state(props.container, &toggles);

    // The compact strip's next-item title: the core's summary names the
    // slot after the playhead independently of the painted viewport (review
    // of this row, finding P2) — the strip paints no Queue list, so its own
    // rows cannot name it.
    let next = sections.summary.cloned().next_title;

    // The art the panel's states adopt (design D7).
    let art = sections.playback.cloned().artwork;

    match layout {
        GuiPanelState::Rail => {
            // The collapsed rail (`z`): the ring, the transport, the
            // remaining time, the control that expands the panel again, and
            // (in a pinned window) the quick toggle bar. The rail paints its
            // own frame and state, so no column wraps it.
            rsx! {
                rail::CollapsedRail { art, pinned: props.pinned }
            }
        }
        GuiPanelState::CompactStrip => {
            // The compact strip: the container is shorter than 520 px. The
            // strip paints from the playback and summary sections; the queue
            // and the footer are absent, and the core keeps their state.
            let attrs = style::frame_attrs(layout);
            rsx! {
                div {
                    style: style::panel_style(),
                    ..attrs,
                    strip::CompactStrip { next, art }
                    if let Some(bar) = props.mini_bar {
                        LibraryTopBar {
                            tabs: bar.tabs,
                            current_tab: bar.current_tab,
                            home_active: bar.home_active,
                            screen: bar.screen,
                            snapcast: bar.snapcast,
                            on_destination_opened: bar.on_destination_opened,
                            mini: bar.mini,
                            queue_active: bar.queue_active,
                        }
                    }
                }
            }
        }
        state => {
            // The expanded artboard, with the optional Mini tab bar below the
            // title bar and above the queue toolbar, then the queue rows or
            // (`q`) their one-line summary.
            let attrs = style::frame_attrs(state);
            rsx! {
                div {
                    style: style::panel_style(),
                    ..attrs,
                    QueuePlaybackPanel {}
                    if let Some(bar) = props.mini_bar {
                        LibraryTopBar {
                            tabs: bar.tabs,
                            current_tab: bar.current_tab,
                            home_active: bar.home_active,
                            screen: bar.screen,
                            snapcast: bar.snapcast,
                            on_destination_opened: bar.on_destination_opened,
                            mini: bar.mini,
                            queue_active: bar.queue_active,
                        }
                    }
                    div {
                        class: "min-h-0 flex-1",
                        if state == GuiPanelState::ExpandedWithoutQueue {
                            FoldedQueue {}
                        } else {
                            QueuePanel {}
                        }
                    }
                    QueueFooter {
                        library_visible: props.library_visible,
                        pinned: props.pinned,
                    }
                }
            }
        }
    }
}
