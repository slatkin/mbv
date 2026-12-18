//! The Playlists screen: its own main-UI screen in the Library panel's slot,
//! with the Queue to its right. The composite mounts the three levels the
//! screen is made of (`gui-component-architecture` design D1, D12): PANEL
//! BASE's divider between the tree column and the hero, the header band BAR
//! BASE paints inside TREE, and TREE over the neutral [`GuiListFrame`] the
//! core mints from the `playlists` section.
//!
//! The tree's rows paint through [`LibraryTreeView`]: a playlist row is a tree
//! parent, an item row a leaf at the first depth, and the rename draft's
//! `Field` row paints under the playlist it names. The level owns the press,
//! double-click, right-press, hover controls, expansion, notice, and rename
//! mechanics; the core resolves each act to the command the screen runs today
//! (`gui_core/gui_playlists/resolve`). The screen keeps what design D11 gives
//! the window: the picked row and the rename draft in the one list state map,
//! and the right-click menu's pointer point in [`MenuAnchor`].
//!
//! The hero beside the tree (above it in a narrow column) is the picked row's
//! control set, and a right-click opens the same actions as a menu. A playlist
//! offers Play, Shuffle, Enqueue, Rename, Refresh, and Delete; an item offers
//! Play, Shuffle, and Enqueue. The Rename control opens the draft the tree's
//! `Field` row paints. Every other control is a row act on the picked row, so
//! it crosses as one [`GuiListIntent`] keyed by the tree's list and that row's
//! stable key, and the core resolves it to the command the screen runs today.
//! The Hero's Refresh is the screen's one per-row reload, which no neutral list
//! act names, so it stays the screen's own command.

use dioxus_native::prelude::*;

use crate::bridge::frame::list::{
    GuiListFrame, GuiListId, GuiListRowFrame, GuiRowActionId, GuiRowKey, GuiRowRole,
};
use crate::bridge::frame::playlists::rename_field_key;
use crate::bridge::intent::{GuiListAct, GuiListIntent};
use crate::bridge::playlists::GuiPlaylistsCommand;
use crate::window::arrangement::GuiArrangement;
use crate::window::channel::CoreLink;
use crate::window::components::control::pill::{Pill, PillTone};
use crate::window::components::list::{LibraryListHeader, LibraryTreeView};
use crate::window::components::panel::{DividerName, DividerSide, PanelDivider};
use crate::window::components::popup::PopupPlacement;
use crate::window::components::popup::menu::entry::{MenuEntry, MenuTone};
use crate::window::components::popup::menu::{Menu, MenuLook};
use crate::window::library::state::LibraryState;
use crate::window::list_states::{ListStates, RenameDraft};
use crate::window::menu_anchor::MenuAnchor;
use crate::window::resize::PanelWidthsStore;
use crate::window::sections::{SectionRef, Sections};
use crate::window::tokens::TypeRole;

/// The row the hero shows and a menu addresses: a playlist, or one item of the
/// open playlist. Stable ids, never positions.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Pick {
    Playlist(String),
    Item { playlist: String, item: String },
}

impl Pick {
    /// The stable row key the picked row carries in the tree's frame: a
    /// playlist's own id, or the item's id.
    fn key(&self) -> &str {
        match self {
            Self::Playlist(id) => id,
            Self::Item { item, .. } => item,
        }
    }
}

/// One control, in the hero's and the menu's order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Control {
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
}

/// The controls the row `pick` names offers.
fn controls_for(pick: &Pick) -> &'static [Control] {
    match pick {
        Pick::Playlist(_) => &Control::PLAYLIST,
        Pick::Item { .. } => &Control::ITEM,
    }
}

/// The row act one control's press reports (design D7): the neutral act the
/// core resolves to the command the screen runs today. `None` for the Rename
/// control, which opens the window's draft, and for Refresh, which is the
/// screen's own per-row reload.
fn row_action_for(control: Control) -> Option<GuiRowActionId> {
    match control {
        Control::Play => Some(GuiRowActionId::Play),
        Control::Shuffle => Some(GuiRowActionId::Shuffle),
        Control::Add => Some(GuiRowActionId::Enqueue),
        Control::Delete => Some(GuiRowActionId::Delete),
        Control::Rename | Control::Refresh => None,
    }
}

/// Run one control on the row `pick` names. The Rename control opens the
/// rename draft in the window's list state (design D11): the draft's row is
/// the `Field` row the frame carries under the playlist, and the draft's text
/// starts as the playlist's shown name. The Refresh control sends the screen's
/// per-row reload, which no neutral act names. Every other control reports its
/// row act as one [`GuiListIntent`], and the core resolves it.
fn run_control(
    link: &CoreLink,
    states: &ListStates,
    list_id: &GuiListId,
    frame: &GuiListFrame,
    pick: &Pick,
    control: Control,
) {
    if control == Control::Rename {
        if let Pick::Playlist(id) = pick
            && let Some((name, _)) = pick_title(frame, pick)
        {
            states.set_rename(
                list_id,
                Some(RenameDraft {
                    key: rename_field_key(id),
                    draft: name,
                }),
            );
        }
        return;
    }
    if control == Control::Refresh {
        if let Pick::Playlist(id) = pick {
            // The core opens the playlist a per-row Refresh names, so the
            // window's tree records the open the core is about to hold.
            states.set_open(list_id, &GuiRowKey::new(id.clone()), true);
            link.playlists(GuiPlaylistsCommand::Refresh {
                id: Some(id.clone()),
            });
        }
        return;
    }
    if let Some(action) = row_action_for(control) {
        link.list(GuiListIntent::new(
            list_id.clone(),
            GuiListAct::RowAction(GuiRowKey::new(pick.key()), action),
        ));
    }
}

/// The pick the row `key` names, `None` for a key the frame no longer holds:
/// a playlist row first, then an item of the open playlist.
fn pick_for_key(frame: &GuiListFrame, key: &GuiRowKey) -> Option<Pick> {
    let mut parent: Option<&GuiRowKey> = None;
    for row in frame.rows.iter() {
        match row.role {
            GuiRowRole::Root => {
                if row.key == *key {
                    return Some(Pick::Playlist(key.as_str().to_owned()));
                }
                parent = Some(&row.key);
            }
            GuiRowRole::Leaf if row.key == *key => {
                return parent.map(|playlist| Pick::Item {
                    playlist: playlist.as_str().to_owned(),
                    item: key.as_str().to_owned(),
                });
            }
            _ => {}
        }
    }
    None
}

/// The name and detail line the hero titles itself with, `None` when the
/// pick names a row the frame no longer holds.
fn pick_title(frame: &GuiListFrame, pick: &Pick) -> Option<(String, String)> {
    match pick {
        Pick::Playlist(id) => {
            let row = root_row(frame, id)?;
            let count = row.cells.trailing.as_ref()?;
            Some((row.cells.title.clone(), count.text.clone()))
        }
        Pick::Item { playlist, item } => {
            let open = root_row(frame, playlist)?;
            let row = frame
                .rows
                .iter()
                .find(|row| row.role == GuiRowRole::Leaf && row.key.as_str() == item)?;
            Some((row.cells.title.clone(), format!("In {}", open.cells.title)))
        }
    }
}

/// The tree's root row keyed `id`: one saved playlist.
fn root_row<'a>(frame: &'a GuiListFrame, id: &str) -> Option<&'a GuiListRowFrame> {
    frame
        .rows
        .iter()
        .find(|row| row.role == GuiRowRole::Root && row.key.as_str() == id)
}

/// The props of the screen.
#[derive(Props, Debug, Clone, PartialEq)]
pub struct PlaylistsScreenProps {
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
pub fn PlaylistsScreen(props: PlaylistsScreenProps) -> Element {
    let sections = consume_context::<Sections>();
    let library = consume_context::<LibraryState>();
    let states = consume_context::<ListStates>();
    let anchor = consume_context::<MenuAnchor>();
    let widths_store = consume_context::<PanelWidthsStore>();
    let mut drag_widths = widths_store.clone();
    let mut reset_widths = widths_store;
    let link = library.link.clone();

    // The screen's tree identity: the core mints one list for the screen, and
    // the one-open rule and the close clear below need it after the frame that
    // carries it is gone.
    let tree_id = sections
        .playlists
        .peek()
        .as_ref()
        .map(|frame| frame.id.clone());
    screen_hooks(&sections, states.clone(), anchor, tree_id);

    let Some(frame) = sections.playlists.cloned() else {
        return rsx! {};
    };
    let list_id = frame.id.clone();
    let wide = props.arrangement == GuiArrangement::Wide;
    let state = states.state(&list_id);
    // The core's persisted pick wins when present, then the window's own pick,
    // falling back to the first playlist until the user picks a row.
    let picked = frame
        .selected
        .as_ref()
        .or(state.selected.as_ref())
        .and_then(|key| pick_for_key(&frame, key))
        .or_else(|| {
            frame
                .rows
                .iter()
                .find(|row| row.role == GuiRowRole::Root)
                .map(|row| Pick::Playlist(row.key.as_str().to_owned()))
        });
    // The right-click menu names the row the tree's right-press picked: the
    // level's context press picks first and the act opens at the pointer, so
    // the picked row is the menu's row.
    let menu_pick = state
        .selected
        .as_ref()
        .or(frame.selected.as_ref())
        .and_then(|key| pick_for_key(&frame, key));

    let tree = tree_pane(&frame, wide, props.list_width);
    let hero = hero_column(&frame, &link, &states, &list_id, picked.as_ref(), wide);
    let menu = menu_view(anchor, menu_pick, &frame, &link, &states, &list_id);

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
                if anchor.point().is_some() {
                    anchor.close();
                }
            },
            if wide {
                {tree}
                // The tree column's divider: dragging resizes it, a
                // double-click returns the canvas width.
                PanelDivider {
                    side: DividerSide::Left,
                    name: DividerName::Hero,
                    width: props.list_width,
                    on_drag: move |width| {
                        drag_widths.drag_hero_width(width, props.library_column);
                    },
                    on_reset: move |()| {
                        reset_widths.reset_hero_width();
                    },
                }
                {hero}
            } else {
                {hero}
                {tree}
            }
            if let Some(menu) = menu {
                {menu}
            }
        }
    }
}

/// Register the screen's hooks in one fixed order: the mount's menu close, the
/// one-open rule, the pick mirror, and the open-set clear on drop.
fn screen_hooks(
    sections: &Sections,
    states: ListStates,
    anchor: MenuAnchor,
    tree_id: Option<GuiListId>,
) {
    // A mount closes any pointer-anchored menu an earlier screen opened: the
    // point belonged to the surface that left.
    use_effect(move || anchor.close());

    // The core holds one playlist open at a time — its open fact is a single
    // playlist — while the window's tree writes the node the user opens
    // (design D11). Keep only the node the last toggle opened, so a second
    // open closes the first in the window too, also while neither playlist's
    // items are in the frame.
    let rule_states = states.clone();
    let rule_id = tree_id.clone();
    use_effect(move || {
        let Some(id) = rule_id.clone() else {
            return;
        };
        rule_states.update(&id, |state| {
            if let Some(last) = state.open.last().cloned() {
                state.open.retain(|key| *key == last);
            }
        });
    });

    // The window's list state owns the tree's open set (design D11): the tree
    // writes the node the user opens and the core's one open playlist follows
    // that act, so the frame mirrors no open fact back. The pick falls back to
    // the first playlist while it names no row. The mirror follows the frame
    // alone (`ListStates::mirror`), so a store write the frame has not
    // answered yet never re-runs this effect to read the stale frame back over
    // it; the repair reads the store through the same unfollowed read.
    let sync_states = states.clone();
    let sync_sections = sections.clone();
    use_effect(move || {
        let Some(frame) = sync_sections.playlists.cloned() else {
            return;
        };
        let id = frame.id.clone();
        let picked = sync_states.peek_state(&id);
        let held = frame
            .selected
            .as_ref()
            .or(picked.selected.as_ref())
            .and_then(|key| pick_for_key(&frame, key))
            .is_some();
        if let Some(core_pick) = frame.selected.as_ref()
            && picked.selected.as_ref() != Some(core_pick)
            && pick_for_key(&frame, core_pick).is_some()
        {
            let key = core_pick.clone();
            sync_states.mirror(&id, move |state| state.selected = Some(key));
        } else if !held
            && let Some(first) = frame.rows.iter().find(|row| row.role == GuiRowRole::Root)
        {
            let key = first.key.clone();
            sync_states.mirror(&id, move |state| state.selected = Some(key));
        }
    });

    // The screen's close clears the core's open playlist
    // (`close_gui_playlists`), so the window's open set clears with it: the
    // frame carries no open fact, and a reopen must start with nothing open,
    // as the core does. The rename draft clears with it too: the screen paints
    // no `/` field, so the draft is the one field that can outlive it, and a
    // draft left set would hold the keyboard with no input mounted, so every
    // key of the window would type into nothing.
    use_drop(move || {
        if let Some(id) = tree_id {
            states.mirror(&id, |state| {
                state.open.clear();
                state.rename = None;
            });
        }
    });
}

/// The tree column: the neutral frame's rows, in the column the divider drags
/// in Wide.
fn tree_pane(frame: &SectionRef<GuiListFrame>, wide: bool, list_width: f32) -> Element {
    let class = if wide {
        "flex min-h-0 flex-col flex-none border-r"
    } else {
        "flex min-h-0 flex-col min-w-0 flex-1"
    };
    let width = if wide {
        format!("width: {list_width}px; ")
    } else {
        String::new()
    };
    let style = format!(
        "{width}background: var(--canvas-library-panel); border-color: var(--canvas-border);"
    );
    rsx! {
        div {
            "data-playlists-region": "tree",
            class,
            style,
            // The screen's own heading and refresh band, above the tree: the
            // list level paints the band as its own component, and this screen
            // is the one mount that carries no summary panel under it.
            LibraryListHeader { section: frame.clone() }
            LibraryTreeView { section: frame.clone() }
        }
    }
}

/// The hero column: the picked row's control set, beside the tree in Wide and
/// above it otherwise.
fn hero_column(
    frame: &SectionRef<GuiListFrame>,
    link: &CoreLink,
    states: &ListStates,
    list_id: &GuiListId,
    picked: Option<&Pick>,
    wide: bool,
) -> Element {
    let class = if wide {
        "flex min-h-0 min-w-0 flex-1 flex-col"
    } else {
        "flex flex-none flex-col"
    };
    rsx! {
        div {
            "data-playlists-region": "hero",
            class,
            style: "background: var(--canvas-library-column); overflow-y: auto;",
            { hero_pane(frame, link, states, list_id, picked) }
        }
    }
}

/// The right-click menu at the anchor point, `None` while the menu is closed or
/// no row is picked.
fn menu_view(
    anchor: MenuAnchor,
    pick: Option<Pick>,
    frame: &SectionRef<GuiListFrame>,
    link: &CoreLink,
    states: &ListStates,
    list_id: &GuiListId,
) -> Option<Element> {
    let (point, target) = anchor.point().zip(pick)?;
    let controls = controls_for(&target);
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
    let select_states = states.clone();
    let select_list_id = list_id.clone();
    let select_frame = frame.clone();
    let on_select = Callback::new(move |index: usize| {
        if let Some(control) = controls.get(index) {
            run_control(
                &select_link,
                &select_states,
                &select_list_id,
                &select_frame,
                &target,
                *control,
            );
        }
        anchor.close();
    });
    Some(rsx! {
        div {
            class: "fixed",
            style: "left: 0; top: 0; width: 0; height: 0; z-index: 30;",
            // A press on the menu does not close it.
            onpointerdown: move |event: PointerEvent| event.stop_propagation(),
            Menu {
                look: MenuLook::RowActions,
                placement: PopupPlacement {
                    top: Some(format!("{}px", point.y)),
                    left: Some(format!("{}px", point.x)),
                    ..PopupPlacement::default()
                },
                entries,
                on_select: Some(on_select),
                label: Some("Playlist actions".to_owned()),
            }
        }
    })
}

/// The hero: the picked row's title and its control set, or a hint while no
/// row is picked.
fn hero_pane(
    frame: &SectionRef<GuiListFrame>,
    link: &CoreLink,
    states: &ListStates,
    list_id: &GuiListId,
    picked: Option<&Pick>,
) -> Element {
    // The hint and the picked row's name and detail paint a role of the scale
    // (D1 of `gui-ui-refresh`): the hint is body prose, the name the hero's
    // title, and the detail line a caption. The detail is one site for a
    // playlist's count and for the `In <playlist>` line, so it takes the prose
    // caption and no face of its own.
    let hint_role = TypeRole::Body.css();
    let title_role = TypeRole::Title.css();
    let detail_role = TypeRole::SmallProse.css();
    let Some(picked) = picked else {
        return rsx! {
            div {
                style: "padding: 24px; {hint_role} color: var(--canvas-muted);",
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
                    style: "{title_role} color: var(--canvas-heading);",
                    "{title}"
                }
                span {
                    style: "{detail_role} color: var(--canvas-muted);",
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
                        let run_states = states.clone();
                        let run_list_id = list_id.clone();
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
                                    run_control(&run_link, &run_states, &run_list_id, &run_frame, &target, control);
                                })),
                            }
                        }
                    }
                }
            }
        }
    }
}
