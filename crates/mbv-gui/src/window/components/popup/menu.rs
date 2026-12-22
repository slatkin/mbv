//! MENU (`gui-component-architecture` design D1, D2, D8, D10; invariant 38): the
//! window's one menu. Every menu the window paints — the Queue row menu over the
//! panel, the player menu, the Library item menu, the Settings pick and Feed
//! kind menus, the playlist actions, the Queue and playback-target choosers, the
//! Library dropdowns, and the track popover — paints through this level, so one
//! card, one entry, one press, and one cursor look serve them all.
//!
//! A menu takes data: its look as a [`MenuLook`], its placement as a
//! [`PopupPlacement`], its entries as [`MenuEntry`] values, its optional filter
//! as a [`MenuFilter`], its optional range as a [`MenuRange`], the marks of the
//! rows a surface reports, and its press callbacks. It takes no `Element`, no
//! children, and no closure that returns one (design D2), so no consumer hands
//! its own row to the menu. The card's chrome and placement are POPUP BASE's
//! ([`card_style`]); the menu adds the entry, the filter row, the range row, and
//! the divider above a destructive entry.
//!
//! The look lives in `assets/app.css`, keyed by the card's `data-popup` and
//! `data-menu` attributes (design D10). A look sets only the popup and entry
//! tokens' values at its own root: the canvas card at 230 px, the Library
//! dropdown at 20 rem, the chooser in the Queue's `--ef-*` chrome, and the track
//! popover above the panel. No row names a colour, size, or radius.
//!
//! The window holds no open, cursor, or chosen state: a menu paints the facts
//! its consumer carries, and a press sends the entry's own index, which the
//! consumer resolves (design D11) — or, for a row that names a target, the row's
//! own pointer act (design D8, task 10.4). A menu that closes on an outside
//! press passes its inside press, so POPUP BASE stops the press at the card.

use dioxus_native::prelude::*;

use crate::bridge::layout::RegionTarget;
use crate::window::channel::{CoreLink, double_click_act, press_act};
use crate::window::components::control::checkbox::CheckboxLook;
use crate::window::components::field::input::Field;
use crate::window::components::field::look::FieldLook;
use crate::window::components::popup::PopupPlacement;
use crate::window::components::popup::look::PopupLook;
use crate::window::components::popup::press::inside_press;
use crate::window::components::popup::style::card_style;

pub mod entry;
pub mod range;

use entry::{MenuEntry, MenuFlag, MenuTone};
pub use range::MenuRange;

/// One menu's look: the card and entry values the stylesheet sets at the card's
/// `data-menu` root.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MenuLook {
    /// The canvas's row menu: the card the Queue row menu, the player menu, the
    /// Library item menu, and the Settings menus paint.
    #[default]
    RowActions,
    /// A Library dropdown's popover: the collection, view, tab, and season
    /// dropdowns under their trigger.
    Dropdown,
    /// A chooser card in the Queue column's `--ef-*` chrome.
    Chooser,
    /// The player panel's track popover, above the panel's content.
    Popover,
}

impl MenuLook {
    /// The look's `data-menu` value.
    const fn name(self) -> &'static str {
        match self {
            Self::RowActions => "row-actions",
            Self::Dropdown => "dropdown",
            Self::Chooser => "chooser",
            Self::Popover => "popover",
        }
    }

    /// The popup card the look hangs in.
    pub(super) const fn popup(self) -> PopupLook {
        match self {
            Self::RowActions => PopupLook::Menu,
            Self::Dropdown => PopupLook::Dropdown,
            Self::Chooser => PopupLook::Chooser,
            Self::Popover => PopupLook::Popover,
        }
    }

    /// The checkbox control's look for a checkbox entry: the row menu's 14 px
    /// box beside its label, and the dropdown's collection box.
    pub(super) const fn checkbox(self) -> CheckboxLook {
        match self {
            Self::Dropdown => CheckboxLook::Collections,
            Self::RowActions | Self::Chooser | Self::Popover => CheckboxLook::Menu,
        }
    }

    /// The card's role: a popover is a dialog, every other menu is a menu.
    const fn role(self) -> &'static str {
        match self {
            Self::Popover => "dialog",
            Self::RowActions | Self::Dropdown | Self::Chooser => "menu",
        }
    }
}

/// The filter row a dropdown paints above its entries: the draft it holds, its
/// placeholder, the keystroke that writes the draft, and the consumer's hooks on
/// the input.
#[derive(Clone, PartialEq)]
pub struct MenuFilter {
    /// The draft text the filter field paints.
    pub value: String,
    /// The input's placeholder, when the consumer names one.
    pub placeholder: Option<String>,
    /// A keystroke: the new draft text.
    pub on_input: Callback<String>,
    /// The consumer's own attributes on the input: its hooks.
    pub attrs: Vec<Attribute>,
}

impl std::fmt::Debug for MenuFilter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MenuFilter")
            .field("value", &self.value)
            .field("placeholder", &self.placeholder)
            .finish_non_exhaustive()
    }
}

/// The props of the menu.
#[derive(Props, Clone, PartialEq)]
pub struct MenuProps {
    /// The menu's look.
    pub look: MenuLook,
    /// Whether the menu paints. A closed menu paints nothing, so its consumer
    /// may mount it always.
    #[props(default = true)]
    pub open: bool,
    /// The card's measured placement; a look's own values stand where it names
    /// none.
    #[props(default)]
    pub placement: PopupPlacement,
    /// The card's accessible name, when the consumer gives it one.
    #[props(default)]
    pub label: Option<String>,
    /// The line the card carries above its range and entries: a non-interactive
    /// heading that names what the menu shows (the Speaker dropdown's output
    /// or the place the audio plays, design D8 of `local-audio-output`). It
    /// takes no press and no cursor.
    #[props(default)]
    pub heading: Option<String>,
    /// The entries, in paint order.
    #[props(default)]
    pub entries: Vec<MenuEntry>,
    /// The target each painted row sends its press as, in paint order (design
    /// D8). A row with a target sends its act instead of the consumer's
    /// `on_select`, and reports no region. An entry that carries its own
    /// [`MenuEntry::target`] sends that one, so a row whose act belongs to the
    /// row rather than to a position needs no list here.
    #[props(default)]
    pub row_targets: Vec<RegionTarget>,
    /// The target each painted row sends its double-click as, in paint order.
    /// A row with one sends it on the gesture and reports no region, exactly
    /// as it sends its press; a row without one answers no double-click, so
    /// the gesture reaches nothing. Only a menu whose gesture pair differs
    /// names these — the Queue chooser, whose entry's press shows the queue
    /// and whose double-click opens its name.
    #[props(default)]
    pub row_double_targets: Vec<RegionTarget>,
    /// The filter row a dropdown paints above its entries.
    #[props(default)]
    pub filter: Option<MenuFilter>,
    /// The range row a row menu paints above its entries: a label, a slider,
    /// and an editable value (design D6, D14).
    #[props(default)]
    pub range: Option<MenuRange>,
    /// The press on an entry: it carries the entry's own index where the frame
    /// names one, the paint order otherwise.
    #[props(default)]
    pub on_select: Option<Callback<usize>>,
    /// The press inside the card, for a menu whose owner closes it on an outside
    /// press: the card stops the press there and runs this act.
    #[props(default)]
    pub on_press: Option<Callback<()>>,
    /// The consumer's own attributes on the card: its hooks.
    #[props(default)]
    pub attrs: Vec<Attribute>,
}

impl std::fmt::Debug for MenuProps {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MenuProps")
            .field("look", &self.look)
            .field("open", &self.open)
            .field("placement", &self.placement)
            .field("label", &self.label)
            .field("entries", &self.entries)
            .finish_non_exhaustive()
    }
}

/// The filter row: FIELD BASE's menu look, which the card runs edge to edge
/// above the entries.
fn paint_filter(filter: &MenuFilter) -> Element {
    rsx! {
        Field {
            value: filter.value.clone(),
            look: FieldLook::Menu,
            aria_label: "Filter the choices".to_owned(),
            placeholder: filter.placeholder.clone(),
            open: Some(true),
            clear: Some("Clear filter".to_owned()),
            on_input: filter.on_input,
            input_attrs: filter.attrs.clone(),
        }
    }
}

/// The menu: the anchored card, the optional filter row, and one row per entry,
/// with the canvas's divider above a destructive entry. The window holds no open,
/// cursor, or chosen state; a press sends the entry's index or its own act, and a
/// mount hands the row's mark to the surface that reports it.
#[component]
pub fn Menu(props: MenuProps) -> Element {
    // The window's link, the edge a row's act leaves through (design D8).
    let link = try_consume_context::<CoreLink>();
    if !props.open {
        return rsx! {};
    }
    let look = props.look;
    let mut attrs = vec![
        Attribute::new("data-popup", look.popup().name(), None, false),
        Attribute::new("data-menu", look.name(), None, false),
    ];
    // The canvas menu's own card marker, which the window's row-menu locations
    // query. A chooser and a dropdown name their cards through the consumer's
    // own hooks, because their marker's value is the consumer's identity.
    if look == MenuLook::RowActions {
        attrs.push(Attribute::new("data-row-menu", "", None, false));
    }
    attrs.extend(props.attrs.iter().cloned());
    let style = card_style(&props.placement);
    let role = look.role();
    attrs.push(Attribute::new("role", role, None, false));
    if let Some(label) = props.label.as_deref() {
        attrs.push(Attribute::new("aria-label", label, None, false));
    }
    let on_press = props.on_press;
    rsx! {
        div {
            style: "{style}",
            onpointerdown: move |event: PointerEvent| {
                if on_press.is_some() {
                    inside_press(&event, on_press);
                }
            },
            ..attrs,
            if let Some(heading) = props.heading.as_ref() {
                div { "data-menu-heading": "", "{heading}" }
            }
            if let Some(filter) = props.filter.as_ref() {
                { paint_filter(filter) }
            }
            if let Some(range) = props.range.as_ref() {
                { range::paint_range(range) }
            }
            div {
                "data-menu-list": "",
                for (position, entry) in props.entries.iter().enumerate() {
                    if entry.tone == MenuTone::Destructive
                        || entry.flags.contains(&MenuFlag::SeparatorBefore)
                    {
                        div { "data-menu-divider": "", }
                    }
                    {
                        {
                            let target = entry
                                .target
                                .clone()
                                .or_else(|| props.row_targets.get(position).cloned());
                            entry::entry_row(
                                look,
                                entry,
                                position,
                                target.clone().and_then(|target| press_act(link.clone(), target)),
                                props
                                    .row_double_targets
                                    .get(position)
                                    .cloned()
                                    .and_then(|target| double_click_act(link.clone(), target)),
                                props.on_select,
                            )
                        }
                    }
                }
            }
        }
    }
}
