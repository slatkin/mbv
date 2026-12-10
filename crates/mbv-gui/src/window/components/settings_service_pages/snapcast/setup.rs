//! The Snapcast setup form's fields (the Snapcast page's visible fields, change
//! `add-snapcast-wss`): the host, whose `wss://` prefix selects TLS, the port,
//! and the TLS certificate paths, over the window's field list (change
//! `unify-service-setup-lifecycle`, design D2). The local Snapclient's host,
//! port, soundcard, and latency are fields of that same form, which paint only
//! while a setup is saved and, for the soundcard and the latency, only under the
//! ALSA player that applies them (design D10) — the player the form's own pick
//! holds, so picking ALSA reveals them in the same Save. The shared setup well
//! (`settings_service_pages::setup_well`) paints them with the attempt's
//! progress line and the focus facts the keyboard hold reads.

use dioxus_native::prelude::*;
use mbv_client_core::forms::{FormFieldRule, SNAPCAST_SETUP_RULES};

use crate::bridge::frame::settings::services::GuiSettingsSnapcast;
use crate::window::components::settings_row::SettingsWellField;
use crate::window::settings::service_setup::{
    SetupCard, field_index, snapcast_field_names, snapclient_player,
};
use crate::window::settings::state::SettingsState;

/// One Snapcast field's painted captions and the hint its empty input shows: the
/// value the field defaults to.
struct FieldPaint {
    caption: &'static str,
    label: &'static str,
    placeholder: String,
}

impl FieldPaint {
    /// The paint of a field under `caption` and its accessible `label`, whose
    /// empty input hints `placeholder`.
    fn new(caption: &'static str, label: &'static str, placeholder: impl Into<String>) -> Self {
        Self {
            caption,
            label,
            placeholder: placeholder.into(),
        }
    }
}

/// The Snapcast setup form's fields, over the window's field list, in
/// [`SNAPCAST_SETUP_RULES`] order: the fields the card paints, as
/// [`snapcast_field_names`] lists them. Each field writes its own value through
/// [`SettingsState::edit_setup_field`], and `refused` is the field the form's
/// refusal names, whose next keystroke clears it (design D11 *Timing*).
pub(super) fn snapcast_setup_fields(
    settings: &SettingsState,
    snapcast: &GuiSettingsSnapcast,
) -> Vec<SettingsWellField> {
    let refused = snapcast.setup.refusal.as_ref().map(|refusal| refusal.field);
    let values = settings.setup_field_values(SetupCard::Snapcast);
    // The field list reads the form's own player pick, the same fact the pick
    // paints, so choosing ALSA reveals the soundcard and latency at once.
    snapcast_field_names(snapcast.configured(), snapclient_player(&values))
        .into_iter()
        .filter_map(|name| {
            let index = field_index(SetupCard::Snapcast, name)?;
            let paint = field_paint(index, snapcast)?;
            let value = values.get(index).cloned().unwrap_or_default();
            Some(snapcast_field(
                settings,
                SNAPCAST_SETUP_RULES[index],
                value,
                paint,
                refused,
            ))
        })
        .collect()
}

/// One field of the Snapcast form, which the well paints under its rule's name.
fn snapcast_field(
    settings: &SettingsState,
    rule: FormFieldRule,
    value: String,
    paint: FieldPaint,
    refused: Option<&'static str>,
) -> SettingsWellField {
    let edit = settings.clone();
    SettingsWellField::new(
        rule,
        paint.caption,
        paint.label,
        value,
        Callback::new(move |typed: String| {
            edit.edit_setup_field(SetupCard::Snapcast, rule.name, refused, typed);
        }),
    )
    .placeholder(paint.placeholder)
}

/// The paint of the field at `index`, or `None` for the player and mixer picks,
/// which paint themselves and so name no well field (design D2 of
/// `unify-service-setup-lifecycle`).
fn field_paint(index: usize, snapcast: &GuiSettingsSnapcast) -> Option<FieldPaint> {
    let paint = match index {
        0 => FieldPaint::new(
            "Snapserver Host",
            "Snapcast host",
            "music.local or wss://music.local",
        ),
        1 => FieldPaint::new("Port", "Snapcast port", "1780, or 1788 with wss://"),
        2 => FieldPaint::new(
            "CA certificate",
            "Snapcast CA certificate file",
            "System certificates",
        ),
        3 => FieldPaint::new(
            "Client certificate",
            "Snapcast client certificate file",
            "None",
        ),
        4 => FieldPaint::new("Client key", "Snapcast client key file", "None"),
        5 => FieldPaint::new(
            "Snapclient host",
            "Snapclient host",
            snapcast.host.as_ref().map_or_else(
                || "Snapcast host".to_owned(),
                |host| format!("{host} (default)"),
            ),
        ),
        6 => FieldPaint::new(
            "Snapclient port",
            "Snapclient port",
            format!("{} (default)", snapclient_default_port(snapcast)),
        ),
        7 => FieldPaint::new(
            "Snapclient soundcard",
            "Snapclient soundcard",
            "Default device",
        ),
        8 => FieldPaint::new(
            "Snapclient latency",
            "Snapclient latency",
            "Default latency (ms)",
        ),
        _ => return None,
    };
    Some(paint)
}

/// The stream port the Snapclient connects to while its port field is empty:
/// the setup port for a TLS setup — the Snapserver serves its TLS stream on
/// the HTTPS listener (change `add-snapcast-wss`, design D3) — and the plain
/// streaming port 1704 otherwise.
fn snapclient_default_port(snapcast: &GuiSettingsSnapcast) -> u16 {
    match snapcast.port {
        Some(port) if snapcast.tls => port,
        _ => mbv_config::DEFAULT_SNAPCLIENT_PORT,
    }
}
