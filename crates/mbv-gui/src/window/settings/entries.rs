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
//! nothing else: the Services section walks a card's well fields and its three
//! footer buttons ([`super::service_setup`] owns both lists), never a Service
//! action the card stopped painting (PR 1091 review, 2026-12-03).

mod filesystem;

use self::filesystem::filesystem_entries;

use crate::bridge::frame::settings::GuiSettingsContent;
use crate::bridge::frame::settings::feeds::GuiSettingsFeed;
use crate::bridge::frame::settings::library::{
    GuiSettingsLibraryIcon, GuiSettingsRoute, GuiSettingsRouteDevice,
};
use crate::bridge::frame::settings::rows::{GuiSettingChoice, GuiSettingRow, GuiSettingRowKind};
use crate::bridge::frame::settings::services::{GuiServiceEntry, GuiSettingsSnapcast};
use crate::bridge::settings::GuiChoicesKind;
use crate::gui_core::GuiLibraryIcon;
use mbv_ui_model::output_priority::{OutputDeviceId, OutputPriorityCard};

use mbv_client_core::forms::{
    AUDIOBOOKSHELF_SETUP_RULES, EMBY_SETUP_RULES, FormFieldRule, OPDS_SETUP_RULES, Requirement,
    SNAPCAST_SETUP_RULES, SUBSONIC_SETUP_RULES,
};

use super::service_setup::{FOOTER_ACTIONS, FooterAction, SetupCard, snapcast_field_names};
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
    use super::{FooterAction, GuiServiceEntry, OutputDeviceId, SetupCard, StepDirection};

    /// The wire name of one Service entry, as the settings command names it.
    fn service_entry_name(entry: GuiServiceEntry) -> &'static str {
        match entry {
            GuiServiceEntry::Emby => "emby",
            GuiServiceEntry::Audiobookshelf => "audiobookshelf",
            GuiServiceEntry::Subsonic => "subsonic",
            GuiServiceEntry::Filesystem => "filesystem",
            GuiServiceEntry::Opds => "opds",
            GuiServiceEntry::Feeds => "feeds",
            GuiServiceEntry::Snapcast => "snapcast",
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

    /// One presented library of the icon card: its row opens and closes the
    /// library's icon choices (`add-miniview-navigation-rail` design D6).
    #[must_use]
    pub fn library_icon(library: &str) -> String {
        format!("libraryIcon:{library}")
    }

    /// One icon choice of an open library's list: `icon` is the icon's key
    /// text, and `None` is Automatic, whose token no icon's key is.
    #[must_use]
    pub fn library_icon_choice(library: &str, icon: Option<&str>) -> String {
        match icon {
            Some(icon) => format!("libraryIcon:{library}:{icon}"),
            None => format!("libraryIcon:{library}:automatic"),
        }
    }

    /// One Service page's Enable toggle (change `per-source-settings-pages`,
    /// design D6).
    #[must_use]
    pub fn service_toggle(entry: GuiServiceEntry) -> String {
        format!("service:{}:enabled", service_entry_name(entry))
    }

    /// One of a setup card's three footer buttons.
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

    /// One secret field's show/hide control (change
    /// `unify-service-setup-lifecycle`, design D6): the entry after the field
    /// it belongs to.
    #[must_use]
    pub fn service_reveal(card: SetupCard, field: &str) -> String {
        format!("service:{}:reveal:{field}", card.wire())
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

    /// The Filesystem page's Add action (change `add-filesystem-service`, task
    /// 7.5): the folder chooser's control.
    #[must_use]
    pub fn filesystem_add() -> String {
        "filesystemAdd".to_owned()
    }

    /// One added Filesystem folder's remove control.
    #[must_use]
    pub fn filesystem_remove(path: &str) -> String {
        format!("filesystemRemove:{path}")
    }

    /// The Filesystem page's Library layout pick.
    #[must_use]
    pub fn filesystem_layout() -> String {
        "filesystemLayout".to_owned()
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

    /// One row of the Output priority card (`output-priority` design D8): the
    /// device's identity, which the card's own row key carries too, so a key
    /// and a press name the row across the frame a move brings.
    #[must_use]
    pub fn output_priority_row(device: &OutputDeviceId) -> String {
        match device {
            OutputDeviceId::Bluetooth(address) => format!("outputPriority:bluetooth:{address}"),
            OutputDeviceId::Sink(name) => format!("outputPriority:sink:{name}"),
        }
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
    /// One presented library of the icon card: activating it lists that
    /// library's icon choices in place, or closes the list it shows
    /// (`add-miniview-navigation-rail` design D6).
    LibraryIcon { id: String, library: String },
    /// One icon choice of an open library's list: activating it saves the
    /// choice as `setLibraryIcon` does, `icon` absent for Automatic.
    LibraryIconChoice {
        id: String,
        library: String,
        icon: Option<GuiLibraryIcon>,
    },
    /// One Service page's Enable toggle: activating it sends the Service's
    /// `[services]` flag with the value the row does not show now (change
    /// `per-source-settings-pages`, design D4, D6).
    ServiceToggle {
        id: String,
        service: mbv_config::Service,
        enabled: bool,
    },
    /// One of a setup card's three footer buttons: Enter sends exactly the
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
    /// A secret field's show/hide control (change
    /// `unify-service-setup-lifecycle`, design D6): activating it flips the
    /// field's shown fact, so the control has a key path. It sits after the
    /// field it belongs to, so the cursor walks field, control, next field.
    ServiceReveal {
        id: String,
        card: SetupCard,
        field: String,
    },
    /// The Filesystem page's Add action: activating it opens the desktop
    /// portal's folder chooser off the frame (change `add-filesystem-service`,
    /// task 7.5).
    FilesystemFolderAdd { id: String },
    /// One added Filesystem folder's remove control: activating it sends the
    /// folder's path for removal.
    FilesystemFolderRemove { id: String, path: String },
    /// The Filesystem page's Library layout pick: activating it opens the
    /// pick's menu, the way a press on the pick does.
    FilesystemLayout { id: String },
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
    /// One row of the Output priority card (`output-priority` design D8): Enter
    /// ranks a device no entry ranks last, or removes a ranked one, and Alt+K
    /// and Alt+J move it one place. The act names [`Self::device`], never a
    /// position.
    OutputPriority { id: String, device: OutputDeviceId },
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
/// choice marks, and `open_library_icons` the library whose icon choices the
/// icon card lists now (`add-miniview-navigation-rail` design D6: the open row
/// is window state). `snapcast_form_player` is the Snapcast form's own player pick
/// — the value the window-held field list holds — which the Snapcast card's
/// field list reveals the ALSA fields under; `None` reads the frame's saved
/// player, for a caller that holds no window list (the tests).
#[must_use]
pub fn settings_entries(
    content: &GuiSettingsContent,
    marks: &[(String, Vec<String>)],
    snapcast_form_player: Option<mbv_config::Player>,
    open_library_icons: Option<&str>,
) -> Vec<SettingsEntry> {
    match content {
        GuiSettingsContent::Rows { rows } => rows
            .iter()
            .flat_map(|row| row_entries(row, marks))
            .collect(),
        // The Playback section's F2 rows, then the Output priority card's
        // device rows (`output-priority` design D8): the card's rows are stops
        // too, so Up and Down walk the card after the rows and Enter acts on
        // the device a row names.
        GuiSettingsContent::Playback {
            rows,
            output_priority,
        } => {
            let mut entries: Vec<SettingsEntry> = rows
                .iter()
                .flat_map(|row| row_entries(row, marks))
                .collect();
            entries.extend(output_priority_entries(output_priority));
            entries
        }
        GuiSettingsContent::Library {
            rows,
            routes,
            selected,
            devices,
            icons,
        } => library_entries(LibraryEntries {
            rows,
            routes: routes.as_deref(),
            selected: selected.as_deref(),
            devices: devices.as_deref(),
            icons,
            open_icons: open_library_icons,
            marks,
        }),
        GuiSettingsContent::ServiceEmby { setup, .. } => {
            let rest = connection_page_entries(SetupCard::Emby, &EMBY_SETUP_RULES, setup.enabled);
            service_page_entries(GuiServiceEntry::Emby, setup.enabled, rest)
        }
        GuiSettingsContent::ServiceAudiobookshelf { setup, .. } => {
            let rest = connection_page_entries(
                SetupCard::Audiobookshelf,
                &AUDIOBOOKSHELF_SETUP_RULES,
                setup.enabled,
            );
            service_page_entries(GuiServiceEntry::Audiobookshelf, setup.enabled, rest)
        }
        GuiSettingsContent::ServiceSubsonic { setup, .. } => {
            let rest =
                connection_page_entries(SetupCard::Subsonic, &SUBSONIC_SETUP_RULES, setup.enabled);
            service_page_entries(GuiServiceEntry::Subsonic, setup.enabled, rest)
        }
        // The OPDS page paints the one connection card (change
        // `add-opds-ebook-reader`, design D3): the catalog's Enable row, its
        // three fields, its footer, and the `KOSync` line — which is no stop,
        // because it takes no input.
        GuiSettingsContent::ServiceOpds { setup, .. } => {
            let rest = connection_page_entries(SetupCard::Opds, &OPDS_SETUP_RULES, setup.enabled);
            service_page_entries(GuiServiceEntry::Opds, setup.enabled, rest)
        }
        // The Snapcast page paints its Enable row, then its Snapclient
        // preference well while it has a saved setup, then its setup well,
        // then its footer. A disabled Service paints its saved connection
        // read-only and no preference field (change
        // `per-source-settings-pages`, design D8), so its footer's buttons
        // remain — each of them painted unavailable, and stops that refuse.
        GuiSettingsContent::ServiceSnapcast { snapcast } => {
            let rest = snapcast_card_entries(snapcast, snapcast_form_player);
            service_page_entries(GuiServiceEntry::Snapcast, snapcast.enabled, rest)
        }
        // A disabled Service's page paints its subscriptions read-only and no
        // add, row action, or form (change `per-source-settings-pages`, design
        // D8), so only its Enable toggle remains.
        GuiSettingsContent::ServiceFeeds { enabled: false, .. } => {
            service_page_entries(GuiServiceEntry::Feeds, false, Vec::new())
        }
        GuiSettingsContent::ServiceFeeds {
            subscriptions,
            enabled: true,
            ..
        } => service_page_entries(
            GuiServiceEntry::Feeds,
            true,
            std::iter::once(SettingsEntry::FeedAdd {
                id: entry_id::feed_add(),
            })
            .chain(subscriptions.iter().flat_map(|feed| {
                [
                    SettingsEntry::Feed {
                        id: entry_id::feed(&feed.url),
                        feed: feed.clone(),
                    },
                    SettingsEntry::FeedRemove {
                        id: entry_id::feed_remove(&feed.url),
                        feed: feed.clone(),
                    },
                ]
            }))
            .collect(),
        ),
        // A disabled Filesystem page paints its folder list and layout
        // read-only and offers no Add, no Remove, and no pick (change
        // `per-source-settings-pages`, design D8), so only its Enable toggle
        // remains.
        GuiSettingsContent::ServiceFilesystem {
            folders, enabled, ..
        } => filesystem_entries(folders, *enabled),
        GuiSettingsContent::Keys { prefix, rows, .. } => keys_entries(prefix.as_deref(), rows),
    }
}

/// The Output priority card's rows as entries, in paint order (`output-priority`
/// design D8): the ranked devices, then the devices no saved entry ranks. The
/// "Not ranked" heading between the two groups is no stop, and each entry names
/// its device, never a position.
fn output_priority_entries(card: &OutputPriorityCard) -> Vec<SettingsEntry> {
    card.ranked
        .iter()
        .chain(&card.not_ranked)
        .map(|row| SettingsEntry::OutputPriority {
            id: entry_id::output_priority_row(&row.device),
            device: row.device.clone(),
        })
        .collect()
}

/// One Service page's entries, in the page's paint order: the Enable toggle
/// row the page paints first (change `per-source-settings-pages`, design D6),
/// then the page's own entries. A disabled Service's page paints its settings
/// read-only, so `rest` is empty and the toggle is the page's one stop — the
/// way the keyboard turns the Service back on.
fn service_page_entries(
    entry: GuiServiceEntry,
    enabled: bool,
    rest: Vec<SettingsEntry>,
) -> Vec<SettingsEntry> {
    std::iter::once(SettingsEntry::ServiceToggle {
        id: entry_id::service_toggle(entry),
        service: entry.service(),
        enabled,
    })
    .chain(rest)
    .collect()
}

/// One connection page's entries (change `per-source-settings-pages`, design
/// D6, D8): its form's fields while the Service is enabled, then its footer's
/// three buttons. A disabled Service's page paints its values read-only, so it
/// offers no field stop, and its footer buttons are stops that refuse — the
/// same facts its paint greys them by.
fn connection_page_entries(
    card: SetupCard,
    rules: &[FormFieldRule],
    enabled: bool,
) -> Vec<SettingsEntry> {
    let mut entries = Vec::new();
    if enabled {
        entries.extend(field_entries(card, rules));
    }
    entries.extend(footer_entries(card));
    entries
}

/// The Snapcast card's entries, in the card's paint order: its setup well's
/// fields — the connection's five and, while a setup is saved, the local
/// Snapclient's (change `unify-service-setup-lifecycle`, design D10) — then its
/// footer's three buttons. `form_player` is the form's own player pick, which
/// the soundcard and latency fields reveal under; `None` reads the frame's
/// saved player. A disabled Service paints its saved connection read-only and
/// no Snapclient field (change `per-source-settings-pages`, design D8), so
/// only the footer's buttons remain — each of them painted unavailable.
fn snapcast_card_entries(
    snapcast: &GuiSettingsSnapcast,
    form_player: Option<mbv_config::Player>,
) -> Vec<SettingsEntry> {
    if !snapcast.enabled {
        return footer_entries(SetupCard::Snapcast);
    }
    let player = form_player.unwrap_or(snapcast.snapclient_player);
    let painted = snapcast_field_names(snapcast.configured(), player);
    let rules: Vec<FormFieldRule> = SNAPCAST_SETUP_RULES
        .iter()
        .copied()
        .filter(|rule| painted.contains(&rule.name))
        .collect();
    let mut entries = field_entries(SetupCard::Snapcast, &rules);
    entries.extend(footer_entries(SetupCard::Snapcast));
    entries
}

/// One setup well's fields as entries, in the well's paint order: the field
/// names are the ones the well paints as `data-settings-field`, and a secret
/// field is followed by its show/hide control (change
/// `unify-service-setup-lifecycle`, design D6).
fn field_entries(card: SetupCard, rules: &[FormFieldRule]) -> Vec<SettingsEntry> {
    rules
        .iter()
        .flat_map(|rule| {
            let field = SettingsEntry::ServiceField {
                id: entry_id::service_field(card, rule.name),
                form: card.form(),
                field: rule.name.to_owned(),
            };
            let reveal = secret_rule(rule).then(|| SettingsEntry::ServiceReveal {
                id: entry_id::service_reveal(card, rule.name),
                card,
                field: rule.name.to_owned(),
            });
            std::iter::once(field).chain(reveal)
        })
        .collect()
}

/// Whether a setup rule's field holds a secret, which the well paints as a
/// password input with a show/hide control (change
/// `unify-service-setup-lifecycle`, design D6): the field a saved credential
/// covers. The Snapcast form holds no such field.
fn secret_rule(rule: &FormFieldRule) -> bool {
    rule.requirement == Requirement::RequiredUnlessSaved
}

/// One setup card's three footer buttons as entries, in the footer's paint
/// order: Remove at the leading edge, then Test and Save (change
/// `unify-service-setup-lifecycle`, design D7).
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

/// The facts the Library section's entries read (`entries.ts`'s `library`
/// arm): its choice rows, the routable libraries, the selected library with its
/// candidate devices, the presented libraries with their icons, and the library
/// whose icon choices the card lists now.
#[derive(Clone, Copy)]
struct LibraryEntries<'a> {
    rows: &'a [GuiSettingRow],
    routes: Option<&'a [GuiSettingsRoute]>,
    selected: Option<&'a str>,
    devices: Option<&'a [GuiSettingsRouteDevice]>,
    icons: &'a [GuiSettingsLibraryIcon],
    open_icons: Option<&'a str>,
    marks: &'a [(String, Vec<String>)],
}

/// The Library section's entries (`entries.ts`'s `library` arm): the choice
/// rows, the routable libraries with the selected library's candidates, then
/// each presented library with, while its own list is open, its icon choices.
fn library_entries(facts: LibraryEntries<'_>) -> Vec<SettingsEntry> {
    let LibraryEntries {
        rows,
        routes,
        selected,
        devices,
        icons,
        open_icons,
        marks,
    } = facts;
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
    for entry in icons {
        entries.push(SettingsEntry::LibraryIcon {
            id: entry_id::library_icon(&entry.library),
            library: entry.library.clone(),
        });
        if open_icons != Some(entry.library.as_str()) {
            continue;
        }
        entries.push(icon_choice(&entry.library, None));
        entries.extend(
            GuiLibraryIcon::ALL
                .iter()
                .map(|icon| icon_choice(&entry.library, Some(*icon))),
        );
    }
    entries
}

/// One entry of `library`'s open icon list: `icon` absent is the Automatic
/// entry, which the card lists before every icon in [`GuiLibraryIcon::ALL`]
/// order (design D1, D6).
fn icon_choice(library: &str, icon: Option<GuiLibraryIcon>) -> SettingsEntry {
    SettingsEntry::LibraryIconChoice {
        id: entry_id::library_icon_choice(library, icon.map(GuiLibraryIcon::key)),
        library: library.to_owned(),
        icon,
    }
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
