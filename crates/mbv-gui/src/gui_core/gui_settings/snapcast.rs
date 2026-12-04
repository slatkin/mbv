//! The Snapcast Service's commands in the Services section (spec
//! `gui-settings-screen`, `add-snapcast-service`): its setup form, its remove
//! confirmation, and its play-here preference with the Snapclient overrides.
//! The upstream `ServiceEntry` set in `mbv-ui-model` is closed, so Snapcast
//! takes its own command surface; each command calls the one `App` intent that
//! owns the work, so the GUI and the core validate and save with one code path.

use crate::gui_core::GuiCore;

/// One Snapcast Service command: the setup form, the remove confirmation, and
/// the play-here preference with the Snapclient overrides. The set is closed,
/// so a new command is one variant here and one arm in each of its two
/// matches, and nothing else changes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SnapcastSettingsCommand {
    /// Fill the Snapcast setup form with the host and port, opening the form
    /// while it is closed (spec `gui-settings-screen`): the Set up and Replace
    /// controls start from the saved setup, and the Clear action empties it.
    SetupForm { host: String, port: String },
    /// Change the Snapcast setup form's host field (the field's own
    /// keystroke): only the edited field rides the command, so a keystroke in
    /// one field never carries the other field's value captured at a stale
    /// render.
    SetupHost { host: String },
    /// Change the Snapcast setup form's port field, as
    /// [`SnapcastSettingsCommand::SetupHost`] does for the host.
    SetupPort { port: String },
    /// Change the Snapcast setup form's CA file field (change
    /// `add-snapcast-wss`), as [`SnapcastSettingsCommand::SetupHost`] does
    /// for the host.
    SetupCaFile { path: String },
    /// Change the Snapcast setup form's client certificate field.
    SetupCertFile { path: String },
    /// Change the Snapcast setup form's client key field.
    SetupKeyFile { path: String },
    /// Submit the Snapcast setup form through the shared validation, which
    /// shows its progress and its error.
    Submit,
    /// Test the typed Snapcast setup against its Snapserver without saving it,
    /// as the Emby setup test does for Emby.
    Test { host: String, port: String },
    /// Abandon the Snapcast setup form.
    CancelSetup,
    /// Raise the Snapcast remove confirmation.
    Remove,
    /// Set the Snapclient host override; an empty host clears it, so the
    /// Snapclient connects to the Snapcast host.
    SnapclientHost { host: String },
    /// Set the Snapclient port override; `None` clears it, so the Snapclient
    /// connects to the default streaming port 1704.
    SnapclientPort { port: Option<u16> },
    /// Set the Snapclient player, the audio backend the local Snapclient
    /// drives: the soundcard and latency options apply only under `Alsa`.
    SnapclientPlayer { player: mbv_config::Player },
    /// Set the Snapclient mixer; `None` clears it, so the local Snapclient
    /// uses its built-in default mixer (design D7).
    SnapclientMixer { mixer: Option<mbv_config::Mixer> },
    /// Set the Snapclient soundcard; an empty field clears it, so the local
    /// Snapclient opens its default audio device (design D7).
    SnapclientSoundcard { soundcard: String },
    /// Set the Snapclient latency in milliseconds; `None` clears it, so the
    /// Snapclient applies its default latency (design D7).
    SnapclientLatency { latency_ms: Option<u32> },
}

impl GuiCore {
    /// Run the one `App` action a Snapcast command names: every variant has
    /// its own arm, so a new command cannot reach the App through a wildcard.
    pub(super) fn apply_gui_settings_snapcast_command(&mut self, command: SnapcastSettingsCommand) {
        match command {
            SnapcastSettingsCommand::SetupForm { host, port } => {
                self.apply_gui_settings_snapcast_setup_form(host, port);
            }
            SnapcastSettingsCommand::SetupHost { host } => {
                self.apply_gui_settings_snapcast_setup_host(host);
            }
            SnapcastSettingsCommand::SetupPort { port } => {
                self.apply_gui_settings_snapcast_setup_port(port);
            }
            SnapcastSettingsCommand::SetupCaFile { path } => {
                self.app.fill_snapcast_setup_ca_file(path);
            }
            SnapcastSettingsCommand::SetupCertFile { path } => {
                self.app.fill_snapcast_setup_cert_file(path);
            }
            SnapcastSettingsCommand::SetupKeyFile { path } => {
                self.app.fill_snapcast_setup_key_file(path);
            }
            SnapcastSettingsCommand::Submit => self.apply_gui_settings_snapcast_submit(),
            SnapcastSettingsCommand::Test { host, port } => {
                self.apply_gui_settings_snapcast_test(&host, &port);
            }
            SnapcastSettingsCommand::CancelSetup => {
                self.apply_gui_settings_snapcast_cancel_setup();
            }
            SnapcastSettingsCommand::Remove => self.apply_gui_settings_snapcast_remove(),
            SnapcastSettingsCommand::SnapclientHost { host } => {
                self.apply_gui_settings_snapcast_snapclient_host(&host);
            }
            SnapcastSettingsCommand::SnapclientPort { port } => {
                self.apply_gui_settings_snapcast_snapclient_port(port);
            }
            SnapcastSettingsCommand::SnapclientPlayer { player } => {
                self.apply_gui_settings_snapcast_snapclient_player(player);
            }
            SnapcastSettingsCommand::SnapclientMixer { mixer } => {
                self.apply_gui_settings_snapcast_snapclient_mixer(mixer);
            }
            SnapcastSettingsCommand::SnapclientSoundcard { soundcard } => {
                self.apply_gui_settings_snapcast_snapclient_soundcard(&soundcard);
            }
            SnapcastSettingsCommand::SnapclientLatency { latency_ms } => {
                self.apply_gui_settings_snapcast_snapclient_latency(latency_ms);
            }
        }
    }

    /// Fill the Snapcast setup form, opening it while it is closed: the shared
    /// submit then validates the typed host and port.
    pub(super) fn apply_gui_settings_snapcast_setup_form(&mut self, host: String, port: String) {
        self.app.fill_snapcast_setup_form(host, port);
    }

    /// Change the Snapcast setup form's host field, as its field's keystroke
    /// reports it: only the edited field changes.
    pub(super) fn apply_gui_settings_snapcast_setup_host(&mut self, host: String) {
        self.app.fill_snapcast_setup_host(host);
    }

    /// Change the Snapcast setup form's port field, as its field's keystroke
    /// reports it: only the edited field changes.
    pub(super) fn apply_gui_settings_snapcast_setup_port(&mut self, port: String) {
        self.app.fill_snapcast_setup_port(port);
    }

    /// Submit the Snapcast setup form through the shared validation.
    pub(super) fn apply_gui_settings_snapcast_submit(&mut self) {
        self.app.submit_snapcast_setup();
    }

    /// Test the typed Snapcast setup against its Snapserver without saving it.
    pub(super) fn apply_gui_settings_snapcast_test(&mut self, host: &str, port: &str) {
        self.app.test_snapcast_setup(host, port);
    }

    /// Abandon the Snapcast setup form, cancelling its validation.
    pub(super) fn apply_gui_settings_snapcast_cancel_setup(&mut self) {
        self.app.cancel_snapcast_setup();
    }

    /// Raise the Snapcast remove confirmation; the confirmation's own answer
    /// clears the setup.
    pub(super) fn apply_gui_settings_snapcast_remove(&mut self) {
        self.app.request_snapcast_removal();
    }

    /// Save the Snapclient host override, saved and sent at once.
    pub(super) fn apply_gui_settings_snapcast_snapclient_host(&mut self, host: &str) {
        self.app.snapcast_set_snapclient_host(host);
    }

    /// Save the Snapclient port override, saved and sent at once.
    pub(super) fn apply_gui_settings_snapcast_snapclient_port(&mut self, port: Option<u16>) {
        self.app.snapcast_set_snapclient_port(port);
    }

    /// Save the Snapclient player, saved and sent at once.
    pub(super) fn apply_gui_settings_snapcast_snapclient_player(
        &mut self,
        player: mbv_config::Player,
    ) {
        self.app.snapcast_set_snapclient_player(player);
    }

    /// Save the Snapclient mixer, saved and sent at once.
    pub(super) fn apply_gui_settings_snapcast_snapclient_mixer(
        &mut self,
        mixer: Option<mbv_config::Mixer>,
    ) {
        self.app.snapcast_set_snapclient_mixer(mixer);
    }

    /// Save the Snapclient soundcard, saved and sent at once.
    pub(super) fn apply_gui_settings_snapcast_snapclient_soundcard(&mut self, soundcard: &str) {
        self.app.snapcast_set_snapclient_soundcard(soundcard);
    }

    /// Save the Snapclient latency, saved and sent at once.
    pub(super) fn apply_gui_settings_snapcast_snapclient_latency(
        &mut self,
        latency_ms: Option<u32>,
    ) {
        self.app.snapcast_set_snapclient_latency_ms(latency_ms);
    }
}
