//! The Settings form well (`gui-component-architecture` design D1, D2, D10): the
//! recessed box a section paints its forms in — the Feeds add/edit form and the
//! two Service setup forms. One well paints the labels above its fields, the
//! stack of fields, the captioned choice (the Feeds kind pick and the Snapclient
//! mixer), an error or status line, and the form's own actions.
//!
//! The well takes its content as data (design D2): a mono identity line, a FIELD
//! BASE field, a captioned pick, a notice line, or a run of action buttons. The
//! form's state stays the section's (design D11): the well paints the values it
//! is given and calls the acts it carries.
//!
//! The look lives in `assets/app.css`, keyed by the well's `data-settings-well`
//! attribute (design D10): the well's own values are `--settings-well-*` tokens.

use dioxus_native::prelude::*;
use mbv_client_core::forms::{FormFieldRule, FormRefusal};

use crate::window::components::control::pick_button::PickLook;
use crate::window::components::field::input::{Field, SecretReveal};
use crate::window::components::field::look::FieldLook;
use crate::window::components::settings_row::card::{SettingsActionData, SettingsNotice};
use crate::window::components::settings_row::row::{SettingsInk, SettingsRowPick};
use crate::window::components::settings_row::style::{self, ActionJustify};
use crate::window::truncate::{TextStyle, Truncate};

/// One form well, as data.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SettingsWellData {
    /// The well's blocks, in paint order.
    pub blocks: Vec<SettingsWellBlock>,
    /// The form took the keyboard: the section's focus hold re-arms.
    pub on_focus_in: Option<Callback<()>>,
    /// The form lost the keyboard: the section's focus hold drops.
    pub on_focus_out: Option<Callback<()>>,
    /// The consumer's markers: the form the well paints.
    pub attrs: Vec<Attribute>,
}

/// A block of a form well.
#[derive(Debug, Clone, PartialEq)]
pub enum SettingsWellBlock {
    /// A mono note: the edit's identity.
    Text(SettingsWellText),
    /// A FIELD BASE field.
    Field(SettingsWellField),
    /// A grid of blocks: the two columns a field or a value pair paints in.
    Grid(Vec<SettingsWellBlock>),
    /// A read-only value: a label over the box that names a saved fact.
    Value(SettingsWellValue),
    /// A captioned pick control and its menu.
    Choice(SettingsWellChoice),
    /// A line of text at one ink.
    Notice(SettingsNotice),
    /// The form's actions, at the trailing edge.
    Actions(Vec<SettingsActionData>),
}

/// A mono note in a well.
#[derive(Debug, Clone, PartialEq)]
pub struct SettingsWellText {
    /// The line's text.
    pub text: String,
    /// The ink it paints.
    pub ink: SettingsInk,
}

impl SettingsWellText {
    /// The note at `ink`.
    #[must_use]
    pub fn new(text: impl Into<String>, ink: SettingsInk) -> Self {
        Self {
            text: text.into(),
            ink,
        }
    }
}

/// One field of a form: the field's rule, the label above the input, the
/// input's accessible name, its placeholder, its secret fact with the show/hide
/// control's facts, and the draft's value and write.
///
/// The rule (change `per-source-settings-pages`, design D11) is the field's one
/// declaration: its name is the field's `data-settings-field` name, and its
/// requirement drives the required mark and the check the form runs, so the mark
/// and the check cannot disagree.
#[derive(Debug, Clone, PartialEq)]
pub struct SettingsWellField {
    /// The field's rule: its name, its refusal label, and its requirement.
    pub rule: FormFieldRule,
    /// The label above the input.
    pub label: String,
    /// The input's accessible name.
    pub aria_label: String,
    /// The input's placeholder, where it names one.
    pub placeholder: Option<String>,
    /// Whether the input holds a secret.
    pub secret: bool,
    /// The show/hide control a secret field paints (change
    /// `unify-service-setup-lifecycle`, design D6): whether the field shows its
    /// typed text now, the press that flips it, and the control's own markers.
    pub reveal: Option<SecretReveal>,
    /// Whether a saved credential covers a
    /// `RequiredUnlessSaved` rule, so the field paints no mark
    /// while it does (spec `gui-settings-screen`).
    pub saved: bool,
    /// The refusal this field paints under its input, where the form's refusal
    /// names it.
    pub error: Option<String>,
    /// The draft's value.
    pub value: String,
    /// The input's own markers: its `data-settings-field` name.
    pub input_attrs: Vec<Attribute>,
    /// A keystroke: the new draft text.
    pub on_input: Callback<String>,
    /// Whether the input holds the keyboard while the fact does
    /// (focus-while-open): a setup well is always visible, so its first field
    /// names the ask that puts the keyboard in it, and `None` leaves the DOM
    /// focus alone.
    pub open: Option<bool>,
    /// The input took the keyboard: a setup field asks for the keyboard with
    /// it, so the hold and the asked fact arm together however the focus
    /// arrived (PR 1091 review, 2026-12-03).
    pub on_focus: Option<Callback<()>>,
    /// The input's mount event, which the form's first field uses to take the
    /// keyboard.
    pub on_mounted: Option<Callback<Event<MountedData>>>,
    /// Whether the Settings content cursor rests on this field, as the rows
    /// paint their own cursor fact (the Services wells' fields are entries).
    pub cursor: bool,
}

impl SettingsWellField {
    /// The field of `rule` under `label` and `aria_label`, showing `value`,
    /// whose keystroke runs `on_input`. Every Settings form builds its fields
    /// here, so the `data-settings-field` attribute cannot drift from the names
    /// the cursor walks and the check refuses, and the mark follows the same
    /// rule the check runs (change `per-source-settings-pages`, design D11).
    #[must_use]
    pub fn new(
        rule: FormFieldRule,
        label: impl Into<String>,
        aria_label: impl Into<String>,
        value: impl Into<String>,
        on_input: Callback<String>,
    ) -> Self {
        Self {
            rule,
            label: label.into(),
            aria_label: aria_label.into(),
            placeholder: None,
            secret: false,
            reveal: None,
            saved: false,
            error: None,
            value: value.into(),
            input_attrs: vec![Attribute::new(
                "data-settings-field",
                rule.name,
                None,
                false,
            )],
            on_input,
            open: None,
            on_focus: None,
            on_mounted: None,
            cursor: false,
        }
    }

    /// Whether the field must hold a value to submit, which the frame paints as
    /// its required mark: a required field, and a credential field while no
    /// saved credential covers it. A saved credential is not required
    /// (spec `gui-settings-screen`).
    #[must_use]
    pub fn required(&self) -> bool {
        self.rule.requirement.demands(self.saved)
    }

    /// Take the refusal this field paints, where the form's `refusal` names it:
    /// the refusal matches the rule's name, never an index, so a field paints
    /// only its own (change `per-source-settings-pages`, design D11).
    pub fn paint_refusal(&mut self, refusal: Option<&FormRefusal>) {
        self.error = refusal
            .filter(|refusal| refusal.field == self.rule.name)
            .map(|refusal| refusal.message.clone());
    }

    /// The text an empty field shows.
    #[must_use]
    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    /// The text an empty field shows, where the consumer names one only for one
    /// fact: a secret field over a saved credential says that the empty field
    /// keeps the credential (change `unify-service-setup-lifecycle`, design D6).
    #[must_use]
    pub fn hint(mut self, placeholder: Option<String>) -> Self {
        self.placeholder = placeholder;
        self
    }

    /// Whether the field shows its typed text now, and the show/hide control's
    /// press (change `unify-service-setup-lifecycle`, design D6).
    #[must_use]
    pub fn reveal(mut self, shown: bool, onpress: Callback<()>) -> Self {
        self.reveal = Some(SecretReveal {
            shown,
            onpress,
            attrs: Vec::new(),
        });
        self
    }

    /// Whether the input holds a secret.
    #[must_use]
    pub fn secret(mut self, secret: bool) -> Self {
        self.secret = secret;
        self
    }

    /// Whether a saved credential covers this field, which paints no mark while
    /// it does.
    #[must_use]
    pub fn saved(mut self, saved: bool) -> Self {
        self.saved = saved;
        self
    }

    /// The input's mount event, which the form's first field uses to take the
    /// keyboard.
    #[must_use]
    pub fn mount_focus(mut self, on_mounted: Callback<Event<MountedData>>) -> Self {
        self.on_mounted = Some(on_mounted);
        self
    }
}

/// A well's read-only value: the caption above the box, and the fact it names.
#[derive(Debug, Clone, PartialEq)]
pub struct SettingsWellValue {
    /// The caption above the box.
    pub label: String,
    /// The saved value the box names.
    pub value: String,
    /// Whether the value paints in the mono face.
    pub mono: bool,
    /// The consumer's markers.
    pub attrs: Vec<Attribute>,
}

impl SettingsWellValue {
    /// The value under `label`.
    #[must_use]
    pub fn new(label: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
            mono: false,
            attrs: Vec::new(),
        }
    }

    /// The value in the mono face.
    #[must_use]
    pub fn mono(mut self, mono: bool) -> Self {
        self.mono = mono;
        self
    }

    /// The value with its own markers.
    #[must_use]
    pub fn attrs(mut self, attrs: Vec<Attribute>) -> Self {
        self.attrs = attrs;
        self
    }
}

/// A well's captioned pick: the form's named choice and its values menu.
#[derive(Debug, Clone, PartialEq)]
pub struct SettingsWellChoice {
    /// The caption above the control.
    pub caption: String,
    /// The muted line under the control: what the choice needs of the machine,
    /// where it names one.
    pub help: Option<String>,
    /// The control and its values menu.
    pub pick: SettingsRowPick,
}

/// The props of the well.
#[derive(Props, Debug, Clone, PartialEq)]
pub struct SettingsWellProps {
    /// The well's content.
    pub data: SettingsWellData,
}

/// The form well.
#[component]
pub fn SettingsWell(props: SettingsWellProps) -> Element {
    let data = props.data;
    let well_style = style::well_style();
    let focus_in = data.on_focus_in;
    let focus_out = data.on_focus_out;
    rsx! {
        div {
            style: "{well_style}",
            "data-settings-well": "",
            onfocusin: move |_| {
                if let Some(focus_in) = focus_in {
                    focus_in.call(());
                }
            },
            onfocusout: move |_| {
                if let Some(focus_out) = focus_out {
                    focus_out.call(());
                }
            },
            ..data.attrs,
            for block in data.blocks {
                {block.paint()}
            }
        }
    }
}

impl SettingsWellBlock {
    fn paint(self) -> Element {
        match self {
            Self::Text(text) => {
                let css = format!("{} color: {};", style::well_note_style(), text.ink.css());
                rsx! {
                    Truncate {
                        text: text.text,
                        class: "font-mono".to_owned(),
                        style: TextStyle::mono(12.0, 400.0),
                        css,
                    }
                }
            }
            Self::Field(field) => paint_field(field),
            Self::Grid(blocks) => {
                let grid = style::well_grid_style();
                rsx! {
                    div {
                        style: "{grid}",
                        for block in blocks {
                            {block.paint()}
                        }
                    }
                }
            }
            Self::Value(value) => {
                let host = style::well_value_style();
                let box_style = style::well_value_box_style(value.mono);
                let label = value.label;
                let text = value.value;
                rsx! {
                    label {
                        style: "{host}",
                        ..value.attrs,
                        "{label}"
                        span { style: "{box_style}", "{text}" }
                    }
                }
            }
            Self::Choice(choice) => {
                let caption_style = style::well_caption_style();
                let help_style = format!(
                    "{} color: {};",
                    style::well_note_style(),
                    SettingsInk::Muted.css()
                );
                let control = choice.pick.paint_control(PickLook::Field);
                rsx! {
                    label {
                        style: "{caption_style}",
                        "{choice.caption}"
                        div { class: "relative", {control} }
                        if let Some(help) = choice.help {
                            span {
                                style: "{help_style}",
                                "data-settings-choice-help": "",
                                "{help}"
                            }
                        }
                    }
                }
            }
            Self::Notice(notice) => notice.paint(),
            Self::Actions(actions) => {
                let actions_style = style::actions_style(ActionJustify::End);
                rsx! {
                    div {
                        class: "flex justify-end",
                        style: "{actions_style}",
                        for action in actions {
                            {action.paint()}
                        }
                    }
                }
            }
        }
    }
}

/// One field of the well: FIELD BASE under its label, with the show/hide
/// control a secret field carries (change `unify-service-setup-lifecycle`,
/// design D6). A field a saved credential covers marks its frame, so the
/// stylesheet shows the saved-credential hint the Settings look hides: the
/// field stays empty and the hint says an empty field keeps the credential.
fn paint_field(field: SettingsWellField) -> Element {
    let required = field.required();
    let attrs = if field.saved {
        vec![Attribute::new("data-field-saved", "", None, false)]
    } else {
        Vec::new()
    };
    rsx! {
        Field {
            look: FieldLook::Settings,
            attrs: attrs,
            label: Some(field.label),
            aria_label: field.aria_label,
            placeholder: field.placeholder,
            secret: field.secret,
            reveal: field.reveal,
            required: required,
            error: field.error,
            value: field.value,
            open: field.open,
            cursor: field.cursor,
            input_attrs: field.input_attrs,
            on_input: field.on_input,
            on_focus: field.on_focus,
            on_mounted: field.on_mounted,
        }
    }
}
