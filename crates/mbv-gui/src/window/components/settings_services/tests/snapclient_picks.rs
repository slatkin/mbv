//! Headless tests of the Snapclient preference controls of the Services
//! Snapcast card (change `snapclient-local-options`, spec `snapcast-snapclient`):
//! the player and mixer picks with their menus and commands, the host, port,
//! soundcard, and latency fields with the command each keystroke sends, and the
//! ALSA-only paint of the last two. The card's fixtures live in the parent test
//! module, so every test here builds the same card the card tests read. No test
//! opens a window, types into a field, or waits.

use super::*;
use crate::window::settings::state::entry_id_string;

/// The pick the Snapclient preferences well paints at `field`.
fn pick<'a>(data: &'a SettingsCardData, field: &str) -> &'a SettingsRowPick {
    well_blocks(data)
        .into_iter()
        .find_map(|block| match block {
            SettingsWellBlock::Choice(choice) if choice.pick.setting == field => Some(&choice.pick),
            _ => None,
        })
        .expect("the preferences well paints the named pick")
}

/// The labels of a pick row's menu entries, in paint order.
fn pick_labels(row: &SettingsRowPick) -> Vec<&str> {
    row.entries
        .iter()
        .map(|entry| entry.label.as_str())
        .collect()
}

/// The labels of a pick row's menu entries the saved choice marks.
fn pick_chosen(row: &SettingsRowPick) -> Vec<&str> {
    row.entries
        .iter()
        .filter(|entry| entry.flags.contains(&MenuFlag::Chosen))
        .map(|entry| entry.label.as_str())
        .collect()
}

/// The mixer pick the Snapclient preferences well paints.
fn mixer_pick(data: &SettingsCardData) -> &SettingsRowPick {
    pick(data, "snapclientMixer")
}

/// The mixer menu's entry labels, in paint order.
fn mixer_labels(row: &SettingsRowPick) -> Vec<&str> {
    pick_labels(row)
}

/// The mixer menu entries the saved mixer marks.
fn mixer_chosen(row: &SettingsRowPick) -> Vec<&str> {
    pick_chosen(row)
}

/// The field names the Snapclient preferences well paints, in paint order.
fn preference_field_names(data: &SettingsCardData) -> Vec<String> {
    field_names(data)
        .into_iter()
        .filter(|name| name.starts_with("snapclient"))
        .collect()
}

/// The note text the card's wells paint, or `None`.
fn note(data: &SettingsCardData) -> Option<String> {
    well_blocks(data).into_iter().find_map(|block| match block {
        SettingsWellBlock::Text(text) => Some(text.text.clone()),
        _ => None,
    })
}

/// Contract (spec `gui-settings-screen` *Services shows the Snapcast play-here
/// settings*, change `snapclient-local-options`): each Snapclient field saves
/// its own value at once, and an empty port or latency clears the override so
/// the default applies.
#[test]
fn the_snapclient_fields_send_their_saved_values() {
    let mut fixture = Fixture::new(saved_player(mbv_config::Player::Alsa));
    let data = fixture.card().clone();
    let host = field(&data, "snapclientHost").clone();
    let port = field(&data, "snapclientPort").clone();
    let soundcard = field(&data, "snapclientSoundcard").clone();
    let latency = field(&data, "snapclientLatency").clone();

    host.on_input.call("pc.local".to_owned());
    port.on_input.call(String::new());
    soundcard.on_input.call("alsa_output.hdmi".to_owned());
    latency.on_input.call("150".to_owned());
    latency.on_input.call(String::new());

    assert_eq!(
        fixture.commands(),
        [
            GuiSettingsCommand::Snapcast(SnapcastSettingsCommand::SnapclientHost {
                host: "pc.local".to_owned(),
            }),
            GuiSettingsCommand::Snapcast(SnapcastSettingsCommand::SnapclientPort { port: None }),
            GuiSettingsCommand::Snapcast(SnapcastSettingsCommand::SnapclientSoundcard {
                soundcard: "alsa_output.hdmi".to_owned(),
            }),
            GuiSettingsCommand::Snapcast(SnapcastSettingsCommand::SnapclientLatency {
                latency_ms: Some(150),
            }),
            GuiSettingsCommand::Snapcast(SnapcastSettingsCommand::SnapclientLatency {
                latency_ms: None,
            }),
        ]
    );
}

/// The card's well that carries the attribute `name` (the marker a well
/// paints for the consumer's query).
fn well_with_attr<'a>(data: &'a SettingsCardData, name: &str) -> &'a SettingsWellData {
    data.body
        .iter()
        .find_map(|block| match block {
            SettingsCardBlock::Well(well) if well.attrs.iter().any(|attr| attr.name == name) => {
                Some(well)
            }
            _ => None,
        })
        .expect("the card paints the named well")
}

/// Contract (spec `gui-settings-screen`, PR 1091 review 2026-12-03): a press
/// into a Snapclient preference field arms the preferences hold, so the
/// field's blur drops it and Enter sends no setup command — the Snapclient
/// fields save each keystroke, so Enter has nothing left to send.
#[test]
fn a_press_into_a_snapclient_field_arms_the_preferences_hold() {
    let mut fixture = Fixture::new(ready());
    let data = fixture.card().clone();
    let content = services_frame(ready()).content;

    field(&data, "snapclientHost")
        .on_focus
        .expect("the field asks for the keyboard")
        .call(());
    assert_eq!(
        fixture.state.ui.peek().text_field,
        Some(SettingsForm::SnapcastPreferences),
        "the press arms the hold for the preferences form, not the setup form"
    );

    well_with_attr(&data, "data-settings-snapcast-preferences")
        .on_focus_out
        .expect("the well drops the hold")
        .call(());
    assert_eq!(
        fixture.state.ui.peek().text_field,
        None,
        "the well's blur matches the armed hold and drops it"
    );

    fixture.state.submit_settings_form(&content);
    assert_eq!(
        fixture.commands(),
        [],
        "Enter in a Snapclient field sends no setup command"
    );
}

/// Contract (change `snapclient-local-options`, spec `snapcast-snapclient` *The
/// Settings screen shows the local snapclient options*): the closed mixer and
/// player picks name the saved choice, and a setup that saves none shows the
/// default each argument falls back to.
#[test]
fn the_picks_name_the_saved_choice_or_the_default() {
    let saved = Fixture::new(GuiSettingsSnapcast {
        snapclient_player: mbv_config::Player::Alsa,
        snapclient_mixer: Some(Mixer::Script),
        ..ready()
    });
    assert_eq!(pick(saved.card(), "snapclientMixer").value, "script");
    assert_eq!(pick(saved.card(), "snapclientPlayer").value, "alsa");

    let unset = Fixture::new(ready());
    assert_eq!(
        mixer_pick(unset.card()).value,
        "Default",
        "no saved mixer paints the default the argument falls back to"
    );
    assert_eq!(
        pick(unset.card(), "snapclientPlayer").value,
        "pulse",
        "no saved player paints the Pulse player the command line names"
    );
}

/// Contract (the same spec requirement): the mixer menu offers the default row
/// and the four mixer values, with the saved one marked.
#[test]
fn the_mixer_menu_offers_the_default_and_the_four_mixers() {
    let mut fixture = Fixture::new(saved_mixer(Some(Mixer::Hardware)));
    let press = mixer_pick(fixture.card()).onpress;
    fixture.doc.vdom.in_runtime(move || press.call(()));

    let data = fixture.rebuilt_card();
    let pick = mixer_pick(&data);

    assert!(pick.expanded, "the press opens the mixer menu");
    assert_eq!(
        mixer_labels(pick),
        ["Default", "software", "hardware", "script", "none"]
    );
    assert_eq!(mixer_chosen(pick), ["hardware"]);
}

/// Contract (change `snapclient-local-options`): the player menu offers exactly
/// the two players, with the saved one marked.
#[test]
fn the_player_menu_offers_pulse_and_alsa() {
    let mut fixture = Fixture::new(saved_player(mbv_config::Player::Alsa));
    let press = pick(fixture.card(), "snapclientPlayer").onpress;
    fixture.doc.vdom.in_runtime(move || press.call(()));

    let data = fixture.rebuilt_card();
    let pick = pick(&data, "snapclientPlayer");

    assert!(pick.expanded, "the press opens the player menu");
    assert_eq!(pick_labels(pick), ["pulse", "alsa"]);
    assert_eq!(pick_chosen(pick), ["alsa"]);
}

/// Contract (change `snapclient-local-options` design D6): a press on a mixer
/// entry sends the Snapclient mixer command that saves it and signals the local
/// Owner.
#[test]
fn choosing_a_mixer_sends_the_mixer_command() {
    let mut fixture = Fixture::new(saved_mixer(Some(Mixer::Hardware)));
    let select = mixer_pick(fixture.card()).on_select;

    select.call(1);

    assert_eq!(
        fixture.commands(),
        [GuiSettingsCommand::Snapcast(
            SnapcastSettingsCommand::SnapclientMixer {
                mixer: Some(Mixer::Software),
            }
        )],
    );
}

/// Contract (change `snapclient-local-options`): the mixer menu's Default row is
/// the only way back to the built-in mixer, so it sends the clearing command —
/// `None`, with no `--mixer` argument.
#[test]
fn choosing_the_default_mixer_row_clears_the_mixer() {
    let mut fixture = Fixture::new(saved_mixer(Some(Mixer::Hardware)));
    let select = mixer_pick(fixture.card()).on_select;

    select.call(0);

    assert_eq!(
        fixture.commands(),
        [GuiSettingsCommand::Snapcast(
            SnapcastSettingsCommand::SnapclientMixer { mixer: None }
        )],
    );
}

/// Contract (the same spec requirement): a press on a player entry sends the
/// player command that saves it and signals the local Owner.
#[test]
fn choosing_a_player_sends_the_player_command() {
    let mut fixture = Fixture::new(ready());
    let select = pick(fixture.card(), "snapclientPlayer").on_select;

    select.call(1);

    assert_eq!(
        fixture.commands(),
        [GuiSettingsCommand::Snapcast(
            SnapcastSettingsCommand::SnapclientPlayer {
                player: mbv_config::Player::Alsa,
            }
        )],
    );
}

/// Contract (change `snapclient-local-options`, spec `snapcast-snapclient` *The
/// soundcard and the latency apply only to the ALSA player*): under the Pulse
/// player the soundcard and latency fields are absent from the paint and from
/// the cursor's stops, and the well states why.
#[test]
fn the_pulse_player_paints_no_soundcard_or_latency_field() {
    let pulse = Fixture::new(ready());
    assert_eq!(
        preference_field_names(pulse.card()),
        ["snapclientHost", "snapclientPort"],
        "the Pulse player paints neither ALSA field"
    );
    let content = services_frame(ready()).content;
    let ids: Vec<String> = settings_entries(&content, &[])
        .iter()
        .map(entry_id_string)
        .collect();
    for absent in ["snapclientSoundcard", "snapclientLatency"] {
        assert!(
            !ids.contains(&entry_id::service_field(SetupCard::Snapcast, absent)),
            "the cursor skips the {absent} field under the Pulse player"
        );
    }

    let alsa = Fixture::new(saved_player(mbv_config::Player::Alsa));
    assert_eq!(
        preference_field_names(alsa.card()),
        [
            "snapclientHost",
            "snapclientPort",
            "snapclientSoundcard",
            "snapclientLatency"
        ],
        "the ALSA player paints both fields it applies"
    );
    assert_eq!(
        note(alsa.card()),
        Some("The soundcard and latency need the ALSA player.".to_owned()),
        "the well states which player the two fields need"
    );
}

/// Contract (change `snapclient-local-options`): the latency field applies only
/// text that names an acceptable latency. A partial `1.`, a unit suffix, and a
/// value past the maximum send nothing, so the saved value stands; an empty
/// field clears the option.
#[test]
fn an_unparsable_latency_keeps_the_saved_value() {
    let mut fixture = Fixture::new(GuiSettingsSnapcast {
        snapclient_latency_ms: Some(150),
        ..saved_player(mbv_config::Player::Alsa)
    });
    let latency = field(fixture.card(), "snapclientLatency").clone();

    latency.on_input.call("1.".to_owned());
    latency.on_input.call("15ms".to_owned());
    latency.on_input.call("5000".to_owned());

    assert_eq!(
        fixture.commands(),
        [] as [GuiSettingsCommand; 0],
        "no unparsable or oversized latency clears the field"
    );

    latency.on_input.call(String::new());

    assert_eq!(
        fixture.commands(),
        [GuiSettingsCommand::Snapcast(
            SnapcastSettingsCommand::SnapclientLatency { latency_ms: None }
        )],
        "an empty field is the one clear"
    );
}
