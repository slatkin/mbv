//! The Settings screen's Snapcast page (user decision 2026-12-02; change
//! `per-source-settings-pages`, design D5): the Service's rows moved out of
//! the Library panel's slot, into the sidebar page the Services group's
//! Snapcast row opens. The page paints the Service's card — state, Snapclient
//! preferences, setup form, and actions — and then SNAPCAST LIST over the
//! Snapcast section store's frame, in one bounded card the content page
//! scrolls around: the rows scroll inside it. The store is compared every
//! tick, so a server-driven change reaches the card without a Settings mark.
//! Its header strip keeps the Service state's pill and the
//! Connect-to-Snapserver toggle, as the screen's header painted them.
//!
//! The rows' interaction state (the pick, the row menus, and the rename draft)
//! is the window's one `SnapcastControls` store the root provides, the same
//! store the screen's keys route through.

use dioxus_native::prelude::*;

use crate::bridge::frame::settings::GuiSettingsContent;
use crate::bridge::layout::LayoutSize;
use crate::window::arrangement::SETTINGS_SIDEBAR_WIDTH_PX;
use crate::window::components::list::SnapcastView;
use crate::window::components::settings_row::SettingsCard;
use crate::window::components::settings_screen::settings_pane;
use crate::window::components::settings_service_pages::snapcast::snapcast_card;
use crate::window::components::snapcast::SnapcastControls;
use crate::window::layout::ViewportSize;

/// The content pane's own padding, which the section's measure subtracts from
/// the window width (`SettingsScreen`'s content style).
const CONTENT_PADDING_PX: f32 = 96.0;

/// The section card's content width cap, the content column's own cap
/// (`SettingsScreen`'s max-width style).
const CONTENT_MAX_WIDTH_PX: f32 = 900.0;

/// The section card's least width: below it the rows overflow, so the measure
/// stops shrinking there.
const CONTENT_MIN_WIDTH_PX: f32 = 320.0;

/// The section card's height: the rows scroll inside it, and the state panel
/// centres in it.
const SECTION_HEIGHT_PX: f32 = 560.0;

/// The section card's pane width: the window width minus the fixed sidebar
/// (or, in a Mini screen, minus nothing — the content pane is the whole
/// window then) minus the content padding, capped at the content column's
/// cap and floored at its least width.
#[must_use]
fn pane_width(window: LayoutSize, mini: bool) -> f32 {
    let sidebar = if mini { 0.0 } else { SETTINGS_SIDEBAR_WIDTH_PX };
    let width = window.width - sidebar - CONTENT_PADDING_PX;
    width.clamp(CONTENT_MIN_WIDTH_PX, CONTENT_MAX_WIDTH_PX)
}

/// The Settings screen's Snapcast page (change `per-source-settings-pages`,
/// design D5/D6): the Service's card — its state, its Snapclient
/// preferences, its setup form, and the form's actions — above the SNAPCAST
/// LIST card.
#[component]
pub fn SettingsSnapcast(#[props(default)] mini: bool) -> Element {
    let Some(scaffold) = settings_pane() else {
        return rsx! {};
    };
    let GuiSettingsContent::ServiceSnapcast { .. } = &scaffold.frame.content else {
        return rsx! {};
    };
    let card = snapcast_card(
        &scaffold.settings,
        &scaffold.frame,
        &scaffold.onpress,
        scaffold.cursor_id.as_deref(),
    );
    // The rows ride the Snapcast section store, the fresh frame the ledger
    // compares every tick, not a settings frame's copy of it.
    let snapcast_frame = scaffold.sections.snapcast.cloned();
    let controls = consume_context::<SnapcastControls>();
    // The window size the root's own signal carries, so the section's measure
    // tracks the resizes (design D9). A harness without a root measure paints
    // the default width.
    let window: Option<Signal<LayoutSize>> =
        use_hook(|| try_consume_context::<ViewportSize>().and_then(|v| v.signal()));
    let size = window.map_or(LayoutSize::default(), |signal| signal.cloned());
    let width = pane_width(size, mini);
    rsx! {
        div {
            class: "flex flex-col",
            style: "gap: 18px;",
            "data-settings-snapcast-page": "",
            SettingsCard { data: card }
            div {
                class: "relative flex flex-none flex-col overflow-hidden",
                style: "height: {SECTION_HEIGHT_PX}px; width: {width}px; border-radius: 12px; border: 1px solid var(--canvas-border); background: var(--canvas-library-column);",
                "data-settings-snapcast": "",
                SnapcastView { frame: snapcast_frame, controls, library_column: width }
            }
        }
    }
}

#[cfg(test)]
mod tests;
