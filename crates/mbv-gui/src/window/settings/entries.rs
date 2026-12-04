//! The Settings screen's content entries (add-gui-settings-screen design
//! D11, the port of `lib/settings/entries.ts`): the flat, ordered list of
//! activatable controls the content cursor walks. Each entry carries the
//! stable identity its command needs — a setting name, a choice id, a library
//! name, a feed URL, a playlist id — never a row position.
//!
//! The [`entry_id`] builders are the one grammar for an entry's `id`: the
//! section components paint their own structured rows and mark the row under
//! the cursor by resolving the same id, so the keyboard's order and the
//! paint's order cannot drift. A section lists the controls it paints and
//! nothing else: the Services section walks a card's well fields and its four
//! footer buttons ([`super::service_setup`] owns both lists), never a Service
//! action the card stopped painting (PR 1091 review, 2026-12-03).

use crate::bridge::frame::playback::GuiTargetChoice;
use crate::bridge::frame::settings::GuiSettingsContent;
use crate::bridge::frame::settings::feeds::GuiSettingsFeed;
use crate::bridge::frame::settings::library::{GuiSettingsRoute, GuiSettingsRouteDevice};
use crate::bridge::frame::settings::rows::{GuiSettingChoice, GuiSettingRow, GuiSettingRowKind};
use crate::bridge::frame::settings::services::{
    GuiServiceActionIntent, GuiServiceEntry, GuiSettingsSetup, GuiSettingsSnapcast,
};
use crate::bridge::settings::GuiChoicesKind;

use super::service_setup::{
    AUDIOBOOKSHELF_SETUP_FIELDS, EMBY_SETUP_FIELDS, FOOTER_ACTIONS, FooterAction,
    SNAPCAST_SETUP_FIELDS, SetupCard, snapclient_controls,
};
use super::state::SettingsForm;

/// The two controls a stepper row paints (design D9): the minus, then the plus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepDirection {
    Minus,
    Plus,
}

/// The delta one stepper activation sends (design D9): one step, or ten with
/// Shift. The minus control negates it.
#[must_use]
pub fn step_delta(direction: StepDirection, shift: bool) -> i32 {
    let magnitude = if shift { 10 } else { 1 };
    match direction {
        StepDirection::Minus => -magnitude,
        StepDirection::Plus => magnitude,
    }
}

/// The one grammar for an entry's `id` (`entries.ts`'s `entryId`): the
/// entries builder and every section component name the same control with
/// these builders.
pub mod entry_id {
    use super::{FooterAction, GuiServiceActionIntent, GuiServiceEntry, SetupCard, StepDirection};

    /// The wire name of one Service entry, as the settings command names it.
    fn service_entry_name(entry: GuiServiceEntry) -> &'static str {
        match entry {
            GuiServiceEntry::Emby => "emby",
            GuiServiceEntry::Audiobookshelf => "audiobookshelf",
            GuiServiceEntry::Feeds => "feeds",
            GuiServiceEntry::Snapcast => "snapcast",
        }
    }

    /// The wire name of one Service action intent, as the settings command
    /// names it.
    fn service_intent_name(intent: GuiServiceActionIntent) -> &'static str {
        match intent {
            GuiServiceActionIntent::SetupEmby => "setupEmby",
            GuiServiceActionIntent::RetryEmby => "retryEmby",
            GuiServiceActionIntent::RepairEmby => "repairEmby",
            GuiServiceActionIntent::RemoveEmby => "removeEmby",
            GuiServiceActionIntent::SetupAudiobookshelf => "setupAudiobookshelf",
            GuiServiceActionIntent::TestAudiobookshelf => "testAudiobookshelf",
            GuiServiceActionIntent::RemoveAudiobookshelf => "removeAudiobookshelf",
            GuiServiceActionIntent::ReplaceAudiobookshelf => "replaceAudiobookshelf",
            GuiServiceActionIntent::ManageFeeds => "manageFeeds",
        }
    }

    /// An F2 row's activation entry.
    #[must_use]
    pub fn setting(key: &str) -> String {
        format!("setting:{key}")
    }

    /// One stepper control of a stepper row.
    #[must_use]
    pub fn stepper(key: &str, direction: StepDirection) -> String {
        let name = match direction {
            StepDirection::Minus => "minus",
            StepDirection::Plus => "plus",
        };
        format!("stepper:{key}:{name}")
    }

    /// One mark of a choice list.
    #[must_use]
    pub fn choice(key: &str, id: &str) -> String {
        format!("choice:{key}:{id}")
    }

    /// A choice list's Apply control.
    #[must_use]
    pub fn choices_apply(key: &str) -> String {
        format!("apply:{key}")
    }

    /// One routable library.
    #[must_use]
    pub fn route(library: &str) -> String {
        format!("route:{library}")
    }

    /// The routes list's automatic entry.
    #[must_use]
    pub fn route_clear(library: &str) -> String {
        format!("routeClear:{library}")
    }

    /// One candidate device of the selected library.
    #[must_use]
    pub fn route_device(library: &str, name: &str) -> String {
        format!("routeDevice:{library}:{name}")
    }

    /// One Service action button.
    #[must_use]
    pub fn service_action(entry: GuiServiceEntry, intent: GuiServiceActionIntent) -> String {
        format!(
            "service:{}:{}",
            service_entry_name(entry),
            service_intent_name(intent)
        )
    }

    /// One Service row's Enable toggle on the Sources overview (change
    /// `per-source-settings-pages`, design D6).
    #[must_use]
    pub fn service_toggle(entry: GuiServiceEntry) -> String {
        format!("service:{}:enabled", service_entry_name(entry))
    }

    /// One of a setup card's four footer buttons.
    #[must_use]
    pub fn service_footer(card: SetupCard, action: FooterAction) -> String {
        format!("service:{}:{}", card.wire(), action.wire())
    }

    /// One field of a setup card's well: the field the well paints under its
    /// `data-settings-field` name.
    #[must_use]
    pub fn service_field(card: SetupCard, field: &str) -> String {
        format!("service:{}:field:{field}", card.wire())
    }

    /// The feed section's add control.
    #[must_use]
    pub fn feed_add() -> String {
        "feedAdd".to_owned()
    }

    /// One feed subscription.
    #[must_use]
    pub fn feed(url: &str) -> String {
        format!("feed:{url}")
    }

    /// One feed subscription's remove control.
    #[must_use]
    pub fn feed_remove(url: &str) -> String {
        format!("feedRemove:{url}")
    }

    /// One Keys binding target.
    #[must_use]
    pub fn key_target(target: &str) -> String {
        format!("keyTarget:{target}")
    }

    /// One action's reset-to-default control.
    #[must_use]
    pub fn key_reset(action: &str) -> String {
        format!("keyReset:{action}")
    }

    /// One prefix-namespace clear control.
    #[must_use]
    pub fn key_clear(target: &str) -> String {
        format!("keyClear:{target}")
    }

    /// One playback target of the Sessions section.
    #[must_use]
    pub fn target(index: usize) -> String {
        format!("target:{index}")
    }

    /// The Sessions section's Refresh control: below the targets, it asks the
    /// core for a new session list and cast browse.
    #[must_use]
    pub fn targets_refresh() -> String {
        "targetsRefresh".to_owned()
    }
}

/// One activatable control of the content pane (`entries.ts`'s
/// `SettingsEntry`). The `id` is the [`entry_id`] grammar's name for the
/// control; `pressSettingsEntry` and the painted rows resolve the cursor
/// against it.
#[derive(Debug, Clone, PartialEq)]
pub enum SettingsEntry {
    /// An F2 row's activation.
    Setting { id: String, row: GuiSettingRow },
    /// One stepper control of a stepper row: Enter sends one step, or ten
    /// with Shift.
    Stepper {
        id: String,
        row: GuiSettingRow,
        direction: StepDirection,
    },
    /// One mark of a choice list: Space toggles it.
    Choice {
        id: String,
        /// The row's own setting name, which keys the marks.
        row_key: String,
        choice: GuiSettingChoice,
        /// The row's full choice list, which seeds the marks.
        choices: Option<Vec<GuiSettingChoice>>,
        /// Whether the user (or the frame) marks this choice.
        marked: bool,
    },
    /// A choice list's Apply control.
    ChoicesApply {
        id: String,
        setting: GuiChoicesKind,
        row: GuiSettingRow,
    },
    /// One routable library: selecting it loads its devices.
    Route { id: String, route: GuiSettingsRoute },
    /// The routes list's automatic entry: assigning it clears the selected
    /// library's route.
    RouteClear { id: String, library: String },
    /// One candidate device of the selected library.
    RouteDevice {
        id: String,
        library: String,
        device: GuiSettingsRouteDevice,
    },
    /// One Service action button.
    ServiceAction {
        id: String,
        intent: GuiServiceActionIntent,
        label: String,
    },
    /// One Service row's Enable toggle: activating it sends the Service's
    /// `[services]` flag with the value the row does not show now (change
    /// `per-source-settings-pages`, design D4, D6).
    ServiceToggle {
        id: String,
        service: mbv_config::Service,
        enabled: bool,
    },
    /// One of a setup card's four footer buttons: Enter sends exactly the
    /// command the button's press sends, and a button the card paints
    /// unavailable refuses it.
    ServiceFooter {
        id: String,
        card: SetupCard,
        action: FooterAction,
    },
    /// One field of a setup card's always-visible well: Enter puts the
    /// keyboard in that field, the keyboard's way into a well (a well mounts
    /// with no hold, so nothing but this act takes the keyboard).
    ServiceField {
        id: String,
        form: SettingsForm,
        field: String,
    },
    /// The feed section's add control.
    FeedAdd { id: String },
    /// One feed subscription: Enter opens its edit form.
    Feed { id: String, feed: GuiSettingsFeed },
    /// One feed subscription's remove control.
    FeedRemove { id: String, feed: GuiSettingsFeed },
    /// One Keys binding target: activating it arms the capture.
    KeyTarget {
        id: String,
        /// The frame's target grammar: an action id, `prefix:<action id>`,
        /// or `prefix`.
        target: String,
    },
    /// One action's reset-to-default control.
    KeyReset { id: String, action: String },
    /// One prefix-namespace clear control (a prefix assignment or the
    /// prefix chord).
    KeyClear { id: String, target: String },
    /// One playback target of the Sessions section.
    Target { id: String, target: GuiTargetChoice },
    /// The Sessions section's Refresh control.
    TargetsRefresh { id: String },
}

/// The marked ids a row's choice list holds, seeded from the frame's
/// `selected` flags and overridden by the user's marks (`entries.ts`'s
/// `markedIds`).
fn marked_ids(row: &GuiSettingRow, marks: &[(String, Vec<String>)]) -> Vec<String> {
    match marks.iter().find(|(key, _)| *key == row.key) {
        Some((_, ids)) => ids.clone(),
        None => row
            .choices
            .as_ref()
            .map(|choices| {
                choices
                    .iter()
                    .filter(|choice| choice.selected)
                    .map(|choice| choice.id.clone())
                    .collect()
            })
            .unwrap_or_default(),
    }
}

/// The entries one F2 row produces (`entries.ts`'s `rowEntries`): a toggle,
/// cycle, or action row is one entry; a stepper row is its minus then its plus
/// control; a choice list is its marks plus its Apply control, painted under
/// the row's own header line. The apply kind is the one the frame carries
/// (design D11 *Choice kind*), never a derivation from the row's name.
fn row_entries(row: &GuiSettingRow, marks: &[(String, Vec<String>)]) -> Vec<SettingsEntry> {
    if row.kind == GuiSettingRowKind::Stepper {
        return [StepDirection::Minus, StepDirection::Plus]
            .into_iter()
            .map(|direction| SettingsEntry::Stepper {
                id: entry_id::stepper(&row.key, direction),
                row: row.clone(),
                direction,
            })
            .collect();
    }
    if row.kind != GuiSettingRowKind::ChoiceList {
        return vec![SettingsEntry::Setting {
            id: entry_id::setting(&row.key),
            row: row.clone(),
        }];
    }
    let Some(kind) = row.choices_kind else {
        return Vec::new();
    };
    let marked = marked_ids(row, marks);
    let mut entries: Vec<SettingsEntry> = row
        .choices
        .iter()
        .flatten()
        .map(|choice| SettingsEntry::Choice {
            id: entry_id::choice(&row.key, &choice.id),
            row_key: row.key.clone(),
            choice: choice.clone(),
            choices: row.choices.clone(),
            marked: marked.contains(&choice.id),
        })
        .collect();
    entries.push(SettingsEntry::ChoicesApply {
        id: entry_id::choices_apply(&row.key),
        setting: kind,
        row: row.clone(),
    });
    entries
}

/// The entries one section's content produces, in paint order
/// (`entries.ts`'s `settingsEntries`). `marks` is the window content's held
/// choice marks.
#[must_use]
pub fn settings_entries(
    content: &GuiSettingsContent,
    marks: &[(String, Vec<String>)],
) -> Vec<SettingsEntry> {
    match content {
        GuiSettingsContent::Rows { rows } => rows
            .iter()
            .flat_map(|row| row_entries(row, marks))
            .collect(),
        GuiSettingsContent::Library {
            rows,
            routes,
            selected,
            devices,
        } => library_entries(
            rows,
            routes.as_deref(),
            selected.as_deref(),
            devices.as_deref(),
            marks,
        ),
        GuiSettingsContent::Services { services } => {
            // The Sources overview paints one card per Service and no setup
            // form (change `per-source-settings-pages`, design D6): each row's
            // Enable toggle, after the one action a Service's head paints —
            // Feeds' Manage feeds. The order is the paint's: a head's action
            // comes before the row under it.
            let mut entries = Vec::new();
            for service in services {
                if let Some(action) = service.overview_action() {
                    entries.push(SettingsEntry::ServiceAction {
                        id: entry_id::service_action(service.entry, action.intent),
                        intent: action.intent,
                        label: action.label.clone(),
                    });
                }
                entries.push(SettingsEntry::ServiceToggle {
                    id: entry_id::service_toggle(service.entry),
                    service: service.entry.service(),
                    enabled: service.enabled,
                });
            }
            entries
        }
        GuiSettingsContent::ServiceEmby { setup } => {
            connection_page_entries(SetupCard::Emby, &EMBY_SETUP_FIELDS, setup)
        }
        GuiSettingsContent::ServiceAudiobookshelf { setup } => connection_page_entries(
            SetupCard::Audiobookshelf,
            &AUDIOBOOKSHELF_SETUP_FIELDS,
            setup,
        ),
        // The Snapcast card paints its Snapclient preference well while it
        // has a saved setup, then its setup well, then its footer.
        GuiSettingsContent::ServiceSnapcast { snapcast } => snapcast_card_entries(snapcast),
        // A disabled Service's page paints its subscriptions read-only and no
        // add, row action, or form (change `per-source-settings-pages`, design
        // D8), so it walks no entry of its own.
        GuiSettingsContent::ServiceFeeds { enabled: false, .. } => Vec::new(),
        GuiSettingsContent::ServiceFeeds {
            subscriptions,
            enabled: true,
            ..
        } => {
            let mut entries = vec![SettingsEntry::FeedAdd {
                id: entry_id::feed_add(),
            }];
            for feed in subscriptions {
                entries.push(SettingsEntry::Feed {
                    id: entry_id::feed(&feed.url),
                    feed: feed.clone(),
                });
                entries.push(SettingsEntry::FeedRemove {
                    id: entry_id::feed_remove(&feed.url),
                    feed: feed.clone(),
                });
            }
            entries
        }
        GuiSettingsContent::Keys { prefix, rows, .. } => keys_entries(prefix.as_deref(), rows),
        GuiSettingsContent::Sessions { targets, .. } => targets
            .iter()
            .enumerate()
            .map(|(index, target)| SettingsEntry::Target {
                id: entry_id::target(index),
                target: target.clone(),
            })
            .chain(std::iter::once(SettingsEntry::TargetsRefresh {
                id: entry_id::targets_refresh(),
            }))
            .collect(),
    }
}

/// One setup card's entries, in the card's paint order: its well's fields,
/// then its footer's four buttons.
fn setup_card_entries(card: SetupCard, fields: &[&str]) -> Vec<SettingsEntry> {
    let mut entries = field_entries(card, card.form(), fields);
    entries.extend(footer_entries(card));
    entries
}

/// One connection page's entries (change `per-source-settings-pages`, design
/// D6, D8): its form's fields while the Service is enabled, then its footer's
/// four buttons. A disabled Service's page paints its values read-only, so it
/// offers no field stop, and its footer buttons are stops that refuse — the
/// same facts its paint greys them by.
fn connection_page_entries(
    card: SetupCard,
    fields: &[&str],
    setup: &GuiSettingsSetup,
) -> Vec<SettingsEntry> {
    let mut entries = Vec::new();
    if setup.enabled {
        entries.extend(field_entries(card, card.form(), fields));
    }
    entries.extend(footer_entries(card));
    entries
}

/// The Snapcast card's entries, in the card's paint order: its Snapclient
/// preference controls while it has a saved setup, then its setup well's
/// fields, then its footer's four buttons. A disabled Service paints its saved
/// connection read-only and no preference field (change
/// `per-source-settings-pages`, design D8), so only the footer's buttons remain
/// — each of them painted unavailable.
fn snapcast_card_entries(snapcast: &GuiSettingsSnapcast) -> Vec<SettingsEntry> {
    if !snapcast.enabled {
        return footer_entries(SetupCard::Snapcast);
    }
    let mut entries = Vec::new();
    if snapcast.configured() {
        entries.extend(snapclient_entries(snapcast));
    }
    entries.extend(setup_card_entries(
        SetupCard::Snapcast,
        &SNAPCAST_SETUP_FIELDS,
    ));
    entries
}

/// One setup well's fields as entries, in the well's paint order: the field
/// names are the ones the well paints as `data-settings-field`.
fn field_entries(card: SetupCard, form: SettingsForm, fields: &[&str]) -> Vec<SettingsEntry> {
    fields
        .iter()
        .map(|field| SettingsEntry::ServiceField {
            id: entry_id::service_field(card, field),
            form,
            field: (*field).to_owned(),
        })
        .collect()
}

/// The Snapclient preference well's controls as entries, in the well's paint
/// order (change `snapclient-local-options`): the list the well paints is the
/// list the cursor walks, so the soundcard and the latency are stops only
/// while the ALSA player paints them.
fn snapclient_entries(snapcast: &GuiSettingsSnapcast) -> Vec<SettingsEntry> {
    snapclient_controls(snapcast.snapclient_player)
        .into_iter()
        .map(|control| SettingsEntry::ServiceField {
            id: entry_id::service_field(SetupCard::Snapcast, control.wire()),
            form: SettingsForm::SnapcastPreferences,
            field: control.wire().to_owned(),
        })
        .collect()
}

/// One setup card's four footer buttons as entries, in the footer's paint
/// order.
fn footer_entries(card: SetupCard) -> Vec<SettingsEntry> {
    FOOTER_ACTIONS
        .iter()
        .map(|action| SettingsEntry::ServiceFooter {
            id: entry_id::service_footer(card, *action),
            card,
            action: *action,
        })
        .collect()
}

/// The Library section's entries (`entries.ts`'s `library` arm): the choice
/// rows, the routable libraries, and — while one is selected — the automatic
/// clear entry and that library's candidate devices.
fn library_entries(
    rows: &[GuiSettingRow],
    routes: Option<&[GuiSettingsRoute]>,
    selected: Option<&str>,
    devices: Option<&[GuiSettingsRouteDevice]>,
    marks: &[(String, Vec<String>)],
) -> Vec<SettingsEntry> {
    let mut entries: Vec<SettingsEntry> = rows
        .iter()
        .flat_map(|row| row_entries(row, marks))
        .collect();
    for route in routes.into_iter().flatten() {
        entries.push(SettingsEntry::Route {
            id: entry_id::route(&route.library),
            route: route.clone(),
        });
    }
    if let Some(library) = selected {
        entries.push(SettingsEntry::RouteClear {
            id: entry_id::route_clear(library),
            library: library.to_owned(),
        });
        for device in devices.into_iter().flatten() {
            entries.push(SettingsEntry::RouteDevice {
                id: entry_id::route_device(library, &device.name),
                library: library.to_owned(),
                device: device.clone(),
            });
        }
    }
    entries
}

/// The Keys section's entries (`entries.ts`'s `keys` arm): the prefix
/// chord's target and clear, then each action row's targets, resets, and
/// clears.
fn keys_entries(
    prefix: Option<&str>,
    rows: &[crate::bridge::frame::settings::keys::GuiSettingsKeyRow],
) -> Vec<SettingsEntry> {
    let mut entries = vec![SettingsEntry::KeyTarget {
        id: entry_id::key_target("prefix"),
        target: "prefix".to_owned(),
    }];
    if prefix.is_some() {
        entries.push(SettingsEntry::KeyClear {
            id: entry_id::key_clear("prefix"),
            target: "prefix".to_owned(),
        });
    }
    for row in rows {
        entries.push(SettingsEntry::KeyTarget {
            id: entry_id::key_target(&row.id),
            target: row.id.clone(),
        });
        if row.prefix_addressable {
            entries.push(SettingsEntry::KeyTarget {
                id: entry_id::key_target(&format!("prefix:{}", row.id)),
                target: format!("prefix:{}", row.id),
            });
        }
        if row.changed {
            entries.push(SettingsEntry::KeyReset {
                id: entry_id::key_reset(&row.id),
                action: row.id.clone(),
            });
        }
        if row.prefix_chord.is_some() {
            entries.push(SettingsEntry::KeyClear {
                id: entry_id::key_clear(&format!("prefix:{}", row.id)),
                target: format!("prefix:{}", row.id),
            });
        }
    }
    entries
}
