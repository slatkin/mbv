//! The Settings screen (`replace-tauri-with-blitz` task 8.3, the port of
//! `SettingsScreen`; add-gui-settings-screen design D11, D13, ADR
//! 0037): the sidebar at the left edge of the panel row and the shown
//! section's content in the rest of that row, under the window's global header
//! and with the status line closing the screen. The sidebar is the canvas's
//! fixed 260 px, independent of the
//! Queue column's dragged width and its collapse toggle, and paints no
//! divider. Below the `libraryArrangement` Mini threshold only the pane that
//! holds the keyboard shows. The content is the canvas `main`: 32 px by 48 px
//! padding, a centered 900 px width, an 18 px gap, and the section's name as a
//! mono caps title (the Sources mockup, 2026-12-02). The root carries `min-w-0 flex-1`: the window root gives it a row
//! of a flex container, so without them the screen shrinks to its content
//! width instead of taking the canvas (live finding, Settings screen).
//!
//! The screen root owns the pointer press the former client `window` listener ran:
//! it hides the settings cursor, and it closes the open pick menu — the
//! press-outside close of the pick row (task 8.3's wiring requirement). The
//! pick control and its menu stop the press's propagation, so a press that
//! reaches this root is by construction outside them; their own handlers hide
//! the cursor first (`settings_rows.rs`'s `press_inside`), because stopping
//! alone would swallow the cursor hide.
//!
//! the former client screen's two `scrollIntoView` effects (keep the walked cursor
//! row in view) port as the cursor row's own reveal (D15's scroll rule):
//! Blitz exposes no descendant query from an effect, so every row that paints
//! `data-settings-cursor` keeps a mounted handle and scrolls itself to the
//! same block and inline positions (`components/cursor_reveal.rs`).

use dioxus_native::prelude::*;
use mbv_ui_model::output_priority::OutputPriorityCard;

use crate::bridge::frame::settings::{GuiSettingsContent, GuiSettingsFrame, GuiSettingsSection};
use crate::window::arrangement::{GuiArrangement, SETTINGS_SIDEBAR_WIDTH_PX};
use crate::window::components::control::pill::{Pill, PillKind};
use crate::window::components::settings_feeds::SettingsFeeds;
use crate::window::components::settings_filesystem::SettingsFilesystem;
use crate::window::components::settings_keys::SettingsKeys;
use crate::window::components::settings_library::SettingsLibrary;
use crate::window::components::settings_output_priority;
use crate::window::components::settings_row::{
    SettingsCard, SettingsCardData, SettingsCheckboxGrid, SettingsGridData,
};
use crate::window::components::settings_rows::SettingsRows;
use crate::window::components::settings_service_pages::{SettingsServicePage, section_head};
use crate::window::components::settings_sidebar::SettingsSidebar;
use crate::window::components::settings_snapcast::SettingsSnapcast;
use crate::window::components::settings_status_bar::SettingsStatusBar;
use crate::window::sections::{SectionRef, Sections};
use crate::window::service_mark::ServiceMarkIcon;
use crate::window::settings::entries::SettingsEntry;
use crate::window::settings::state::{
    SettingsPane, SettingsState, current_settings_entries, cursor_entry_id,
};

/// Each section's sidebar and title label. The Services header labels the
/// sidebar group and no content title: the header is never the open section
/// (design D13, the *Services label* bullet).
#[must_use]
pub(crate) fn section_label(section: GuiSettingsSection) -> &'static str {
    match section {
        GuiSettingsSection::Services => "Services",
        GuiSettingsSection::ServiceEmby => "Emby",
        GuiSettingsSection::ServiceAudiobookshelf => "Audiobookshelf",
        GuiSettingsSection::ServiceSubsonic => "Subsonic",
        GuiSettingsSection::ServiceFilesystem => "Filesystem",
        GuiSettingsSection::ServiceOpds => "OPDS",
        GuiSettingsSection::ServiceFeeds => "Feeds",
        GuiSettingsSection::ServiceSnapcast => "Snapcast",
        GuiSettingsSection::Playback => "Playback",
        GuiSettingsSection::Display => "Display",
        GuiSettingsSection::Panel => "Panel",
        GuiSettingsSection::Session => "Session",
        GuiSettingsSection::Library => "Library",
        GuiSettingsSection::Queue => "Queue",
        GuiSettingsSection::Mpv => "mpv",
        GuiSettingsSection::Actions => "Actions",
        GuiSettingsSection::Keys => "Keys",
    }
}

/// The wire name of one section, as the settings command names it: the value
/// the sidebar's `data-settings-section` paints and the commands send.
#[must_use]
pub(crate) fn section_wire(section: GuiSettingsSection) -> &'static str {
    match section {
        GuiSettingsSection::Services => "services",
        GuiSettingsSection::ServiceEmby => "service-emby",
        GuiSettingsSection::ServiceAudiobookshelf => "service-audiobookshelf",
        GuiSettingsSection::ServiceSubsonic => "service-subsonic",
        GuiSettingsSection::ServiceFilesystem => "service-filesystem",
        GuiSettingsSection::ServiceOpds => "service-opds",
        GuiSettingsSection::ServiceFeeds => "service-feeds",
        GuiSettingsSection::ServiceSnapcast => "service-snapcast",
        GuiSettingsSection::Playback => "playback",
        GuiSettingsSection::Display => "display",
        GuiSettingsSection::Panel => "panel",
        GuiSettingsSection::Session => "session",
        GuiSettingsSection::Library => "library",
        GuiSettingsSection::Queue => "queue",
        GuiSettingsSection::Mpv => "mpv",
        GuiSettingsSection::Actions => "actions",
        GuiSettingsSection::Keys => "keys",
    }
}

/// The Settings screen's one frame read (the screen's and every section
/// component's shared view): the shown frame, its entries with the held
/// choice marks applied, and the entry id the content cursor rests on while
/// the content pane holds the keyboard. The section components read this
/// instead of taking the frame and its rows as props, so no repaint clones a
/// frame's rows through a prop (the port's store-read rule).
pub(crate) struct SettingsSectionView {
    /// The shown frame, held as the one handle every reader of it clones
    /// (`share-gui-sections-by-rc` design D3).
    pub frame: SectionRef<GuiSettingsFrame>,
    /// The section's entries with the held marks applied.
    pub entries: Vec<SettingsEntry>,
    /// The entry id the content cursor rests on, or `None` while the sidebar
    /// holds the keyboard or the cursor does not paint.
    pub cursor_id: Option<String>,
}

/// A page's two-column grid (design D13, the canvas's Services grid). Its
/// columns are the `--settings-panes-columns` token: two at a wide window, one
/// in a Mini screen (`assets/app.css`).
const SETTINGS_PAGE_TWO_COLUMN_STYLE: &str = concat!(
    "grid-template-columns: var(--settings-panes-columns, repeat(2, minmax(0, 1fr))); ",
    "gap: 20px; ",
    "align-items: start;",
);

/// A page's one-column grid: the item takes the full column, so its width
/// matches the pages that fill both columns.
const SETTINGS_PAGE_ONE_COLUMN_STYLE: &str = concat!(
    "grid-template-columns: minmax(0, 1fr); ",
    "gap: 20px; ",
    "align-items: start;",
);

/// The item that takes a row of its own in a page's grid.
const SETTINGS_PAGE_FULL_ROW_STYLE: &str = "grid-column: 1 / -1;";

/// How many columns a Settings page's items take (change
/// `per-source-settings-pages`, design D10).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SettingsPageColumns {
    /// One column: each item fills the canvas width.
    One,
    /// Two columns at a wide window and one in a Mini screen, from the
    /// `--settings-panes-columns` token.
    Two,
}

/// One item of a Settings page, in paint order: a card, or a checkbox grid
/// (change `per-source-settings-pages`, design D10).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SettingsPageItem {
    /// The key the item's element keeps across repaints. Each item of one page
    /// carries a different key.
    key: String,
    /// Whether the item takes a row of its own: the Library page's routes card
    /// sits under the choice cards, never beside one.
    full_row: bool,
    /// What the item paints.
    content: SettingsPageItemContent,
}

/// What one page item paints.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum SettingsPageItemContent {
    /// One Settings card.
    Card(SettingsCardData),
    /// One checkbox-grid card.
    Grid(SettingsGridData),
    /// One card whose own component paints it, because its rows take a pointer
    /// drag (`output-priority` design D8): the page places it and the card's
    /// component runs the hooks. The cursor id rides with it, so the card paints
    /// the content cursor on its own row.
    DraggableCard {
        card: OutputPriorityCard,
        cursor_id: Option<String>,
    },
}

impl SettingsPageItem {
    /// The card at `key`.
    pub(crate) fn card(key: impl Into<String>, data: SettingsCardData) -> Self {
        Self {
            key: key.into(),
            full_row: false,
            content: SettingsPageItemContent::Card(data),
        }
    }

    /// The checkbox grid at `key`.
    pub(crate) fn grid(key: impl Into<String>, data: SettingsGridData) -> Self {
        Self {
            key: key.into(),
            full_row: false,
            content: SettingsPageItemContent::Grid(data),
        }
    }

    /// The card at `key` whose own component paints it (`output-priority` design
    /// D8): a card whose rows take a pointer drag owns the hooks that drag runs.
    /// `cursor_id` is the entry id the content cursor rests on.
    pub(crate) fn output_priority(
        key: impl Into<String>,
        card: OutputPriorityCard,
        cursor_id: Option<&str>,
    ) -> Self {
        Self {
            key: key.into(),
            full_row: false,
            content: SettingsPageItemContent::DraggableCard {
                card,
                cursor_id: cursor_id.map(str::to_owned),
            },
        }
    }

    /// The item on a row of its own, under the items before it.
    #[must_use]
    pub(crate) fn full_row(mut self) -> Self {
        self.full_row = true;
        self
    }
}

/// The props of the one page container.
#[derive(Props, Debug, Clone, PartialEq)]
pub(crate) struct SettingsPageProps {
    /// The page's items, in paint order.
    pub items: Vec<SettingsPageItem>,
    /// The columns the items take.
    pub columns: SettingsPageColumns,
    /// The page's own markers.
    pub attrs: Vec<Attribute>,
}

/// The one Settings page container (change `per-source-settings-pages`, design
/// D10; invariant 38 rule 5): the items as data — cards and checkbox grids —
/// in the page's columns. Every Settings page paints through it, so no page
/// composes its own stack.
#[component]
pub(crate) fn SettingsPage(props: SettingsPageProps) -> Element {
    let style = match props.columns {
        SettingsPageColumns::One => SETTINGS_PAGE_ONE_COLUMN_STYLE,
        SettingsPageColumns::Two => SETTINGS_PAGE_TWO_COLUMN_STYLE,
    };
    rsx! {
        div {
            class: "grid",
            style: "{style}",
            ..props.attrs,
            for item in props.items {
                {
                    let key = item.key;
                    let painted = match item.content {
                        SettingsPageItemContent::Card(data) => rsx! { SettingsCard { key: "{key}", data } },
                        SettingsPageItemContent::Grid(data) => rsx! {
                            SettingsCheckboxGrid { key: "{key}", data }
                        },
                        SettingsPageItemContent::DraggableCard { card, cursor_id } => rsx! {
                            settings_output_priority::OutputPriorityCardView {
                                key: "{key}",
                                card,
                                cursor: cursor_id,
                            }
                        },
                    };
                    if item.full_row {
                        rsx! {
                            div { style: "{SETTINGS_PAGE_FULL_ROW_STYLE}", {painted} }
                        }
                    } else {
                        painted
                    }
                }
            }
        }
    }
}

/// The prologue every section pane runs (design D13): the two stores it
/// reads, its shown frame, the press its controls call, and the content
/// cursor's entry id.
pub(crate) struct SettingsPaneScaffold {
    /// The section stores.
    pub sections: Sections,
    /// The Settings store.
    pub settings: SettingsState,
    /// The shown frame.
    pub frame: SectionRef<GuiSettingsFrame>,
    /// A control's press: the entry's activation through the section's full
    /// entry list, the same one the keyboard's Enter runs.
    pub onpress: Callback<String>,
    /// A stepper control's press: the same activation as `onpress`, with the
    /// Shift state the press was made with.
    pub onpress_shifted: Callback<(String, bool)>,
    /// The entry id the content cursor rests on.
    pub cursor_id: Option<String>,
}

/// The panes' shared prologue: consume the two contexts, read
/// [`settings_section_view`], and build the press over the view's entries.
/// A pane returns an empty element while no frame is shown. The press reads
/// the shown frame's content at press time from the shared handle, as the
/// Feeds form's submit does, so no repaint clones the section's content into a
/// callback.
#[must_use]
pub(crate) fn settings_pane() -> Option<SettingsPaneScaffold> {
    let sections = consume_context::<Sections>();
    let settings = consume_context::<SettingsState>();
    let view = settings_section_view(&sections, &settings)?;
    let press_settings = settings.clone();
    let press_frame = view.frame.clone();
    let press_entries = view.entries;
    let shifted_settings = settings.clone();
    let shifted_frame = view.frame.clone();
    let shifted_entries = press_entries.clone();
    let onpress = Callback::new(move |id: String| {
        press_settings.press_settings_entry(&press_entries, &id, &press_frame.content);
    });
    let onpress_shifted = Callback::new(move |(id, shift): (String, bool)| {
        shifted_settings.press_settings_entry_shifted(
            &shifted_entries,
            &id,
            &shifted_frame.content,
            shift,
        );
    });
    Some(SettingsPaneScaffold {
        sections,
        settings,
        frame: view.frame,
        onpress,
        onpress_shifted,
        cursor_id: view.cursor_id,
    })
}

/// The view the screen's components paint.
pub(crate) fn settings_section_view(
    sections: &Sections,
    settings: &SettingsState,
) -> Option<SettingsSectionView> {
    let frame = sections.settings.cloned()?;
    let ui = settings.ui.cloned();
    let entries = current_settings_entries(&frame.content, &ui);
    let cursor_id = if ui.pane == SettingsPane::Content && ui.keyboard {
        cursor_entry_id(&entries, &ui)
    } else {
        None
    };
    Some(SettingsSectionView {
        frame,
        entries,
        cursor_id,
    })
}

/// The props of the screen (the `SettingsScreen` props).
#[derive(Props, Debug, Clone, PartialEq)]
pub struct SettingsScreenProps {
    /// The arrangement the Library-column measurement picks; only Mini
    /// changes the paint (one pane instead of two).
    pub arrangement: GuiArrangement,
}

/// The one Settings screen.
#[component]
pub fn SettingsScreen(props: SettingsScreenProps) -> Element {
    let sections = consume_context::<Sections>();
    let settings = consume_context::<SettingsState>();
    let Some(view) = settings_section_view(&sections, &settings) else {
        return rsx! {};
    };
    let label = section_label(view.frame.section);
    let head = section_head(&view.frame.content);
    let mini = props.arrangement == GuiArrangement::Mini;
    let pane = settings.ui.cloned().pane;
    let press_settings = settings;
    rsx! {
        div {
            class: "flex h-full min-h-0 min-w-0 flex-1 flex-col",
            style: "background: var(--canvas-library-column);",
            "data-settings-screen": "",
            "data-settings-arrangement": props.arrangement.name(),
            // A pointer press hides the keyboard cursor, like
            // `:focus-visible`, and closes the open pick menu: the former client
            // `window` `pointerdown` listeners, owned here where the presses
            // meet (see the module doc).
            onpointerdown: move |_| screen_press(&press_settings),
            div {
                class: "flex min-h-0 flex-1",
                if !mini || pane == SettingsPane::Sidebar {
                    div {
                        class: if mini {
                            "flex h-full min-h-0 flex-col min-w-0 flex-1"
                        } else {
                            "flex h-full min-h-0 flex-col flex-none"
                        },
                        style: if mini {
                            String::new()
                        } else {
                            format!("width: {SETTINGS_SIDEBAR_WIDTH_PX}px;")
                        },
                        "data-settings-sidebar-pane": "",
                        SettingsSidebar {}
                    }
                }
                if !mini || pane == SettingsPane::Content {
                    div {
                        class: "h-full min-h-0 min-w-0 flex-1 overflow-y-auto",
                        style: "box-sizing: border-box; padding: 32px 48px; background: var(--canvas-library-column);",
                        "data-settings-content": "",
                        div {
                            class: "flex flex-col",
                            style: "width: 100%; max-width: 900px; margin: 0 auto; gap: 18px;",
                            div {
                                class: "flex items-center",
                                style: "gap: 12px;",
                                if let Some((mark, _)) = &head {
                                    ServiceMarkIcon { mark: *mark, size: 22 }
                                }
                                h1 {
                                    class: "font-mono",
                                    style: "margin: 0; font-size: 14px; font-weight: 400; letter-spacing: 0.14em; text-transform: uppercase; color: var(--canvas-heading);",
                                    "data-settings-content-title": "",
                                    "{label}"
                                }
                                if let Some((_, state)) = head {
                                    Pill {
                                        label: state.label,
                                        kind: PillKind::Badge,
                                        tone: state.tone,
                                        dot: false,
                                        attrs: state.attrs,
                                    }
                                }
                            }
                            { content_pane(&view.frame) }
                        }
                    }
                }
            }
            SettingsStatusBar { section: label, mini }
        }
    }
}

/// The shown section's content pane: one section component per content kind, each
/// reading the section stores itself.
fn content_pane(frame: &GuiSettingsFrame) -> Element {
    match &frame.content {
        GuiSettingsContent::Rows { .. } | GuiSettingsContent::Playback { .. } => {
            rsx! { SettingsRows {} }
        }
        GuiSettingsContent::Library { .. } => rsx! { SettingsLibrary {} },
        GuiSettingsContent::ServiceEmby { .. }
        | GuiSettingsContent::ServiceAudiobookshelf { .. }
        | GuiSettingsContent::ServiceSubsonic { .. }
        | GuiSettingsContent::ServiceOpds { .. } => rsx! { SettingsServicePage {} },
        GuiSettingsContent::ServiceFeeds { .. } => rsx! { SettingsFeeds {} },
        GuiSettingsContent::ServiceFilesystem { .. } => rsx! { SettingsFilesystem {} },
        GuiSettingsContent::Keys { .. } => rsx! { SettingsKeys {} },
        GuiSettingsContent::ServiceSnapcast { .. } => rsx! { SettingsSnapcast {} },
    }
}

/// A pointer press on the screen root (`SettingsScreen`'s
/// `svelte:window` `pointerdown`, plus the pick menu's press-outside close):
/// the open pick menu — a Snapclient pick's or the Subsonic form's Library
/// layout pick — and the feed form's open kind menu close with no send, and the
/// settings cursor hides. The pick
/// controls and those fields stop their presses' propagation before here, so a
/// press that arrives is outside them.
fn screen_press(settings: &SettingsState) {
    if settings.pick_menu.peek().is_some() {
        settings.close_pick_menu();
    }
    if settings
        .ui
        .peek()
        .feed_form
        .as_ref()
        .is_some_and(|form| form.kind_menu.is_some())
    {
        settings.close_feed_kind_menu();
    }
    if settings.ui.peek().choice_menu.is_some() {
        settings.close_choice_menu();
    }
    settings.hide_settings_cursor();
}

#[cfg(test)]
mod tests;
