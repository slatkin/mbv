//! The GUI Settings screen's frame content (`add-gui-settings-screen` design
//! D9): the F2 rows of the open section, and the Services, Feeds, Keys, and
//! Playlists sections' data. The frame's wire DTOs in `mbv-gui` translate
//! these one-to-one. Every projection reads stable identities — the
//! `SettingKey` name, the feed URL, the action id, the playlist id — and the
//! setup form carries no password and no API key.

use mbv_queue::FeedKind;
use mbv_ui_model::context_menu::MultiSelectKind;
use mbv_ui_model::settings::{
    ServiceEntry, SettingKey, SettingValueKind, setting_flag, setting_kind, setting_label,
    setting_value,
};
use mbv_ui_model::ui_util::{SUBTITLE_MODES, lang_cycle};

use crate::gui_core::GuiCore;
use mbv_client_core::forms::FormRefusal;
use mbv_client_core::state::shell_reads::{SetupAttempt, SetupFormDraft, SetupService};
use mbv_core::service_runtime::ServiceState;

use super::GuiSettingsState;
use super::library_icons::GuiSettingsLibraryIconProjection;

/// The value settings the GUI picks from a list (`add-gui-settings-screen`
/// design D13): the subtitle mode and the two language preferences. This is the
/// one declaration the pick row's kind, its projected value list, and the
/// `setValue` arm's acceptance share.
const PICK_KEYS: [SettingKey; 3] = [
    SettingKey::SubtitleMode,
    SettingKey::SubtitleLanguage,
    SettingKey::AudioLanguage,
];

/// Whether `key` is a value setting the GUI picks from a list (design D13).
#[must_use]
fn is_pick_key(key: SettingKey) -> bool {
    PICK_KEYS.contains(&key)
}

/// The values a pick row lists (design D13): the subtitle modes in the order
/// the TUI cycles through them, or `""` (painted as Any) plus My languages.
/// `None` for a row that is no pick, so the frame carries no list for it and
/// `setValue` accepts no value.
#[must_use]
pub fn gui_settings_values(key: SettingKey, my_languages: &[String]) -> Option<Vec<String>> {
    if !is_pick_key(key) {
        return None;
    }
    if key == SettingKey::SubtitleMode {
        return Some(
            SUBTITLE_MODES
                .iter()
                .map(std::string::ToString::to_string)
                .collect(),
        );
    }
    Some(
        lang_cycle(my_languages)
            .into_iter()
            .map(std::string::ToString::to_string)
            .collect(),
    )
}

/// One F2 row the Settings frame carries (design D9): the setting's stable
/// name, its label, how the row edits it, its value text, and — for a toggle —
/// the flag the row paints.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuiSettingsRowProjection {
    pub key: SettingKey,
    pub label: String,
    pub kind: GuiSettingsRowKind,
    pub value: String,
    pub flag: Option<bool>,
    /// The choice list's loaded choices (design D9). `None` until the
    /// section's load lands (row 5.1), and for a row that is no choice list.
    pub choices: Option<Vec<GuiSettingsChoiceProjection>>,
    /// The kind an `applyChoices` names for this row's choice list (design D11
    /// *Choice kind*): `None` for a row that is no choice list. Each client
    /// reads this kind from the frame instead of deriving it from `key`.
    pub choices_kind: Option<MultiSelectKind>,
    /// The values a pick row lists (design D13), `None` for a row that is no
    /// pick. The row's current value is one of these entries, and the
    /// `setValue` command accepts only one of them.
    pub values: Option<Vec<String>>,
}

/// The ways an F2 row is edited (design D9, D13): a toggle, a cycle, a
/// stepper, a pick from a value list, a choice list, or an action. `Info` is a
/// read-only row that takes no edit (the version rows).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GuiSettingsRowKind {
    Toggle,
    Cycle,
    Stepper,
    Pick,
    ChoiceList,
    Action,
    Info,
}

/// One choice of a choice-list row (design D9); `id` is the value the config
/// list stores.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuiSettingsChoiceProjection {
    pub id: String,
    pub label: String,
    pub selected: bool,
}

/// One routable library of the Library section's routes list (design D9):
/// `library` is the lowercased name the saved route table is keyed by — the
/// `assignRoute` command's identity — and `endpoint` the device route the
/// library is assigned to, `None` while it uses the automatic route.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuiSettingsRouteProjection {
    pub library: String,
    pub name: String,
    pub endpoint: Option<String>,
}

impl From<(String, String, Option<String>)> for GuiSettingsRouteProjection {
    fn from((library, name, endpoint): (String, String, Option<String>)) -> Self {
        Self {
            library,
            name,
            endpoint,
        }
    }
}

/// One candidate device of the selected library (design D9): `name` is the
/// device the `assignRoute` command names and `endpoint` the direct-connect
/// endpoint it saves, `None` when the device is not currently routable.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuiSettingsRouteDeviceProjection {
    pub name: String,
    pub endpoint: Option<String>,
}

impl From<(String, Option<String>)> for GuiSettingsRouteDeviceProjection {
    fn from((name, endpoint): (String, Option<String>)) -> Self {
        Self { name, endpoint }
    }
}

/// The Library section's content (design D9, and `add-miniview-navigation-rail`
/// design D6 for the icons): its F2 choice rows, the routable libraries with
/// their assigned devices, the selected library, that library's candidate
/// devices once `routeDevices` ran for it, and the presented libraries with
/// their icons. The `LibraryRoutes` F2 row is absent: its TUI popup's work lives
/// inline here, and its activation would raise an overlay the GUI drops.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuiSettingsLibraryProjection {
    pub rows: Vec<GuiSettingsRowProjection>,
    pub routes: Option<Vec<GuiSettingsRouteProjection>>,
    pub selected: Option<String>,
    pub devices: Option<Vec<GuiSettingsRouteDeviceProjection>>,
    pub icons: Vec<GuiSettingsLibraryIconProjection>,
}

/// The attempt a setup form runs (change `unify-service-setup-lifecycle`,
/// design D5): none, a Save's validation, or a Test. The two attempts differ
/// only in the Save button's busy label, so one fact carries both.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GuiSetupAttempt {
    /// No attempt runs: Save and Test both act.
    #[default]
    Idle,
    /// A Save's validation runs.
    Saving,
    /// A Test runs, which arms no Save busy flag of its own.
    Testing,
}

impl GuiSetupAttempt {
    /// Whether an attempt runs, which holds Save and Test unavailable.
    #[must_use]
    pub fn running(self) -> bool {
        !matches!(self, Self::Idle)
    }

    /// Whether the Save's own validation runs, which paints the Save button's
    /// busy label.
    #[must_use]
    pub fn saving(self) -> bool {
        matches!(self, Self::Saving)
    }
}

/// The attempt a form's draft reports (design D5): a Save's busy flag outranks
/// a Test's running text, because no submit arms both.
#[must_use]
fn setup_attempt(busy: bool, running: bool) -> GuiSetupAttempt {
    if busy {
        GuiSetupAttempt::Saving
    } else if running {
        GuiSetupAttempt::Testing
    } else {
        GuiSetupAttempt::Idle
    }
}

/// Maps the core's setup attempt to the GUI's attempt until `GuiSetupAttempt`
/// is removed (change `collapse-service-setup-lifecycle`, row 7.2).
#[must_use]
fn gui_setup_attempt(attempt: SetupAttempt) -> GuiSetupAttempt {
    match attempt {
        SetupAttempt::Idle => GuiSetupAttempt::Idle,
        SetupAttempt::Saving => GuiSetupAttempt::Saving,
        SetupAttempt::Testing => GuiSetupAttempt::Testing,
    }
}

/// The Snapcast Service's content (spec `gui-settings-screen`, `add-snapcast-
/// service`): its state, the saved setup, the play-here preference with its
/// Snapclient overrides, and the open setup form's facts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuiSettingsSnapcastProjection {
    /// The Service's state label, as the TUI paints it.
    pub state: &'static str,
    /// Whether the Service is enabled in `[services]` (change
    /// `per-source-settings-pages`, design D5/D8): a disabled Service paints
    /// its connection settings inactive and reports `Disabled`.
    pub enabled: bool,
    /// The saved Snapserver host; `None` while Snapcast is Not configured.
    pub host: Option<String>,
    /// The saved control port; `None` while Snapcast is Not configured.
    pub port: Option<u16>,
    /// Whether the local Owner process runs a Snapclient.
    pub play_here: bool,
    /// The saved Snapclient host override; `None` while it defaults to the
    /// Snapcast host.
    pub snapclient_host: Option<String>,
    /// The saved Snapclient port override; `None` while it defaults to 1704.
    pub snapclient_port: Option<u16>,
    /// The saved Snapclient player: the audio backend the local Snapclient
    /// drives, and the one its soundcard and latency fields depend on.
    pub snapclient_player: mbv_config::Player,
    /// The saved Snapclient mixer; `None` while it uses its built-in default.
    pub snapclient_mixer: Option<mbv_config::Mixer>,
    /// The saved Snapclient soundcard; `None` while it opens the default
    /// device.
    pub snapclient_soundcard: Option<String>,
    /// The saved Snapclient latency in milliseconds; `None` while it applies
    /// the default latency.
    pub snapclient_latency_ms: Option<u32>,
    /// Whether the saved setup connects over TLS, which makes the setup port
    /// the Snapclient's default stream port.
    pub tls: bool,
    /// How many times this run saved Snapcast's setup or confirmed its
    /// removal (change `unify-service-setup-lifecycle`, design D4): the window
    /// refills the setup fields when it rises. A Play here toggle leaves it
    /// where it was.
    pub saved: u64,
    /// The setup form's facts, which the always-visible fields paint.
    pub setup: GuiSettingsSnapcastSetupProjection,
}

impl GuiSettingsSnapcastProjection {
    /// Whether Snapcast has a saved setup, which gates the Test and Clear
    /// actions and the Snapclient fields' paint.
    #[must_use]
    pub fn configured(&self) -> bool {
        self.host.is_some()
    }
}

/// The Snapcast setup form's facts (spec `gui-settings-screen`, the
/// always-visible forms): the typed host and port, the certificate paths
/// (change `add-snapcast-wss`), no secret, the committed setup as the same
/// five fields (which the dirty rule compares against),
/// the attempt's progress text, and the required check's refusal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuiSettingsSnapcastSetupProjection {
    pub host: String,
    pub port: String,
    pub ca_file: String,
    pub cert_file: String,
    pub key_file: String,
    pub committed: [String; 11],
    /// The attempt the form runs. Its progress and its result are toasts, so
    /// the form paints neither (change `unify-service-setup-lifecycle`, design
    /// D5).
    pub attempt: GuiSetupAttempt,
    /// The required or format check's refusal, naming the field it paints
    /// under (design D11).
    pub refusal: Option<FormRefusal>,
}

/// One Service's facts (design D9): its state and enabled flag, which its
/// own Settings page paints (change `per-source-settings-pages`, design D5).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuiSettingsServiceProjection {
    pub entry: ServiceEntry,
    pub state: &'static str,
    /// Whether the Service is enabled in `[services]` (change
    /// `per-source-settings-pages`, design D5): the Service page's Enable
    /// toggle paints this flag, and a disabled Service carries the `Disabled`
    /// state label.
    pub enabled: bool,
}

/// Whether the committed OPDS server answers the `KOSync` probe (change
/// `add-opds-ebook-reader`, design D3): the fact the page's indicator paints.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GuiSettingsKosyncProjection {
    Available,
    Unavailable,
}

impl GuiSettingsKosyncProjection {
    /// The indicator's label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Available => "KOSync: Available",
            Self::Unavailable => "KOSync: Unavailable",
        }
    }
}

/// The OPDS page's content (change `add-opds-ebook-reader`, design D3): the
/// catalog's state label, its `[services]` flag, its setup form's facts, and
/// the `KOSync` indicator's fact. The catalog is no `ServiceEntry` row — its
/// destination is not a playback Service — so the page reads this struct, as
/// Snapcast's page reads its own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuiSettingsOpdsProjection {
    /// The catalog's state label, as the TUI paints a Service's.
    pub state: &'static str,
    /// Whether the catalog is enabled in `[services]`.
    pub enabled: bool,
    /// Whether the committed server answers `KOSync`.
    pub kosync: GuiSettingsKosyncProjection,
    /// The setup form's facts.
    pub setup: GuiSettingsSetupProjection,
}

/// One Service's always-visible setup form's facts (design D9, the Service
/// page's visible fields): the committed server URL and username the fields
/// revert to, whether a saved setup exists (which gates the Test and Clear
/// buttons), whether a saved credential exists (which the password and API
/// key fields show as saved, change `per-source-settings-pages`), the
/// attempt's progress text, and the required check's refusal. No result line
/// crosses it: a Save's or Test's outcome is a toast (change
/// `unify-service-setup-lifecycle`, design D5). No secret crosses it: the
/// credential's value never leaves the core.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuiSettingsSetupProjection {
    pub committed_server_url: String,
    pub committed_username: String,
    pub configured: bool,
    pub credential_present: bool,
    /// How many times this run saved the Service's setup or confirmed its
    /// removal (change `unify-service-setup-lifecycle`, design D4): the
    /// window refills the setup fields when it rises. It is not the setup
    /// revision.
    pub saved: u64,
    /// The attempt the form runs. Its progress and its result are toasts, so
    /// the form paints neither.
    pub attempt: GuiSetupAttempt,
    /// The required check's refusal, naming the field it paints under (design
    /// D11).
    pub refusal: Option<FormRefusal>,
    /// The Library layout in force, in the form's own value grammar
    /// ([`mbv_client_core::forms::LAYOUT_GROUPED`] or
    /// [`mbv_client_core::forms::LAYOUT_ALBUM_ONLY`]): the Emby and Subsonic
    /// forms' picks seed from it (change `unify-service-setup-lifecycle`,
    /// design D9), and the disabled page shows it. Audiobookshelf's form paints
    /// no pick, so its layout is empty.
    pub layout: String,
}

/// The Feeds section's content (design D9): the subscriptions, addressed by
/// URL, and whether an add is in flight.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuiSettingsFeedsProjection {
    pub subscriptions: Vec<GuiSettingsFeedProjection>,
    pub adding: bool,
}

/// One feed subscription (design D9).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuiSettingsFeedProjection {
    pub name: String,
    pub url: String,
    pub kind: FeedKind,
}

/// The Keys section's content (design D9): the prefix chord, one row for each
/// `AllClients` action, and the last refusal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuiSettingsKeysProjection {
    pub prefix: Option<String>,
    pub rows: Vec<GuiSettingsKeyRowProjection>,
    /// The last refused edit (design D9). `None` until row 5.4 stores one.
    pub refusal: Option<GuiSettingsKeyRefusalProjection>,
}

/// One Keys row (design D9): the action's stable id and label, its section,
/// the effective router chords, its prefix-namespace chord, and the two flags
/// the row marks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuiSettingsKeyRowProjection {
    pub id: &'static str,
    pub label: String,
    pub section: &'static str,
    pub chords: Vec<String>,
    pub prefix_chord: Option<String>,
    pub changed: bool,
    pub prefix_addressable: bool,
}

/// A refused Keys edit (design D9): the action's id and the refusal text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuiSettingsKeyRefusalProjection {
    pub action: String,
    pub text: String,
}

impl GuiCore {
    /// The open section's F2 rows (design D9): the shown keys in paint order,
    /// each with its label, kind, value text, toggle flag, and — for a choice
    /// list — the choices the section's load cached. The `LibraryRoutes` row
    /// is never projected: the GUI's Library section does that work inline
    /// (design D9).
    #[must_use]
    pub fn gui_settings_rows(&self) -> Vec<GuiSettingsRowProjection> {
        let Some(state) = self.gui_settings() else {
            return Vec::new();
        };
        let ui = self.app.ui_config_snapshot();
        let app = &self.app;
        app.with_config(|cfg| {
            state
                .section
                .shown_rows()
                .into_iter()
                .filter(|key| *key != SettingKey::LibraryRoutes)
                .map(|key| GuiSettingsRowProjection {
                    key,
                    label: setting_label(key).to_string(),
                    kind: gui_settings_row_kind(key),
                    value: if setting_kind(key) == SettingValueKind::Info {
                        app.version_row_value(key)
                    } else {
                        setting_value(key, cfg, &ui)
                    },
                    flag: setting_flag(key, cfg),
                    choices: gui_settings_row_choices(state, key)
                        .map(<[GuiSettingsChoiceProjection]>::to_vec),
                    choices_kind: key.multiselect_kind(),
                    values: gui_settings_values(key, &cfg.my_languages),
                })
                .collect()
        })
    }

    /// One Service's facts (design D9): its state and enabled flag. Its
    /// Settings page paints the state and the Enable toggle (change
    /// `per-source-settings-pages`, design D5).
    #[must_use]
    pub fn gui_settings_service(&self, entry: ServiceEntry) -> GuiSettingsServiceProjection {
        GuiSettingsServiceProjection {
            entry,
            state: self.app.service_state_label(entry),
            enabled: self.app.service_enabled(entry.service()),
        }
    }

    /// The Snapcast Service's content (spec `gui-settings-screen`): its state,
    /// the saved setup, the play-here preference and its Snapclient overrides,
    /// and its setup form's facts. The form carries no secret; while no form
    /// is mounted the facts are the committed setup's, so the always-visible
    /// fields show the saved values.
    #[must_use]
    pub fn gui_settings_snapcast(&self) -> GuiSettingsSnapcastProjection {
        let read = self.app.snapcast_service_read();
        let draft = self.app.snapcast_setup_draft();
        let committed = self.app.snapcast_committed_setup_fields();
        let [host, port, ca_file, cert_file, key_file, ..] = draft
            .as_ref()
            .map_or_else(|| committed.clone(), |draft| draft.fields.clone());
        let setup = GuiSettingsSnapcastSetupProjection {
            host,
            port,
            ca_file,
            cert_file,
            key_file,
            committed,
            attempt: setup_attempt(
                draft.as_ref().is_some_and(|draft| draft.busy),
                draft.as_ref().is_some_and(|draft| draft.running.is_some()),
            ),
            refusal: draft.as_ref().and_then(|draft| draft.refusal.clone()),
        };
        GuiSettingsSnapcastProjection {
            state: snapcast_state_label(read.state),
            enabled: self.app.service_enabled(mbv_config::Service::Snapcast),
            host: read.host,
            port: read.port,
            play_here: read.play_here,
            snapclient_host: read.snapclient_host,
            snapclient_port: read.snapclient_port,
            snapclient_player: read.snapclient_player,
            snapclient_mixer: read.snapclient_mixer,
            snapclient_soundcard: read.snapclient_soundcard,
            snapclient_latency_ms: read.snapclient_latency_ms,
            tls: read.tls,
            saved: self.app.snapcast_setup_saved_count(),
            setup,
        }
    }

    /// The Emby page's content (design D5): its setup form's facts. While no
    /// form is mounted the facts are the committed setup's, so the
    /// always-visible fields show the saved values. The form carries the
    /// server URL only — never a password or an API key.
    #[must_use]
    pub fn gui_settings_emby_setup(&self) -> GuiSettingsSetupProjection {
        let committed = self.app.emby_setup_committed();
        let base = GuiSettingsSetupProjection {
            committed_server_url: committed.server_url,
            committed_username: committed.username,
            configured: committed.configured,
            credential_present: committed.credential_present,
            saved: self.app.emby_setup_saved_count(),
            attempt: GuiSetupAttempt::Idle,
            refusal: None,
            // The committed layout, in the form's own grammar: the pick shows
            // the shape in force until the user picks another (change
            // `unify-service-setup-lifecycle`, design D9).
            layout: self
                .app
                .with_config(|config| {
                    mbv_client_core::forms::layout_for_levels(&config.music_levels)
                })
                .to_owned(),
        };
        match self.app.emby_setup_draft() {
            Some(SetupFormDraft::Emby {
                busy,
                running,
                refusal,
                ..
            }) => GuiSettingsSetupProjection {
                attempt: setup_attempt(busy, running.is_some()),
                refusal,
                ..base
            },
            _ => base,
        }
    }

    /// The Audiobookshelf page's content (design D5): its setup form's facts,
    /// as [`GuiCore::gui_settings_emby_setup`] is for Emby.
    #[must_use]
    pub fn gui_settings_audiobookshelf_setup(&self) -> GuiSettingsSetupProjection {
        let committed = self.app.audiobookshelf_setup_committed();
        let base = GuiSettingsSetupProjection {
            committed_server_url: committed.server_url,
            committed_username: committed.username,
            configured: committed.configured,
            credential_present: committed.credential_present,
            saved: self.app.audiobookshelf_setup_saved_count(),
            attempt: GuiSetupAttempt::Idle,
            refusal: None,
            layout: String::new(),
        };
        match self.app.audiobookshelf_setup_draft() {
            Some(SetupFormDraft::Audiobookshelf {
                busy,
                running,
                refusal,
                ..
            }) => GuiSettingsSetupProjection {
                attempt: setup_attempt(busy, running.is_some()),
                refusal,
                ..base
            },
            _ => base,
        }
    }

    /// The Subsonic page's content (change `add-subsonic-service`, design D9):
    /// its setup form's facts, as [`GuiCore::gui_settings_emby_setup`] is for
    /// Emby. The password never crosses it.
    #[must_use]
    pub fn gui_settings_subsonic_setup(&self) -> GuiSettingsSetupProjection {
        let committed = self.app.subsonic_setup_committed();
        let status = self.app.setup_status(SetupService::Subsonic);
        GuiSettingsSetupProjection {
            committed_server_url: committed.server_url,
            committed_username: committed.username,
            configured: committed.configured,
            credential_present: committed.credential_present,
            saved: status.saved,
            attempt: gui_setup_attempt(status.attempt),
            refusal: status.refusal,
            // The committed layout, in the form's own grammar: the pick shows
            // the shape in force until the user picks another (change
            // `unify-service-setup-lifecycle`, design D9).
            layout: self
                .app
                .with_config(|config| {
                    mbv_client_core::forms::layout_for_levels(&config.subsonic_music.levels)
                })
                .to_owned(),
        }
    }

    /// The OPDS page's content (change `add-opds-ebook-reader`, design D3): the
    /// catalog's state label, its `[services]` flag, its setup form's facts, and
    /// whether its server answers `KOSync`. The password never crosses it: the
    /// form's third field carries the user's typing alone, and the committed
    /// record's credential stays in the secret store.
    #[must_use]
    pub fn gui_settings_opds(&self) -> GuiSettingsOpdsProjection {
        let setup = self.gui_settings_opds_setup();
        GuiSettingsOpdsProjection {
            state: self.app.opds_service_state().label(),
            enabled: self.app.service_enabled(mbv_config::Service::Opds),
            kosync: if self.app.opds_kosync_available() {
                GuiSettingsKosyncProjection::Available
            } else {
                GuiSettingsKosyncProjection::Unavailable
            },
            setup,
        }
    }

    /// The OPDS setup form's facts, as
    /// [`GuiCore::gui_settings_subsonic_setup`] is for Subsonic. The catalog has
    /// no Library layout, so the form paints no pick and its layout is empty.
    #[must_use]
    pub fn gui_settings_opds_setup(&self) -> GuiSettingsSetupProjection {
        let committed = self.app.opds_setup_committed();
        let base = GuiSettingsSetupProjection {
            committed_server_url: committed.server_url,
            committed_username: committed.username,
            configured: committed.configured,
            credential_present: committed.credential_present,
            saved: self.app.opds_setup_saved_count(),
            attempt: GuiSetupAttempt::Idle,
            refusal: None,
            layout: String::new(),
        };
        match self.app.opds_setup_draft() {
            Some(SetupFormDraft::Opds {
                busy,
                running,
                refusal,
                ..
            }) => GuiSettingsSetupProjection {
                attempt: setup_attempt(busy, running.is_some()),
                refusal,
                ..base
            },
            _ => base,
        }
    }

    /// The Feeds section's content (design D9): the subscriptions from the
    /// config, and whether an add is in flight.
    #[must_use]
    pub fn gui_settings_feeds(&self) -> GuiSettingsFeedsProjection {
        let subscriptions = self.app.with_config(|cfg| {
            cfg.feeds
                .iter()
                .map(|sub| GuiSettingsFeedProjection {
                    name: sub.name.clone(),
                    url: sub.url.clone(),
                    kind: sub.kind,
                })
                .collect()
        });
        let adding = self.app.feeds_manage_pending_add().is_some();
        GuiSettingsFeedsProjection {
            subscriptions,
            adding,
        }
    }

    /// The Keys section's content (design D9): the prefix, then one row for
    /// each `AllClients` action in the shared section order. A `TuiOnly`
    /// action is absent, and a collision with one is still refused at load
    /// (design D4).
    #[must_use]
    pub fn gui_settings_keys(&self) -> GuiSettingsKeysProjection {
        self.app.with_config(|config| {
            let keybinds = &config.keybinds;
            let rows = mbv_keybinds::KEY_SECTIONS
                .iter()
                .flat_map(|section| {
                    mbv_keybinds::KEYBIND_ACTIONS
                        .iter()
                        .filter(move |action| action.section == *section)
                })
                .filter(|action| action.scope == mbv_keybinds::ActionScope::AllClients)
                .map(|action| GuiSettingsKeyRowProjection {
                    id: action.id,
                    label: action.id.to_string(),
                    section: action.section.name(),
                    chords: keybinds
                        .router_chords(action)
                        .iter()
                        .map(std::string::ToString::to_string)
                        .collect(),
                    prefix_chord: keybinds
                        .prefix_assignment(action.id)
                        .map(|chord| chord.to_string()),
                    changed: keybinds
                        .router_override(action.id)
                        .is_some_and(|chord| !action.parsed_default_chords().contains(&chord)),
                    prefix_addressable: action.prefix_addressable,
                })
                .collect();
            GuiSettingsKeysProjection {
                prefix: keybinds.prefix.map(|chord| chord.to_string()),
                rows,
                refusal: self.gui_settings().and_then(|state| state.refusal.clone()),
            }
        })
    }

    /// The Library section's content (design D9, design D6 of
    /// `add-miniview-navigation-rail`): its F2 choice rows, the routable
    /// libraries, the selected library, that library's candidate devices, and
    /// the presented libraries with their icons. The front end sends
    /// `routeDevices` when the user selects a library, `assignRoute` for the
    /// device the user picks, and `setLibraryIcon` for an icon choice.
    #[must_use]
    pub fn gui_settings_library(&self) -> GuiSettingsLibraryProjection {
        let state = self.gui_settings();
        GuiSettingsLibraryProjection {
            rows: self.gui_settings_rows(),
            routes: state.and_then(|state| state.routes.clone()),
            selected: state.and_then(|state| state.route_selection.clone()),
            devices: state.and_then(|state| state.route_devices.clone()),
            icons: self.gui_settings_library_icons(),
        }
    }
}

/// A Snapcast Service state's label, the twin of the core's own
/// `service_state_label` (the closed `ServiceEntry` row set does not carry
/// Snapcast, so the section labels its state here). The Snapcast screen reads
/// the same label through this function. Both answer with
/// [`ServiceState::label`], so neither can word a state differently.
pub(crate) fn snapcast_state_label(state: ServiceState) -> &'static str {
    state.label()
}

/// The choices a row paints (design D9): `None` for a row that is no choice
/// list, and for one whose load has not landed yet. The slice borrows the
/// state; the row's DTO copies it once, when the section is built (design D10).
fn gui_settings_row_choices(
    state: &GuiSettingsState,
    key: SettingKey,
) -> Option<&[GuiSettingsChoiceProjection]> {
    let kind = key.multiselect_kind()?;
    state.choices(kind)
}

/// How an F2 row is edited (design D9, D13). A boolean row is a toggle, the
/// three value rows are picks from their list, a stepper row a stepper, and a
/// collection row a choice list — except the three collection rows that run an
/// action. The two navigation keys (`Services`, `Keys`) never reach a row:
/// their sections carry their own content.
fn gui_settings_row_kind(key: SettingKey) -> GuiSettingsRowKind {
    if is_pick_key(key) {
        return GuiSettingsRowKind::Pick;
    }
    match setting_kind(key) {
        SettingValueKind::Boolean => GuiSettingsRowKind::Toggle,
        SettingValueKind::Text => GuiSettingsRowKind::Cycle,
        SettingValueKind::Stepper => GuiSettingsRowKind::Stepper,
        SettingValueKind::Collection
            if matches!(
                key,
                SettingKey::ManageFeeds | SettingKey::ResetUiState | SettingKey::LogOut
            ) =>
        {
            GuiSettingsRowKind::Action
        }
        SettingValueKind::Collection => GuiSettingsRowKind::ChoiceList,
        SettingValueKind::Key => GuiSettingsRowKind::Action,
        SettingValueKind::Info => GuiSettingsRowKind::Info,
    }
}
