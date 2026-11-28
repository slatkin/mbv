//! BAR BASE's popup-bearing slots (`gui-component-architecture` design D1, D2,
//! D8, D10): a dropdown's trigger and the MENU popover under it, and the Queue
//! header's switcher with its Queue chooser.
//!
//! Both slots paint the trigger through CONTROL BASE's pill and the popover
//! through MENU, so one trigger measurement, one placement, and one card serve
//! every dropdown in the window. The window holds no open state here: the slot
//! paints the fact its consumer carries (design D11), and a press sends the
//! target it painted as its own act (design D8), so the slot reports no region.
//!
//! The dropdown itself is the shared [`LibraryDropdown`] presentation, which
//! measures its trigger and shifts a trailing popover so its leading edge stays
//! on screen; the switcher's chooser hangs under its switcher's own anchor, with
//! no measurement, as the Queue canvas places it.

use dioxus_native::prelude::*;

use crate::bridge::layout::RegionTarget;
use crate::window::components::control::glyph::ControlGlyph;
use crate::window::components::control::pill::{Pill, PillKind, PillTone};
use crate::window::components::library_dropdown::{LibraryDropdown, LibraryDropdownProps};
use crate::window::components::popup::menu::entry::MenuEntry;
use crate::window::components::popup::menu::{Menu, MenuLook};

/// The box a menu slot paints in: its own wrapping box, or the top bar's tab
/// strip place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BarMenuKind {
    /// A dropdown in a bar's trailing group.
    #[default]
    Plain,
    /// The Mini arrangement's destination dropdown, in the tab strip's place.
    Tabs,
}

impl BarMenuKind {
    /// The kind's `data-bar-menu` value.
    const fn name(self) -> &'static str {
        match self {
            Self::Plain => "plain",
            Self::Tabs => "tabs",
        }
    }
}

/// A dropdown slot: the shared Library dropdown's data, in the bar's wrapping
/// box.
#[derive(Debug, Clone, PartialEq)]
pub struct BarMenu {
    /// The dropdown's trigger, rows, filter, and callbacks.
    pub dropdown: LibraryDropdownProps,
    /// The box the dropdown paints in.
    pub kind: BarMenuKind,
    /// The box's own attributes: its markers.
    pub attrs: Vec<Attribute>,
}

impl BarMenu {
    /// The dropdown in the plain box.
    #[must_use]
    pub fn new(dropdown: LibraryDropdownProps) -> Self {
        Self {
            dropdown,
            kind: BarMenuKind::Plain,
            attrs: Vec::new(),
        }
    }

    /// The dropdown in `kind`'s box.
    #[must_use]
    pub fn kind(self, kind: BarMenuKind) -> Self {
        Self { kind, ..self }
    }

    /// The box's own attributes.
    #[must_use]
    pub fn attrs(self, attrs: Vec<Attribute>) -> Self {
        Self { attrs, ..self }
    }

    pub(super) fn paint(self) -> Element {
        let kind = self.kind.name();
        rsx! {
            div { "data-bar-menu": kind, ..self.attrs,
                LibraryDropdown { ..self.dropdown }
            }
        }
    }
}

/// The Queue header's switcher: the shown queue's name, its slot count, its
/// chevron, and the Queue chooser's dropdown under it.
#[derive(Debug, Clone, PartialEq)]
pub struct BarSwitcher {
    /// The shown queue's name, or the header's own title while it has none.
    pub label: String,
    /// The shown queue's slot count.
    pub count: String,
    /// Whether the chooser's dropdown paints.
    pub open: bool,
    /// The target the switcher's press sends as a pointer act (design D8,
    /// task 10.4): the switcher names what it painted, so it reports no region.
    pub target: RegionTarget,
    /// The chooser's accessible name.
    pub menu_label: String,
    /// The chooser's rows, in paint order.
    pub entries: Vec<MenuEntry>,
    /// The painted rows' targets, in row order: each row sends its own act.
    pub row_targets: Vec<RegionTarget>,
    /// The switcher's own attributes: its markers and its tooltip.
    pub attrs: Vec<Attribute>,
    /// The dropdown's own attributes: its markers.
    pub menu_attrs: Vec<Attribute>,
}

impl BarSwitcher {
    /// The switcher of `label`, counting `count` slots, with `entries` under it.
    #[must_use]
    pub fn new(
        label: impl Into<String>,
        count: impl Into<String>,
        target: RegionTarget,
        entries: Vec<MenuEntry>,
    ) -> Self {
        Self {
            label: label.into(),
            count: count.into(),
            open: false,
            target,
            menu_label: "Queue chooser".to_owned(),
            entries,
            row_targets: Vec::new(),
            attrs: Vec::new(),
            menu_attrs: Vec::new(),
        }
    }

    /// The switcher while its chooser paints.
    #[must_use]
    pub fn open(self, open: bool) -> Self {
        Self { open, ..self }
    }

    /// The chooser's row targets.
    #[must_use]
    pub fn row_targets(self, row_targets: Vec<RegionTarget>) -> Self {
        Self {
            row_targets,
            ..self
        }
    }

    /// The switcher's own attributes.
    #[must_use]
    pub fn attrs(self, attrs: Vec<Attribute>) -> Self {
        Self { attrs, ..self }
    }

    /// The dropdown's own attributes.
    #[must_use]
    pub fn menu_attrs(self, menu_attrs: Vec<Attribute>) -> Self {
        Self { menu_attrs, ..self }
    }

    pub(super) fn paint(self) -> Element {
        let chevron = if self.open {
            ControlGlyph::ChevronUp
        } else {
            ControlGlyph::ChevronDown
        };
        let mut trigger_attrs = vec![Attribute::new(
            "aria-expanded",
            self.open.to_string(),
            None,
            false,
        )];
        trigger_attrs.extend(self.attrs);
        let trigger = rsx! {
            Pill {
                label: self.label,
                kind: PillKind::Switcher,
                tone: PillTone::Neutral,
                glyph: Some(ControlGlyph::List),
                trail: Some(chevron),
                count: Some(self.count),
                target: Some(self.target),
                attrs: trigger_attrs,
            }
        };
        rsx! {
            div { "data-bar-switcher": "",
                {trigger}
                Menu {
                    look: MenuLook::Chooser,
                    open: self.open,
                    label: Some(self.menu_label),
                    entries: self.entries,
                    row_targets: self.row_targets,
                    attrs: self.menu_attrs,
                }
            }
        }
    }
}
