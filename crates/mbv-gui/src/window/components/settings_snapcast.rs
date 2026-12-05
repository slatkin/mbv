//! The Settings screen's Snapcast page (user decision 2026-12-02; change
//! `per-source-settings-pages`, design D5): the Service's card — its state, its
//! Snapclient preferences, its setup form, and the form's actions — under the
//! Services group's Snapcast row. The SNAPCAST LIST is its own screen, which
//! the Snapcast tab icon's right-click opens (`settings_snapcast_list`).

use dioxus_native::prelude::*;

use crate::bridge::frame::settings::GuiSettingsContent;
use crate::window::components::settings_screen::{
    SettingsPage, SettingsPageColumns, SettingsPageItem, settings_pane,
};
use crate::window::components::settings_service_pages::snapcast::snapcast_card;

/// The Settings screen's Snapcast page.
#[component]
pub fn SettingsSnapcast() -> Element {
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
    rsx! {
        SettingsPage {
            items: vec![SettingsPageItem::card("snapcast", card)],
            columns: SettingsPageColumns::One,
            attrs: vec![Attribute::new("data-settings-snapcast-page", "", None, false)],
        }
    }
}
