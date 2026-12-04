//! The Settings card (`gui-component-architecture` design D1, D2, D10): the
//! raised box a Settings section groups its rows in — a heading, an optional
//! trailing count or state badge, and a body of blocks. A card whose body is a
//! row list paints the canvas's row-list padding, so each row's divider spans
//! the card's inner width.
//!
//! The card takes its body as data (design D2): a setting row, an entry row
//! with an optional action beside it, a packed run of entry rows, a run of
//! action buttons, a notice line, a form well, or a choice grid. It takes no children and no `Element`, so a
//! section hands the card the facts it paints and keeps the state and the acts
//! (design D11).
//!
//! The look lives in `assets/app.css`, keyed by the card's `data-settings-card`
//! attributes and its rows and headed facts (design D10): the card's own values
//! are `--settings-card-*` tokens.

use dioxus_native::prelude::*;

use crate::window::components::control::button::{Button, ButtonKind};
use crate::window::components::control::pill::{Pill, PillKind, PillTone};
use crate::window::components::control::row::{Row, RowLead, RowLook, RowState};
use crate::window::components::control::text_button::TextButton;
use crate::window::components::settings_row::entry::SettingsEntryRow;
use crate::window::components::settings_row::row::SettingsRow;
use crate::window::components::settings_row::style::{self, ActionJustify};
use crate::window::components::settings_row::well::{SettingsWell, SettingsWellData};
use crate::window::components::settings_row::{SettingsEntryData, SettingsInk, SettingsRowData};
use crate::window::service_mark::{ServiceMark, ServiceMarkIcon};

/// The card's trailing content: a count line or a state badge.
#[derive(Debug, Clone, PartialEq)]
pub enum SettingsCardTrail {
    /// The count line a card's heading paints.
    Count(SettingsCardCount),
    /// A Service's state badge.
    State(SettingsCardState),
    /// An action button at the heading's end.
    Action(SettingsActionData),
    /// Several trailing parts, in paint order: a count and a button.
    Group(Vec<SettingsCardTrail>),
}

/// A card's count line.
#[derive(Debug, Clone, PartialEq)]
pub struct SettingsCardCount {
    /// The count's text, already formatted by the consumer.
    pub text: String,
    /// The consumer's markers.
    pub attrs: Vec<Attribute>,
}

impl SettingsCardCount {
    /// The count at `text`.
    #[must_use]
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            attrs: Vec::new(),
        }
    }

    /// The count with its own markers.
    #[must_use]
    pub fn attrs(mut self, attrs: Vec<Attribute>) -> Self {
        self.attrs = attrs;
        self
    }
}

/// A card's state badge.
#[derive(Debug, Clone, PartialEq)]
pub struct SettingsCardState {
    /// The state's label.
    pub label: String,
    /// The badge's tone.
    pub tone: PillTone,
    /// Whether the badge paints its leading dot.
    pub dot: bool,
    /// The consumer's markers.
    pub attrs: Vec<Attribute>,
}

impl SettingsCardState {
    /// The badge at `label` and `tone`, with its dot.
    #[must_use]
    pub fn new(label: impl Into<String>, tone: PillTone) -> Self {
        Self {
            label: label.into(),
            tone,
            dot: true,
            attrs: Vec::new(),
        }
    }

    /// The badge without its leading dot.
    #[must_use]
    pub fn dot(mut self, dot: bool) -> Self {
        self.dot = dot;
        self
    }

    /// The badge with its own markers.
    #[must_use]
    pub fn attrs(mut self, attrs: Vec<Attribute>) -> Self {
        self.attrs = attrs;
        self
    }
}

impl SettingsCardTrail {
    fn paint(self) -> Element {
        match self {
            Self::Count(count) => {
                let style = style::card_count_style();
                let text = count.text;
                let attrs = count.attrs;
                rsx! { span { style: "{style}", ..attrs, "{text}" }}
            }
            Self::State(state) => rsx! {
                Pill {
                    label: state.label,
                    kind: PillKind::Badge,
                    tone: state.tone,
                    dot: state.dot,
                    attrs: state.attrs,
                }
            },
            Self::Action(action) => action.paint(),
            Self::Group(trail) => {
                let style = style::card_trail_style();
                rsx! {
                    span {
                        class: "flex flex-none items-center",
                        style: "{style}",
                        for part in trail {
                            {part.paint()}
                        }
                    }
                }
            }
        }
    }
}

/// A block of a card's body.
#[derive(Debug, Clone, PartialEq)]
pub enum SettingsCardBlock {
    /// One setting row.
    Row(SettingsRowData),
    /// One entry row, with an optional action beside it.
    Entry(SettingsEntryAction),
    /// A run of entry rows painted as one block, packed with no space between
    /// the rows — the block is what the card spaces, not each row.
    Entries(Vec<SettingsEntryAction>),
    /// A run of action buttons in one wrapping row.
    Actions(Vec<SettingsActionData>),
    /// A card's footer: its actions at the trailing edge, under a rule.
    Footer(Vec<SettingsActionData>),
    /// A line of text at one ink.
    Notice(SettingsNotice),
    /// A recessed well: a form.
    Well(SettingsWellData),
    /// A grid of choice rows and the Apply that resolves them.
    Choices(SettingsChoices),
}

/// An entry row and the action that follows it.
#[derive(Debug, Clone, PartialEq)]
pub struct SettingsEntryAction {
    /// The row.
    pub entry: SettingsEntryData,
    /// The action beside the row, where the section paints one.
    pub action: Option<SettingsActionData>,
}

/// The shape an action paints: a block button, or a bare word.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsActionLook {
    /// A CONTROL BASE block button of `kind`.
    Block(ButtonKind),
    /// A CONTROL BASE text button: the forms' Cancel.
    Word,
}

/// One action button.
#[derive(Debug, Clone, PartialEq)]
pub struct SettingsActionData {
    /// The button's label.
    pub label: String,
    /// The shape the action paints.
    pub look: SettingsActionLook,
    /// Whether the action is currently unavailable.
    pub disabled: bool,
    /// Whether the keyboard cursor rests on the button.
    pub cursor: bool,
    /// A press on the button.
    pub onpress: Option<Callback<()>>,
    /// The consumer's markers.
    pub attrs: Vec<Attribute>,
}

impl SettingsActionData {
    /// The block button at `label` and `kind`, acting on `onpress`.
    #[must_use]
    pub fn new(label: impl Into<String>, kind: ButtonKind, onpress: Callback<()>) -> Self {
        Self {
            label: label.into(),
            look: SettingsActionLook::Block(kind),
            disabled: false,
            cursor: false,
            onpress: Some(onpress),
            attrs: Vec::new(),
        }
    }

    /// The bare word at `label`, acting on `onpress`.
    #[must_use]
    pub fn word(label: impl Into<String>, onpress: Callback<()>) -> Self {
        Self {
            label: label.into(),
            look: SettingsActionLook::Word,
            disabled: false,
            cursor: false,
            onpress: Some(onpress),
            attrs: Vec::new(),
        }
    }

    /// The button with its disabled fact.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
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

impl SettingsActionData {
    pub(in crate::window::components::settings_row) fn paint(self) -> Element {
        match self.look {
            SettingsActionLook::Block(kind) => rsx! {
                Button {
                    label: self.label,
                    kind,
                    disabled: self.disabled,
                    cursor: self.cursor,
                    onpress: self.onpress,
                    attrs: self.attrs,
                }
            },
            SettingsActionLook::Word => rsx! {
                TextButton {
                    label: self.label,
                    disabled: self.disabled,
                    cursor: self.cursor,
                    onpress: self.onpress,
                    attrs: self.attrs,
                }
            },
        }
    }
}

/// A line of text in a card or a well.
#[derive(Debug, Clone, PartialEq)]
pub struct SettingsNotice {
    /// The line's text, already formatted by the consumer.
    pub text: String,
    /// The ink it paints.
    pub ink: SettingsInk,
    /// Whether the line paints the foot space a refusal line takes.
    pub foot: bool,
    /// Whether the line paints the Services alert row: the `ERROR` tag over the
    /// raised fill and the destructive edge.
    pub alert: bool,
    /// The consumer's markers.
    pub attrs: Vec<Attribute>,
}

impl SettingsNotice {
    /// The line at `ink`.
    #[must_use]
    pub fn new(text: impl Into<String>, ink: SettingsInk) -> Self {
        Self {
            text: text.into(),
            ink,
            foot: false,
            alert: false,
            attrs: Vec::new(),
        }
    }

    /// The line as the Services alert row.
    #[must_use]
    pub fn alert(mut self) -> Self {
        self.alert = true;
        self
    }

    /// The line with its foot space.
    #[must_use]
    pub fn foot(mut self) -> Self {
        self.foot = true;
        self
    }

    /// The line with its own markers.
    #[must_use]
    pub fn attrs(mut self, attrs: Vec<Attribute>) -> Self {
        self.attrs = attrs;
        self
    }
}

impl SettingsNotice {
    pub(in crate::window::components::settings_row) fn paint(self) -> Element {
        if self.alert {
            let style = style::alert_style();
            let tag = style::alert_tag_style();
            let text = self.text;
            return rsx! {
                div {
                    style: "{style}",
                    "data-settings-alert": "",
                    ..self.attrs,
                    span { class: "font-mono", style: "{tag}", "ERROR" }
                    span { "{text}" }
                }
            };
        }
        let style = style::notice_style(self.ink, self.foot);
        let text = self.text;
        rsx! { div { style: "{style}", ..self.attrs, "{text}" }}
    }
}

/// A grid of choice rows and its Apply.
#[derive(Debug, Clone, PartialEq)]
pub struct SettingsChoices {
    /// The boxes, in paint order.
    pub choices: Vec<SettingsChoice>,
    /// The Apply that resolves the grid.
    pub apply: SettingsActionData,
}

/// One box of a choice grid.
#[derive(Debug, Clone, PartialEq)]
pub struct SettingsChoice {
    /// The value the apply sends back, as the box's `data-settings-checkbox`
    /// marker paints it.
    pub value: String,
    /// The entry id the box and the content cursor read.
    pub entry: String,
    /// The box's label.
    pub label: String,
    /// Whether the box is checked.
    pub checked: bool,
    /// Whether the content cursor rests on the box.
    pub cursor: bool,
    /// A press on the box: the entry's activation.
    pub onpress: Callback<()>,
}

impl SettingsChoices {
    fn paint(self) -> Element {
        let grid = style::choice_grid_style();
        let choices = self.choices.into_iter().map(|choice| {
            let mut attrs = vec![
                Attribute::new("role", "checkbox", None, false),
                Attribute::new("aria-checked", choice.checked.to_string(), None, false),
                Attribute::new("data-settings-checkbox", choice.value, None, false),
                Attribute::new("data-settings-entry", choice.entry, None, false),
            ];
            if choice.cursor {
                attrs.push(Attribute::new("data-settings-cursor", "", None, false));
            }
            rsx! {
                Row {
                    label: choice.label,
                    look: RowLook::Choice,
                    lead: Some(RowLead::Box { checked: choice.checked }),
                    state: RowState {
                        current: choice.checked,
                        cursor: choice.cursor,
                    },
                    onpress: Some(choice.onpress),
                    attrs,
                }
            }
        });
        let actions = style::actions_style(ActionJustify::End);
        let apply = self.apply.paint();
        rsx! {
            div {
                class: "grid",
                style: "{grid}",
                "data-settings-checkbox-grid": "",
                for choice in choices {
                    {choice}
                }
            }
            div { class: "flex justify-end", style: "{actions}", {apply} }
        }
    }
}

/// One card, as data.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SettingsCardData {
    /// The card's heading. A card with no heading names itself through `label`
    /// instead.
    pub title: Option<String>,
    /// The card's accessible name while it paints no heading.
    pub label: Option<String>,
    /// The heading's trailing content: a count or a state badge.
    pub trail: Option<SettingsCardTrail>,
    /// The Service mark the heading leads with, where the card names a Service.
    pub mark: Option<ServiceMark>,
    /// Whether the card's body is a row list: the canvas's row-list padding and
    /// no gap.
    pub rows: bool,
    /// The card's body, in paint order.
    pub body: Vec<SettingsCardBlock>,
    /// The consumer's markers.
    pub attrs: Vec<Attribute>,
}

/// The props of the card.
#[derive(Props, Debug, Clone, PartialEq)]
pub struct SettingsCardProps {
    /// The card's content.
    pub data: SettingsCardData,
}

/// The one Settings card.
#[component]
pub fn SettingsCard(props: SettingsCardProps) -> Element {
    let data = props.data;
    let headed = data.title.is_some() || data.trail.is_some();
    let card_style = style::card_style();
    let head_style = style::card_head_style();
    let heading_style = style::card_heading_style();
    rsx! {
        section {
            class: "flex flex-col",
            style: "{card_style}",
            "aria-label": data.label,
            "data-settings-card": "",
            "data-settings-card-rows": data.rows.then_some(""),
            "data-settings-card-headed": headed.then_some(""),
            ..data.attrs,
            if headed {
                div {
                    class: "flex items-center justify-between",
                    style: "{head_style}",
                    "data-settings-card-head": "",
                    if let Some(mark) = data.mark {
                        ServiceMarkIcon { mark, size: 22 }
                    }
                    if let Some(title) = data.title {
                        h2 {
                            style: "{heading_style}",
                            "data-settings-card-heading": "",
                            "{title}"
                        }
                    }
                    if let Some(trail) = data.trail {
                        {trail.paint()}
                    }
                }
            }
            for block in data.body {
                {block.paint()}
            }
        }
    }
}

impl SettingsCardBlock {
    fn paint(self) -> Element {
        match self {
            Self::Row(row) => rsx! { SettingsRow { data: row } },
            Self::Entry(entry) => entry.paint(),
            Self::Entries(entries) => {
                let style = style::entries_style();
                rsx! {
                    div {
                        style: "{style}",
                        for entry in entries {
                            {entry.paint()}
                        }
                    }
                }
            }
            Self::Actions(actions) => {
                let style = style::actions_style(ActionJustify::Start);
                rsx! {
                    div {
                        class: "flex flex-wrap",
                        style: "{style}",
                        for action in actions {
                            {action.paint()}
                        }
                    }
                }
            }
            Self::Notice(notice) => notice.paint(),
            Self::Footer(actions) => {
                let style = style::footer_style();
                rsx! {
                    div {
                        class: "flex items-center justify-end",
                        style: "{style}",
                        "data-settings-card-footer": "",
                        for action in actions {
                            {action.paint()}
                        }
                    }
                }
            }
            Self::Well(well) => rsx! { SettingsWell { data: well } },
            Self::Choices(choices) => choices.paint(),
        }
    }
}

impl SettingsEntryAction {
    fn paint(self) -> Element {
        let host = style::entry_host_style();
        let action = self.action.map(SettingsActionData::paint);
        rsx! {
            div {
                class: "flex items-center",
                style: "{host}",
                SettingsEntryRow { data: self.entry }
                {action}
            }
        }
    }
}
