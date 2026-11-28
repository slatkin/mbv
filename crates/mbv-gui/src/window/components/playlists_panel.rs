//! The Playlists screen: its own main-UI screen in the Library panel's slot,
//! with the Queue to its right. The saved playlists paint as a tree — a
//! playlist expands to its items, one open playlist at a time, as the core
//! holds one — and the hero beside it (above it in a narrow column) is the
//! selected row's control set. A right-click on a row opens the same actions
//! as a menu.
//!
//! A playlist row is a tree parent (`gui-tree-double-click` design D1 to D3):
//! a press picks it, a double-click opens it when closed and closes it when
//! open, its count gives way to the hover controls, and it paints no chevron. An
//! item row stays a leaf whose double-click plays it, and the playlist's own
//! Play control and menu Play entry still play the playlist. The hover
//! controls run the same `Control` dispatch the hero and the menu run
//! (`gui-row-hover-actions` design D3, D4): a playlist offers Play, Add,
//! Shuffle, and its own toggle; an item offers Play and Add.
//!
//! Both row kinds paint through the shared row parts (`gui-unified-list-rows`
//! design D2, D3): a playlist as a top-level row with no thumb and its count as
//! the trailing text, and an item as a leaf at the first depth.
//!
//! The tree paints the shared indent guide (`gui-tree-indent-guides`): an open
//! playlist that shows item rows hangs one under its label, and its item rows
//! and its rename field carry it on to the subtree's last row.
//!
//! The core owns the data (the `playlists` section); the selection, the
//! right-click menu, and the rename draft are this screen's own window state.
//! The rename draft lives in the shared [`SettingsState`] beside the other
//! text fields, so the router's one text-field step covers its keys.

use dioxus_native::prelude::*;

use crate::bridge::frame::playlists::{GuiOpenPlaylist, GuiPlaylistRow, GuiPlaylistsFrame};
use crate::bridge::playlists::{GuiPlaylistAction, GuiPlaylistsCommand};
use crate::window::arrangement::GuiArrangement;
use crate::window::channel::CoreLink;
use crate::window::components::control::glyph::ControlGlyph;
use crate::window::components::control::icon_button::{IconButton, IconButtonLook};
use crate::window::components::control::pill::{Pill, PillTone};
use crate::window::components::list_row::{
    FlatRow, LibraryTrailPart, TreeDepth, TreeLevel, TreeRow,
};
use crate::window::components::panel_divider::{DividerName, DividerSide, PanelDivider};
use crate::window::components::popup::PopupPlacement;
use crate::window::components::popup::menu::entry::{MenuEntry, MenuTone};
use crate::window::components::popup::menu::{Menu, MenuLook};
use crate::window::components::tree_guide::{GuideTone, NESTED_INSET_X, TOP_GUIDE_X, TreeGuide};
use crate::window::library::state::LibraryState;
use crate::window::resize::PanelWidthsStore;
use crate::window::sections::Sections;
use crate::window::settings::focus::focus_on_mount;
use crate::window::settings::state::{SettingsForm, SettingsState};

/// The row the hero shows and a menu addresses: a playlist, or one item of the
/// open playlist. Stable ids, never positions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Pick {
    Playlist(String),
    Item { playlist: String, item: String },
}

/// One control, in the hero's and the menu's order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Control {
    Play,
    Shuffle,
    Add,
    Rename,
    Refresh,
    Delete,
}

impl Control {
    /// The playlist's controls.
    const PLAYLIST: [Self; 6] = [
        Self::Play,
        Self::Shuffle,
        Self::Add,
        Self::Rename,
        Self::Refresh,
        Self::Delete,
    ];

    /// An item's controls: the three whole-row actions.
    const ITEM: [Self; 3] = [Self::Play, Self::Shuffle, Self::Add];

    fn label(self) -> &'static str {
        match self {
            Self::Play => "Play",
            Self::Shuffle => "Shuffle",
            Self::Add => "Enqueue",
            Self::Rename => "Rename",
            Self::Refresh => "Refresh",
            Self::Delete => "Delete",
        }
    }

    /// The playlist action the control sends, `None` for a control that is not
    /// one of the three whole-row actions.
    fn action(self) -> Option<GuiPlaylistAction> {
        match self {
            Self::Play => Some(GuiPlaylistAction::Play),
            Self::Shuffle => Some(GuiPlaylistAction::Shuffle),
            Self::Add => Some(GuiPlaylistAction::Enqueue),
            Self::Rename | Self::Refresh | Self::Delete => None,
        }
    }
}

/// The right-click menu: the row it names and where it opened.
#[derive(Debug, Clone, PartialEq)]
struct RowMenu {
    pick: Pick,
    x: f32,
    y: f32,
}

/// The controls the row `pick` names offers.
pub(crate) fn controls_for(pick: &Pick) -> &'static [Control] {
    match pick {
        Pick::Playlist(_) => &Control::PLAYLIST,
        Pick::Item { .. } => &Control::ITEM,
    }
}

/// The controls a playlist row's hover offers (`gui-row-hover-actions` design
/// D3): the three whole-row actions, in the shared part's order.
const PLAYLIST_HOVER: [Control; 3] = [Control::Play, Control::Add, Control::Shuffle];

/// The controls an item row's hover offers: Play and Add. The screen's own item
/// control set keeps its Shuffle for the hero and the menu, while the item
/// row's hover leaves it out (`gui-row-hover-actions` design D3).
const ITEM_HOVER: [Control; 2] = [Control::Play, Control::Add];

/// The controls the row `pick` names offers on hover.
fn hover_controls_for(pick: &Pick) -> &'static [Control] {
    match pick {
        Pick::Playlist(_) => &PLAYLIST_HOVER,
        Pick::Item { .. } => &ITEM_HOVER,
    }
}

/// The command one control sends for the row `pick` names. `None` for the
/// Rename control, which opens a local draft instead of sending.
pub(crate) fn command_for(pick: &Pick, control: Control) -> Option<GuiPlaylistsCommand> {
    if let Some(action) = control.action() {
        return Some(match pick {
            Pick::Playlist(id) => GuiPlaylistsCommand::Action {
                id: id.clone(),
                action,
            },
            Pick::Item { playlist, item } => GuiPlaylistsCommand::ItemAction {
                id: playlist.clone(),
                item_id: item.clone(),
                action,
            },
        });
    }
    let Pick::Playlist(id) = pick else {
        return None;
    };
    match control {
        Control::Refresh => Some(GuiPlaylistsCommand::Refresh {
            id: Some(id.clone()),
        }),
        Control::Delete => Some(GuiPlaylistsCommand::Delete { id: id.clone() }),
        Control::Play | Control::Shuffle | Control::Add | Control::Rename => None,
    }
}

/// Run one whole-row action on the row `pick` names: the command the hero, the
/// menu, and the row's hover control all send, so the three cannot drift apart.
fn run_row_action(link: &CoreLink, pick: &Pick, control: Control) {
    if let Some(command) = command_for(pick, control) {
        link.playlists(command);
    }
}

/// Run one control on the row `pick` names.
fn run_control(
    link: &CoreLink,
    settings: &SettingsState,
    frame: &GuiPlaylistsFrame,
    pick: &Pick,
    control: Control,
) {
    if control == Control::Rename {
        if let Pick::Playlist(id) = pick
            && let Some((name, _)) = pick_title(frame, pick)
        {
            settings.open_rename_draft(id, &name);
        }
        return;
    }
    run_row_action(link, pick, control);
}

/// The hover press of one control on the row `pick` names
/// (`gui-row-hover-actions` design D3, D4): `Some` while the row offers that
/// control on hover, and the press runs the same whole-row action path the
/// hero and the menu run, so a row and the hero cannot drift apart.
fn hover_press(link: &CoreLink, pick: &Pick, control: Control) -> Option<Callback<()>> {
    if !hover_controls_for(pick).contains(&control) {
        return None;
    }
    let run_link = link.clone();
    let target = pick.clone();
    Some(Callback::new(move |()| {
        run_row_action(&run_link, &target, control);
    }))
}

/// The command a double-click on the playlist `id` sends: it opens the
/// playlist while it is closed and closes the one the core holds open.
fn toggle_command(is_open: bool, id: &str) -> GuiPlaylistsCommand {
    if is_open {
        GuiPlaylistsCommand::Collapse
    } else {
        GuiPlaylistsCommand::Open { id: id.to_owned() }
    }
}

/// The name and detail line the hero titles itself with, `None` when the
/// pick names a row the frame no longer holds.
pub(crate) fn pick_title(frame: &GuiPlaylistsFrame, pick: &Pick) -> Option<(String, String)> {
    match pick {
        Pick::Playlist(id) => frame
            .playlists
            .iter()
            .find(|playlist| &playlist.id == id)
            .map(|playlist| {
                (
                    playlist.name.clone(),
                    format!("{} items", playlist.item_count),
                )
            }),
        Pick::Item { playlist, item } => {
            let open = frame.open.as_ref().filter(|open| &open.id == playlist)?;
            let row = open.items.iter().find(|row| &row.id == item)?;
            Some((row.name.clone(), format!("In {}", open.name)))
        }
    }
}

/// The props of the screen.
#[derive(Props, Debug, Clone, PartialEq)]
pub struct PlaylistsPanelProps {
    /// The arrangement picked from the Library column width: Wide puts the
    /// hero beside the tree, every other one above it.
    pub arrangement: GuiArrangement,
    /// The tree column's painted width in Wide.
    pub list_width: f32,
    /// The column the tree sits in: the divider drag's clamp.
    pub library_column: f32,
}

/// The Playlists screen.
#[component]
pub fn PlaylistsPanel(props: PlaylistsPanelProps) -> Element {
    let sections = consume_context::<Sections>();
    let library = consume_context::<LibraryState>();
    let settings = consume_context::<SettingsState>();
    let widths_store = consume_context::<PanelWidthsStore>();
    let mut drag_widths = widths_store.clone();
    let mut reset_widths = widths_store;
    let pick: Signal<Option<Pick>> = use_signal(|| None);
    let mut menu: Signal<Option<RowMenu>> = use_signal(|| None);

    let Some(frame) = sections.playlists.cloned() else {
        return rsx! {};
    };
    let link = library.link.clone();
    let wide = props.arrangement == GuiArrangement::Wide;
    // The first playlist is picked until the user picks a row.
    let picked = pick
        .cloned()
        .filter(|pick| pick_title(&frame, pick).is_some())
        .or_else(|| {
            frame
                .playlists
                .first()
                .map(|playlist| Pick::Playlist(playlist.id.clone()))
        });

    let tree = rsx! {
        div {
            "data-playlists-region": "tree",
            class: if wide {
                "flex min-h-0 flex-col flex-none border-r"
            } else {
                "flex min-h-0 flex-col min-w-0 flex-1"
            },
            style: if wide {
                format!(
                    "width: {}px; background: var(--canvas-library-panel); border-color: var(--canvas-border);",
                    props.list_width
                )
            } else {
                "background: var(--canvas-library-panel); border-color: var(--canvas-border);".to_owned()
            },
            { tree_column(&frame, &link, &settings, picked.as_ref(), pick, menu) }
        }
    };
    let hero = rsx! {
        div {
            "data-playlists-region": "hero",
            class: if wide {
                "flex min-h-0 min-w-0 flex-1 flex-col"
            } else {
                "flex flex-none flex-col"
            },
            style: "background: var(--canvas-library-column); overflow-y: auto;",
            { hero_pane(&frame, &link, &settings, picked.as_ref()) }
        }
    };

    let menu_open = menu
        .cloned()
        .filter(|row_menu| pick_title(&frame, &row_menu.pick).is_some());
    let menu_view = menu_open.map(|row_menu| {
        let controls = controls_for(&row_menu.pick);
        let entries: Vec<MenuEntry> = controls
            .iter()
            .map(|control| MenuEntry {
                label: control.label().to_owned(),
                tone: if *control == Control::Delete {
                    MenuTone::Destructive
                } else {
                    MenuTone::Normal
                },
                ..MenuEntry::default()
            })
            .collect();
        let select_link = link.clone();
        let select_settings = settings.clone();
        let select_frame = frame.clone();
        let target = row_menu.pick.clone();
        let on_select = Callback::new(move |index: usize| {
            if let Some(control) = controls.get(index) {
                run_control(
                    &select_link,
                    &select_settings,
                    &select_frame,
                    &target,
                    *control,
                );
            }
            menu.set(None);
        });
        rsx! {
            div {
                class: "fixed",
                style: "left: 0; top: 0; width: 0; height: 0;",
                // A press on the menu does not close it.
                onpointerdown: move |event: PointerEvent| event.stop_propagation(),
                Menu {
                    look: MenuLook::RowActions,
                    placement: PopupPlacement {
                        top: Some(format!("{}px", row_menu.y)),
                        left: Some(format!("{}px", row_menu.x)),
                        ..PopupPlacement::default()
                    },
                    entries,
                    on_select: Some(on_select),
                    label: Some("Playlist actions".to_owned()),
                }
            }
        }
    });

    rsx! {
        div {
            class: if wide {
                "relative flex h-full min-h-0 min-w-0 flex-1 flex-row"
            } else {
                "relative flex h-full min-h-0 min-w-0 flex-1 flex-col"
            },
            style: "background: var(--canvas-library-column);",
            "data-playlists-panel": "",
            "data-playlists-arrangement": props.arrangement.name(),
            // A press outside the menu closes it.
            onpointerdown: move |_| {
                if menu.peek().is_some() {
                    menu.set(None);
                }
            },
            if wide {
                {tree}
                // The tree column's divider: dragging resizes it, a
                // double-click returns the canvas width.
                PanelDivider {
                    side: DividerSide::Left,
                    name: DividerName::List,
                    width: props.list_width,
                    on_drag: move |width| {
                        drag_widths.drag_list_width(width, props.library_column);
                    },
                    on_reset: move |()| {
                        reset_widths.reset_list_width();
                    },
                }
                {hero}
            } else {
                {hero}
                {tree}
            }
            if let Some(menu_view) = menu_view {
                {menu_view}
            }
        }
    }
}

/// Pick a row and open its right-click menu at the pointer: the row parts'
/// `on_context`, which their shared right-press handler calls after it presses
/// the row.
fn open_menu(
    (x, y): (f32, f32),
    this: Pick,
    mut pick: Signal<Option<Pick>>,
    mut menu: Signal<Option<RowMenu>>,
) {
    pick.set(Some(this.clone()));
    menu.set(Some(RowMenu { pick: this, x, y }));
}

/// The tree: the header with the list's refresh, then one row per playlist,
/// the open one followed by its items.
fn tree_column(
    frame: &GuiPlaylistsFrame,
    link: &CoreLink,
    settings: &SettingsState,
    picked: Option<&Pick>,
    pick: Signal<Option<Pick>>,
    menu: Signal<Option<RowMenu>>,
) -> Element {
    let refresh_link = link.clone();
    rsx! {
        div {
            class: "flex flex-none items-center justify-between",
            style: "height: 48px; padding: 0 12px 0 16px;",
            span {
                style: "font-size: 15px; font-weight: 600; color: var(--canvas-heading);",
                "Playlists"
            }
            IconButton {
                glyph: ControlGlyph::Refresh,
                label: "Refresh".to_owned(),
                title: Some("Refresh".to_owned()),
                look: IconButtonLook::Header,
                // The refresh glyph spins while the playlist list's fetch is
                // out — a press's refresh included, which sets the same
                // loading flag the empty line reads.
                spin: frame.loading,
                attrs: vec![Attribute::new("data-playlists-refresh", "", None, false)],
                onpress: Callback::new(move |()| {
                    refresh_link.playlists(GuiPlaylistsCommand::Refresh { id: None });
                }),
            }
        }
        div {
            class: "flex min-h-0 flex-1 flex-col overflow-y-auto",
            style: "padding: 0 8px 8px 8px;",
            "data-playlists-tree": "",
            if frame.playlists.is_empty() {
                div {
                    style: "padding: 8px; font-size: 13px; color: var(--canvas-muted);",
                    if frame.loading { "Loading playlists…" } else { "No saved playlists" }
                }
            }
            for playlist in &frame.playlists {
                { playlist_node(playlist, frame, link, settings, picked, pick, menu) }
            }
        }
    }
}

/// One playlist's node: its top-level row, the rename field while renaming it,
/// and its items while it is the open one.
fn playlist_node(
    playlist: &GuiPlaylistRow,
    frame: &GuiPlaylistsFrame,
    link: &CoreLink,
    settings: &SettingsState,
    picked: Option<&Pick>,
    pick: Signal<Option<Pick>>,
    menu: Signal<Option<RowMenu>>,
) -> Element {
    let rename = settings.ui.cloned().rename;
    let id = playlist.id.clone();
    let open = frame.open.as_ref().filter(|open| open.id == id);
    let is_open = open.is_some();
    // The open playlist holds at least one item row, so it starts its guide
    // (`gui-tree-indent-guides` design D3, D4).
    let shows_items = open.is_some_and(|open| !open.items.is_empty());
    let selected = picked == Some(&Pick::Playlist(id.clone()));
    let toggle_link = link.clone();
    let press_id = id.clone();
    let toggle_id = id.clone();
    let context_id = id.clone();
    let rename_here = rename.as_ref().is_some_and(|draft| draft.id == id);
    let rename_name = rename.as_ref().map(|draft| draft.name.clone());
    let mut press_pick = pick;
    let row_id = id.clone();
    // The hover controls (gui-row-hover-actions design D3, D4): Play, Add, and
    // Shuffle run the screen's own `Control` dispatch, and the row's toggle
    // supplies Expand.
    let hover_row = Pick::Playlist(id.clone());
    let hover_play = hover_press(link, &hover_row, Control::Play);
    let hover_queue = hover_press(link, &hover_row, Control::Add);
    let hover_shuffle = hover_press(link, &hover_row, Control::Shuffle);
    rsx! {
        div {
            key: "{id}",
            class: "flex flex-col",
            FlatRow {
                attr: "playlists",
                kind: "playlist".to_owned(),
                id: row_id,
                title: playlist.name.clone(),
                subtitle: None,
                trail: Some(playlist.item_count.to_string()),
                trail_part: LibraryTrailPart::Duration,
                thumb: None,
                selected,
                tree_open: Some(is_open),
                tree_guide: shows_items,
                on_press: Callback::new(move |()| {
                    press_pick.set(Some(Pick::Playlist(press_id.clone())));
                }),
                on_play: Callback::new(|()| {}),
                on_toggle: Some(Callback::new(move |()| {
                    toggle_link.playlists(toggle_command(is_open, &toggle_id));
                })),
                on_hover_play: hover_play,
                on_hover_queue: hover_queue,
                on_hover_shuffle: hover_shuffle,
                on_context: Some(Callback::new(move |at: (f32, f32)| {
                    open_menu(at, Pick::Playlist(context_id.clone()), pick, menu);
                })),
            }
            if rename_here {
                { rename_field(settings, rename_name, shows_items) }
            }
            if is_open {
                { items_block(frame.open.as_ref(), link, picked, pick, menu) }
            }
        }
    }
}

/// The open playlist's item rows, indented under it. Each item row is a leaf of
/// the tree at the first depth, so it carries its playlist's guide from its top
/// to its bottom (`gui-tree-indent-guides` design D3), and the last one paints
/// the divider the open parent row gave up. Its hover offers Play and Add
/// through the screen's own `Control` dispatch (`gui-row-hover-actions` design
/// D3, D4).
fn items_block(
    open: Option<&GuiOpenPlaylist>,
    link: &CoreLink,
    picked: Option<&Pick>,
    pick: Signal<Option<Pick>>,
    menu: Signal<Option<RowMenu>>,
) -> Element {
    let Some(open) = open else {
        return rsx! {};
    };
    rsx! {
        div {
            class: "flex flex-col",
            "data-playlists-items": "",
            for item in &open.items {
                {
                    let this = Pick::Item {
                        playlist: open.id.clone(),
                        item: item.id.clone(),
                    };
                    let selected = picked == Some(&this);
                    let press = this.clone();
                    let context = this.clone();
                    let play_link = link.clone();
                    let play_playlist = open.id.clone();
                    let play_item = item.id.clone();
                    let tail = open.items.last().is_some_and(|last| last.id == item.id);
                    let hover_play = hover_press(link, &this, Control::Play);
                    let hover_queue = hover_press(link, &this, Control::Add);
                    let mut press_pick = pick;
                    rsx! {
                        TreeRow {
                            key: "{item.id}",
                            attr: "playlists",
                            kind: "item".to_owned(),
                            id: item.id.clone(),
                            level: TreeLevel::Leaf,
                            depth: TreeDepth::One,
                            title: item.name.clone(),
                            selected,
                            tail,
                            on_press: Callback::new(move |()| press_pick.set(Some(press.clone()))),
                            on_play: Callback::new(move |()| {
                                play_link.playlists(GuiPlaylistsCommand::ItemAction {
                                    id: play_playlist.clone(),
                                    item_id: play_item.clone(),
                                    action: GuiPlaylistAction::Play,
                                });
                            }),
                            on_context: Some(Callback::new(move |at: (f32, f32)| {
                                open_menu(at, context.clone(), pick, menu);
                            })),
                            on_hover_play: hover_play,
                            on_hover_queue: hover_queue,
                        }
                    }
                }
            }
        }
    }
}

/// The hero: the picked row's title and its control set, or a hint while no
/// row is picked.
fn hero_pane(
    frame: &GuiPlaylistsFrame,
    link: &CoreLink,
    settings: &SettingsState,
    picked: Option<&Pick>,
) -> Element {
    let Some(picked) = picked else {
        return rsx! {
            div {
                style: "padding: 24px; font-size: 13px; color: var(--canvas-muted);",
                "data-playlists-hero-empty": "",
                "Select a playlist"
            }
        };
    };
    let Some((title, detail)) = pick_title(frame, picked) else {
        return rsx! {};
    };
    rsx! {
        div {
            class: "flex flex-col",
            style: "padding: 24px; gap: 16px;",
            "data-playlists-hero": "",
            div {
                class: "flex flex-col",
                style: "gap: 4px;",
                span {
                    style: "font-size: 22px; font-weight: 600; color: var(--canvas-heading);",
                    "{title}"
                }
                span {
                    style: "font-size: 13px; color: var(--canvas-muted);",
                    "{detail}"
                }
            }
            div {
                class: "flex flex-wrap",
                style: "gap: 8px;",
                for control in controls_for(picked) {
                    {
                        let control = *control;
                        let run_link = link.clone();
                        let run_settings = settings.clone();
                        let run_frame = frame.clone();
                        let target = picked.clone();
                        rsx! {
                            Pill {
                                key: "{control.label()}",
                                label: control.label().to_owned(),
                                tone: match control {
                                    Control::Play => PillTone::Accent,
                                    Control::Delete => PillTone::Destructive,
                                    _ => PillTone::Raised,
                                },
                                press: Some(Callback::new(move |()| {
                                    run_control(&run_link, &run_settings, &run_frame, &target, control);
                                })),
                            }
                        }
                    }
                }
            }
        }
    }
}

/// The rename field: the draft's input under its focus host, mounted with
/// `focus_on_mount`, which arms the rename hold and focuses the input. It
/// carries its playlist's guide while `guide` holds — the playlist is open and
/// shows item rows — so the guide has no gap during a rename, and paints none
/// under a closed playlist (`gui-tree-indent-guides` design D3). Its left
/// padding is the nested row's label inset, so the input clears the guide.
fn rename_field(settings: &SettingsState, name: Option<String>, guide: bool) -> Element {
    let focus_settings = settings.clone();
    let blur_settings = settings.clone();
    let input_settings = settings.clone();
    let arm_settings = settings.clone();
    rsx! {
        div {
            class: "relative flex",
            style: format!("padding: 4px 8px 4px {NESTED_INSET_X}px;"),
            "data-playlists-rename": "",
            onfocusin: move |_| focus_settings.focus_settings_field(SettingsForm::Rename),
            onfocusout: move |_| blur_settings.blur_settings_field(SettingsForm::Rename),
            input {
                "type": "text",
                "aria-label": "New playlist name",
                style: "flex: 1;",
                value: name.unwrap_or_default(),
                "data-settings-field": "rename",
                onmounted: move |event: Event<MountedData>| {
                    focus_on_mount(event, &arm_settings, SettingsForm::Rename);
                },
                oninput: move |event: Event<FormData>| {
                    input_settings.set_rename_draft(&event.value());
                },
            }
            if guide {
                TreeGuide {
                    x: TOP_GUIDE_X,
                    tone: GuideTone::Top,
                    top: 0.0,
                    bottom: 0.0,
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
