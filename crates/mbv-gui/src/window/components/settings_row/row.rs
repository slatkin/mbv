//! The setting row (`gui-component-architecture` design D1, D2, D10): the
//! label, the detail it shows, and the row's trailing controls, in the look a
//! card of setting rows paints — a 60 px row with its divider under every row
//! but the card's last, and the picked row's fill while the content pane holds
//! the keyboard. The compact look is the Keys section's 36 px row of chord
//! controls.
//!
//! The row's trailing end is [`SettingsRowSlot`] data — a text run, a switch, a
//! block button, a text button, or a pick button with its values menu — so a
//! consumer hands the row its content without an `Element` (design D2). A pick
//! slot carries its menu's entries and the acts its presses run; the row paints
//! the CONTROL BASE pick button and POPUP BASE's MENU, and the consumer keeps
//! the open menu and the choice (design D11).
//!
//! The row that paints the cursor reveals itself, the port of the screen's
//! `scrollIntoView` (D15): a mounted handle and one effect keep it in view.

use dioxus_native::prelude::*;

use crate::window::components::control::button::{Button, ButtonKind};
use crate::window::components::control::pick_button::{PickButton, PickLook};
use crate::window::components::control::switch::Switch;
use crate::window::components::control::text_button::TextButton;
use crate::window::components::cursor_reveal::cursor_reveal;
use crate::window::components::popup::PopupPlacement;
use crate::window::components::popup::menu::entry::{MenuEntry, MenuFlag};
use crate::window::components::popup::menu::{Menu, MenuLook};
use crate::window::components::settings_row::style::{self, RowAttrs};
use crate::window::theme::canvas_var;
use crate::window::truncate::{TextStyle, Truncate};

/// The ink a Settings part paints its text in: one of the canvas's hues.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SettingsInk {
    /// The heading hue: a row's label.
    #[default]
    Heading,
    /// The muted hue: a form's caption.
    Muted,
    /// The dim hue: a read-only value.
    Dim,
    /// The accent hue: a value that differs from its default.
    Accent,
    /// The destructive hue: a refusal and a failed setup.
    Destructive,
}

impl SettingsInk {
    /// The canvas token the ink paints.
    pub(super) fn css(self) -> String {
        canvas_var(match self {
            Self::Heading => "heading",
            Self::Muted => "muted",
            Self::Dim => "dim",
            Self::Accent => "accent",
            Self::Destructive => "destructive",
        })
    }
}

/// The row's look: its height, side space, and divider.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SettingsRowLook {
    /// The card's 60 px setting row: its divider and its margin into the card's
    /// side space.
    #[default]
    Setting,
    /// The Keys section's 36 px row of chord controls: no divider and no
    /// margin.
    Key,
}

impl SettingsRowLook {
    /// The look's `data-settings-row` name.
    const fn name(self) -> &'static str {
        match self {
            Self::Setting => "setting",
            Self::Key => "key",
        }
    }
}

/// One setting row, as data.
#[derive(Debug, Clone, PartialEq)]
pub struct SettingsRowData {
    /// The row's label.
    pub label: String,
    /// The ink the label paints.
    pub ink: SettingsInk,
    /// The row's trailing controls and values, in paint order.
    pub trailing: Vec<SettingsRowSlot>,
    /// Whether the row paints its divider; the last row of a card passes
    /// `false`.
    pub divider: bool,
    /// Whether the content cursor rests on this row while the content pane
    /// holds the keyboard.
    pub cursor: bool,
    /// The row's look.
    pub look: SettingsRowLook,
    /// A press anywhere in the row (`output-priority` design D8), with the row's
    /// mounted handle so the consumer reads the row's own box. `None` on a row
    /// that takes no press.
    pub onpress: Option<SettingsRowPress>,
    /// The consumer's own attributes: the row's markers.
    pub attrs: Vec<Attribute>,
}

/// A press on one card row (`output-priority` design D8): the press event, and
/// the handle the row paints, which names the row's place on screen. The
/// consumer keeps the act; the row only reports the press.
pub type SettingsRowPress = Callback<(PointerEvent, Event<MountedData>)>;

impl SettingsRowData {
    /// The row at `label`, in every other way the card's own: heading ink, the
    /// setting look, its divider painted, and no trailing content.
    #[must_use]
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            ink: SettingsInk::Heading,
            trailing: Vec::new(),
            divider: true,
            cursor: false,
            look: SettingsRowLook::Setting,
            onpress: None,
            attrs: Vec::new(),
        }
    }

    /// The row with `slot` appended to its trailing content.
    #[must_use]
    pub fn slot(mut self, slot: SettingsRowSlot) -> Self {
        self.trailing.push(slot);
        self
    }

    /// The row at `ink`.
    #[must_use]
    pub fn ink(mut self, ink: SettingsInk) -> Self {
        self.ink = ink;
        self
    }

    /// The row at `look`.
    #[must_use]
    pub fn look(mut self, look: SettingsRowLook) -> Self {
        self.look = look;
        self
    }

    /// The row with its cursor fact.
    #[must_use]
    pub fn cursor(mut self, cursor: bool) -> Self {
        self.cursor = cursor;
        self
    }

    /// The row with its divider fact.
    #[must_use]
    pub fn divider(mut self, divider: bool) -> Self {
        self.divider = divider;
        self
    }

    /// The row with its press fact.
    #[must_use]
    pub fn onpress(mut self, onpress: SettingsRowPress) -> Self {
        self.onpress = Some(onpress);
        self
    }

    /// The row with the consumer's markers.
    #[must_use]
    pub fn attrs(mut self, attrs: Vec<Attribute>) -> Self {
        self.attrs = attrs;
        self
    }
}

/// One value at a row's trailing end.
#[derive(Debug, Clone, PartialEq)]
pub enum SettingsRowSlot {
    /// A read-only value text: an info row's value.
    Text(SettingsRowText),
    /// A CONTROL BASE switch.
    Switch(SettingsRowSwitch),
    /// A CONTROL BASE block button.
    Button(SettingsRowButton),
    /// A CONTROL BASE text button.
    Word(SettingsRowWord),
    /// A CONTROL BASE pick button and the values menu it opens.
    Pick(SettingsRowPick),
}

/// A read-only value in a row.
#[derive(Debug, Clone, PartialEq)]
pub struct SettingsRowText {
    /// The value.
    pub text: String,
    /// The ink it paints.
    pub ink: SettingsInk,
    /// The consumer's markers.
    pub attrs: Vec<Attribute>,
}

impl SettingsRowText {
    /// The value at `ink`.
    #[must_use]
    pub fn new(text: impl Into<String>, ink: SettingsInk) -> Self {
        Self {
            text: text.into(),
            ink,
            attrs: Vec::new(),
        }
    }

    /// The value with its own markers.
    #[must_use]
    pub fn attrs(mut self, attrs: Vec<Attribute>) -> Self {
        self.attrs = attrs;
        self
    }
}

/// A switch in a row: a toggle row's control.
#[derive(Debug, Clone, PartialEq)]
pub struct SettingsRowSwitch {
    /// The switch's accessible name.
    pub label: String,
    /// Whether the toggle is on.
    pub checked: bool,
    /// A press on the switch: the row's activation.
    pub onpress: Callback<()>,
    /// The consumer's markers.
    pub attrs: Vec<Attribute>,
}

/// A block button in a row: a cycle row's value, or the card's action.
#[derive(Debug, Clone, PartialEq)]
pub struct SettingsRowButton {
    /// The button's label.
    pub label: String,
    /// The button's kind.
    pub kind: ButtonKind,
    /// Whether the action is currently unavailable.
    pub disabled: bool,
    /// Whether the keyboard cursor rests on the button.
    pub cursor: bool,
    /// A press on the button.
    pub onpress: Option<Callback<()>>,
    /// A press that reports whether Shift was held; set in place of `onpress`.
    pub onpress_shift: Option<Callback<bool>>,
    /// The consumer's markers.
    pub attrs: Vec<Attribute>,
}

impl SettingsRowButton {
    /// The button at `label` and `kind`, acting on `onpress`.
    #[must_use]
    pub fn new(label: impl Into<String>, kind: ButtonKind, onpress: Callback<()>) -> Self {
        Self {
            label: label.into(),
            kind,
            disabled: false,
            cursor: false,
            onpress: Some(onpress),
            onpress_shift: None,
            attrs: Vec::new(),
        }
    }

    /// The button at `label` and `kind`, whose press reports the Shift state it
    /// was made with (a stepper's control).
    #[must_use]
    pub fn shifted(label: impl Into<String>, kind: ButtonKind, onpress: Callback<bool>) -> Self {
        Self {
            label: label.into(),
            kind,
            disabled: false,
            cursor: false,
            onpress: None,
            onpress_shift: Some(onpress),
            attrs: Vec::new(),
        }
    }

    /// The button with its cursor fact.
    #[must_use]
    pub fn cursor(mut self, cursor: bool) -> Self {
        self.cursor = cursor;
        self
    }

    /// The button with its own markers.
    #[must_use]
    pub fn attrs(mut self, attrs: Vec<Attribute>) -> Self {
        self.attrs = attrs;
        self
    }
}

/// A text button in a row: the Keys section's reset.
#[derive(Debug, Clone, PartialEq)]
pub struct SettingsRowWord {
    /// The button's label.
    pub label: String,
    /// Whether the keyboard cursor rests on the button.
    pub cursor: bool,
    /// A press on the button.
    pub onpress: Option<Callback<()>>,
    /// The consumer's markers.
    pub attrs: Vec<Attribute>,
}

impl SettingsRowWord {
    /// The word at `label`, acting on `onpress`.
    #[must_use]
    pub fn new(label: impl Into<String>, onpress: Callback<()>) -> Self {
        Self {
            label: label.into(),
            cursor: false,
            onpress: Some(onpress),
            attrs: Vec::new(),
        }
    }

    /// The word with its cursor fact.
    #[must_use]
    pub fn cursor(mut self, cursor: bool) -> Self {
        self.cursor = cursor;
        self
    }

    /// The word with its own markers.
    #[must_use]
    pub fn attrs(mut self, attrs: Vec<Attribute>) -> Self {
        self.attrs = attrs;
        self
    }
}

/// A pick button in a row and the values menu it opens.
#[derive(Debug, Clone, PartialEq)]
pub struct SettingsRowPick {
    /// The setting's name, as the row's `data-settings-pick` marker names it.
    pub setting: String,
    /// The control's accessible name, already formatted by the consumer.
    pub label: String,
    /// The value the row shows now, already formatted by the consumer.
    pub value: String,
    /// The menu's accessible name.
    pub menu_label: String,
    /// Whether the row's menu is open.
    pub expanded: bool,
    /// Whether the keyboard cursor rests on the pick.
    pub cursor: bool,
    /// The values, in paint order.
    pub entries: Vec<MenuEntry>,
    /// A press on the control: the row's activation.
    pub onpress: Callback<()>,
    /// A press on a menu entry: the entry's index.
    pub on_select: Callback<usize>,
    /// A press inside the pick's own controls: the screen's cursor hide, which
    /// the press stops at the control.
    pub on_inside: Callback<()>,
    /// The control's own markers.
    pub attrs: Vec<Attribute>,
}

impl SettingsRowSlot {
    /// The slot's paint.
    fn paint(self) -> Element {
        match self {
            Self::Text(text) => text.paint(),
            Self::Switch(switch) => rsx! {
                Switch {
                    label: switch.label,
                    checked: switch.checked,
                    onpress: switch.onpress,
                    attrs: switch.attrs,
                }
            },
            Self::Button(button) => rsx! {
                Button {
                    label: button.label,
                    kind: button.kind,
                    disabled: button.disabled,
                    cursor: button.cursor,
                    onpress: button.onpress,
                    onpress_shift: button.onpress_shift,
                    attrs: button.attrs,
                }
            },
            Self::Word(word) => rsx! {
                TextButton {
                    label: word.label,
                    cursor: word.cursor,
                    onpress: word.onpress,
                    attrs: word.attrs,
                }
            },
            Self::Pick(pick) => pick.paint(),
        }
    }
}

impl SettingsRowText {
    fn css(&self) -> String {
        format!("color: {};", self.ink.css())
    }

    fn paint(self) -> Element {
        let style = self.css();
        let attrs = self.attrs;
        let text = self.text;
        rsx! { span { style: "{style}", ..attrs, "{text}" }}
    }
}

impl SettingsRowPick {
    /// The row's painted pick: the control's own box, marked with its setting.
    fn paint(self) -> Element {
        let setting = self.setting.clone();
        let control = self.paint_control(PickLook::Row);
        rsx! {
            div {
                class: "relative flex-none",
                "data-settings-pick": "{setting}",
                {control}
            }
        }
    }

    /// The pick button and its values menu, in `look`.
    pub(in crate::window::components::settings_row) fn paint_control(
        self,
        look: PickLook,
    ) -> Element {
        let inside = self.on_inside;
        let inside_press = inside;
        let on_select = self.on_select;
        let menu_label = self.menu_label.clone();
        let entries = self.entries;
        let expanded = self.expanded;
        rsx! {
            PickButton {
                value: self.value,
                look,
                label: self.label,
                expanded,
                cursor: self.cursor,
                onpress: self.onpress,
                onpointerdown: Some(EventHandler::new(move |_| inside_press.call(()))),
                attrs: self.attrs,
            }
            if expanded {
                Menu {
                    look: MenuLook::RowActions,
                    placement: PopupPlacement {
                        top: Some("calc(100% + 4px)".to_owned()),
                        right: Some("0".to_owned()),
                        ..PopupPlacement::default()
                    },
                    label: Some(menu_label),
                    entries,
                    on_select: Some(on_select),
                    on_press: Some(inside),
                }
            }
        }
    }
}

/// The entries a pick's values menu paints: `labels` in menu order, the entry
/// at `chosen` marked as the choice the setting holds, and the entry at
/// `current` marked as the open menu's cursor.
///
/// Every pick in the window builds its menu here (invariant 38, design D10), so
/// no consumer writes its own entry loop and the two flags mean the same thing
/// in every menu.
#[must_use]
pub fn pick_entries(
    labels: impl IntoIterator<Item = String>,
    chosen: Option<usize>,
    current: Option<usize>,
) -> Vec<MenuEntry> {
    labels
        .into_iter()
        .enumerate()
        .map(|(index, label)| {
            let mut flags = Vec::new();
            if chosen == Some(index) {
                flags.push(MenuFlag::Chosen);
            }
            if current == Some(index) {
                flags.push(MenuFlag::Current);
            }
            MenuEntry {
                label,
                flags,
                ..MenuEntry::default()
            }
        })
        .collect()
}

/// The props of the setting row.
#[derive(Props, Debug, Clone, PartialEq)]
pub struct SettingsRowProps {
    /// The row's content.
    pub data: SettingsRowData,
}

/// One setting row.
#[component]
pub fn SettingsRow(props: SettingsRowProps) -> Element {
    let data = props.data;
    let mut reveal = cursor_reveal(data.cursor);
    let handle = reveal;
    let press = data.onpress;
    let attrs = style::row_attrs(RowAttrs {
        look: data.look.name(),
        cursor: data.cursor,
        divider: data.divider,
        extra: data.attrs,
    });
    let row_style = style::row_style(data.ink);
    let trail_style = style::trail_style();
    let label = data.label;
    rsx! {
        div {
            style: "{row_style}",
            onmounted: move |event: Event<MountedData>| reveal.set(Some(event)),
            onpointerdown: move |event: PointerEvent| {
                if let (Some(onpress), Some(mounted)) = (press, handle.cloned()) {
                    onpress.call((event, mounted));
                }
            },
            ..attrs,
            Truncate {
                text: label,
                class: "min-w-0 flex-1".to_owned(),
                style: TextStyle::sans(14.0, 400.0),
                css: "font-size: 14px;".to_owned(),
            }
            span {
                class: "flex flex-none items-center",
                style: "{trail_style}",
                for slot in data.trailing {
                    {slot.paint()}
                }
            }
        }
    }
}
