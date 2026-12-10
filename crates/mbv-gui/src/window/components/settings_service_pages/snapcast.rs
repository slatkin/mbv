//! The Snapcast Service's page card (spec `gui-settings-screen`,
//! `add-snapcast-service`, change `per-source-settings-pages` design D10): the
//! one Service card, painted with its Enable row, its Snapcast setup form's
//! fields, and the form's three footer actions. The card is SETTINGS ROW data
//! built here, while the parent owns the pane and the card itself.
//!
//! Every field, the Enable row, and every footer button is a content entry, in
//! paint order (`settings::entries` walks the same lists), and Enter on a field
//! puts the keyboard in it — the keyboard's way into a well the card always
//! paints.
//!
//! The form's last two fields are the local Snapclient's player and mixer picks
//! (change `unify-service-setup-lifecycle`, design D2): a pick is a field whose
//! value is the picked choice, so a choice writes the form and saves nothing
//! until the user presses Save.

use dioxus_native::prelude::*;
use mbv_config::Mixer;

use crate::bridge::frame::settings::GuiSettingsFrame;
use crate::bridge::frame::settings::services::GuiServiceEntry;
use crate::bridge::frame::settings::services::GuiSettingsSnapcast;
use crate::window::components::settings_row::{
    SettingsCardBlock, SettingsCardData, SettingsWellChoice,
};
use crate::window::components::settings_service_pages::{
    ServiceCard, SetupPick, SetupWell, disabled_value, disabled_well, form_actions, service_card,
    setup_pick_choice, setup_well,
};
use crate::window::sections::SectionRef;
use crate::window::settings::service_setup::{
    self, SNAPCLIENT_MIXER_FIELD, SNAPCLIENT_PLAYER_FIELD, SetupCard,
};
use crate::window::settings::state::{SNAPCLIENT_MIXERS, SNAPCLIENT_PLAYERS, SettingsState};

mod setup;

use setup::snapcast_setup_fields;

/// The Snapcast Service's card (spec `gui-settings-screen`,
/// `add-snapcast-service`, change `per-source-settings-pages` design D10): the
/// one Service card, painted with its Enable row, then its always-visible setup
/// fields, which carry the saved setup (the page's visible fields, so no entry
/// button opens a form), and — while it is configured — the local Snapclient's
/// fields, whose empty fields name the values they default to, and its two
/// picks. Its footer carries the form's three actions.
///
/// A disabled Service's card paints its saved connection read-only over the line
/// that names the Enable row where the Service turns back on, and no Snapclient
/// field: its form accepts no edit and no submission (change
/// `per-source-settings-pages`, design D8). Its Enable row stays live, so the
/// keyboard's cursor reaches it and Enter turns the Service back on.
pub(crate) fn snapcast_card(
    settings: &SettingsState,
    frame: &SectionRef<GuiSettingsFrame>,
    onpress: &Callback<String>,
    cursor_id: Option<&str>,
) -> SettingsCardData {
    let snapcast = frame.content.snapcast();
    let enabled = snapcast.enabled;
    let body = if enabled {
        let values = settings.setup_field_values(SetupCard::Snapcast);
        vec![SettingsCardBlock::Well(setup_well(
            settings,
            SetupWell {
                card: SetupCard::Snapcast,
                fields: snapcast_setup_fields(settings, snapcast),
                refusal: snapcast.setup.refusal.as_ref(),
                running: snapcast.setup.running.as_deref(),
                picks: snapcast_picks(settings, snapcast, &values, cursor_id),
                cursor_id,
            },
        ))]
    } else {
        vec![SettingsCardBlock::Well(disabled_well(
            vec![
                disabled_value(
                    "Snapserver Host",
                    snapcast.host.clone().unwrap_or_default(),
                    "snapcastHost",
                ),
                disabled_value(
                    "Port",
                    snapcast
                        .port
                        .map(|port| port.to_string())
                        .unwrap_or_default(),
                    "snapcastPort",
                ),
            ],
            Attribute::new("data-settings-setup", "snapcast", None, false),
        ))]
    };
    service_card(ServiceCard {
        entry: GuiServiceEntry::Snapcast,
        enabled,
        body,
        trail: None,
        actions: form_actions(settings, frame, SetupCard::Snapcast, cursor_id),
        onpress: *onpress,
        cursor_id,
    })
}

/// The form's two picks, in the form's rule order (change
/// `unify-service-setup-lifecycle`, design D10): the player and the mixer, each
/// showing the choice its own field holds. A pick is a field of the form, so its
/// menu reads the form and carries no saved fact of its own (design D2), and the
/// Snapclient's fields paint only while a setup is saved.
fn snapcast_picks(
    settings: &SettingsState,
    snapcast: &GuiSettingsSnapcast,
    values: &[String],
    cursor_id: Option<&str>,
) -> Vec<SettingsWellChoice> {
    if !snapcast.configured() {
        return Vec::new();
    }
    vec![
        snapclient_player_choice(settings, values, cursor_id),
        snapclient_mixer_choice(settings, values, cursor_id),
    ]
}

/// The Snapclient player pick's help line: the ALSA player opens the soundcard
/// itself, which is why the two fields below it appear only under it.
const SNAPCLIENT_PLAYER_HELP: &str =
    "Pulse follows the system audio device; ALSA opens the soundcard below.";

/// The Snapclient mixer pick's help line (change `snapclient-local-options`,
/// design D5's risk note): a hardware mixer forwards the server's volume to the
/// sound card, so a card with no hardware volume control leaves that slider with
/// nothing to move.
const SNAPCLIENT_MIXER_HELP: &str =
    "A hardware mixer needs the sound card's volume control, or the server volume does nothing.";

/// The Snapclient player pick: the two backends in [`SNAPCLIENT_PLAYERS`] order,
/// with the one the form's field holds — Pulse while it names none — marked.
fn snapclient_player_choice(
    settings: &SettingsState,
    values: &[String],
    cursor_id: Option<&str>,
) -> SettingsWellChoice {
    setup_pick_choice(
        settings,
        SetupCard::Snapcast,
        SetupPick {
            field: SNAPCLIENT_PLAYER_FIELD,
            caption: "Snapclient player",
            help: Some(SNAPCLIENT_PLAYER_HELP),
            labels: SNAPCLIENT_PLAYERS
                .iter()
                .map(|player| player.as_str().to_owned())
                .collect(),
            chosen: pick_row(values, SNAPCLIENT_PLAYER_FIELD),
        },
        cursor_id,
    )
}

/// The Snapclient mixer pick: the default row (no `--mixer` argument) and the
/// four mixers, with the one the form's field holds marked.
fn snapclient_mixer_choice(
    settings: &SettingsState,
    values: &[String],
    cursor_id: Option<&str>,
) -> SettingsWellChoice {
    setup_pick_choice(
        settings,
        SetupCard::Snapcast,
        SetupPick {
            field: SNAPCLIENT_MIXER_FIELD,
            caption: "Snapclient mixer",
            help: Some(SNAPCLIENT_MIXER_HELP),
            labels: SNAPCLIENT_MIXERS
                .iter()
                .map(|mixer| mixer_label(*mixer))
                .collect(),
            chosen: pick_row(values, SNAPCLIENT_MIXER_FIELD),
        },
        cursor_id,
    )
}

/// The row the pick `field` shows: the choice the form's own field holds, read
/// through the one menu builder the paint and the content cursor both use.
fn pick_row(values: &[String], field: &'static str) -> usize {
    service_setup::pick_menu(field, values).map_or(0, |menu| menu.cursor)
}

/// The painted name of one mixer row, against [`Mixer::as_str`]'s argument
/// spelling: the default row, which passes no `--mixer` argument.
fn mixer_label(mixer: Option<Mixer>) -> String {
    mixer.map_or_else(|| "Default".to_owned(), |mixer| mixer.as_str().to_owned())
}
