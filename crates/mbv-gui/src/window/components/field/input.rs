//! The field (`gui-component-architecture` design D1, D2, D10, change
//! `per-source-settings-pages` design D11): the frame, the label above the
//! input, the input itself, the required mark beside the label, the error line
//! under the input, the clear control, and a secret field's show/hide control.
//! The look's values come from the field tokens (`assets/app.css`), so this
//! component names no colour, size, or radius.
//!
//! The frame is a `label`, as every field's frame is today: a press inside the
//! frame — on its padding, on the label, or on the clear control's surroundings
//! — hands the input the focus, and the input's own handlers report the rest.
//! The mount event arms the focus-while-open effect and then reaches the
//! consumer, which uses it for a form's first-field focus.
//!
//! The empty field's hint is the field's own span: Blitz paints no `placeholder`
//! attribute, so the level paints the hint over the input's text box, and the
//! look decides whether the hint paints at all.
//!
//! A secret field's input is a password input that paints the mask face while
//! it hides its text, and the show/hide control the consumer names flips both
//! (change `unify-service-setup-lifecycle`, design D6): the shown fact is the
//! consumer's — the window's own state — so the field paints what it is given.

use dioxus_native::prelude::*;

use crate::window::components::cursor_reveal::cursor_reveal;
use crate::window::components::field::clear::paint_clear;
use crate::window::components::field::focus::use_focus_open;
use crate::window::components::field::keys::take_key;
use crate::window::components::field::look::FieldLook;
use crate::window::components::field::reveal::paint_reveal;
use crate::window::components::field::style::{
    field_attrs, field_error_style, field_frame_style, field_input_style,
    field_invalid_input_style, field_placeholder_style, field_required_style,
    field_secret_input_style, field_secret_row_input_style, field_secret_row_style,
};

/// The show/hide control a secret field paints at its input's trailing edge
/// (change `unify-service-setup-lifecycle`, design D6): whether the field shows
/// its typed text now, the press that flips that fact, and the consumer's hooks
/// on the control.
#[derive(Debug, Clone, PartialEq)]
pub struct SecretReveal {
    /// Whether the field shows its typed text now.
    pub shown: bool,
    /// The control's press: it flips the shown fact.
    pub onpress: Callback<()>,
    /// The consumer's own attributes on the control: its hooks.
    pub attrs: Vec<Attribute>,
}

/// The props of the field.
#[derive(Props, Debug, Clone, PartialEq)]
pub struct FieldProps {
    /// The draft text the field paints: the owner's value.
    pub value: String,
    /// The field's look; the Library list's filter is the default.
    #[props(default)]
    pub look: FieldLook,
    /// The input's accessible name.
    pub aria_label: String,
    /// The label painted above the input, where the look paints one.
    #[props(default)]
    pub label: Option<String>,
    /// Whether the field must hold a value before its form submits (change
    /// `per-source-settings-pages`, design D11): the frame paints the ` *` mark
    /// after its label, and the input carries `aria-required`.
    #[props(default)]
    pub required: bool,
    /// The refusal this field paints under its input, where its form refused
    /// the submit (change `per-source-settings-pages`, design D11): the
    /// refusal's message in the destructive ink, and the input's invalid edge.
    #[props(default)]
    pub error: Option<String>,
    /// The input's placeholder, already formatted by the consumer; the label is
    /// the default where the look paints one.
    #[props(default)]
    pub placeholder: Option<String>,
    /// A keystroke: the new draft text.
    pub on_input: Callback<String>,
    /// Whether the field takes the keyboard while it holds (focus-while-open);
    /// `None` leaves the DOM focus alone, as an ordinary Settings field does.
    /// A setup well's first field names the ask that puts the keyboard in it.
    #[props(default)]
    pub open: Option<bool>,
    /// Whether the input holds a secret, which paints masked.
    #[props(default)]
    pub secret: bool,
    /// The show/hide control a secret field paints at its input's trailing
    /// edge; `None` paints no control, so the field keeps its mask.
    #[props(default)]
    pub reveal: Option<SecretReveal>,
    /// The clear control's accessible name and tooltip; the control paints
    /// while the draft holds text and the consumer names one.
    #[props(default)]
    pub clear: Option<String>,
    /// The clear control ran; the consumer that must put the keyboard back into
    /// the cleared field names this, as the Library's Search does.
    #[props(default)]
    pub on_cleared: Option<Callback<()>>,
    /// A bare Enter while the field holds the keyboard; `None` leaves the key
    /// to the window's key router.
    #[props(default)]
    pub on_commit: Option<Callback<()>>,
    /// A bare Esc while the field holds the keyboard; `None` leaves the key to
    /// the window's key router.
    #[props(default)]
    pub on_cancel: Option<Callback<()>>,
    /// Whether the Settings content cursor rests on this field: the frame
    /// paints the cursor fact and the field reveals itself, as every cursor row
    /// does.
    #[props(default)]
    pub cursor: bool,
    /// The input took the keyboard.
    #[props(default)]
    pub on_focus: Option<Callback<()>>,
    /// The input lost the keyboard.
    #[props(default)]
    pub on_blur: Option<Callback<()>>,
    /// The input's mount event, after the focus-while-open hook has it.
    #[props(default)]
    pub on_mounted: Option<Callback<Event<MountedData>>>,
    /// The consumer's own attributes on the frame: its hooks.
    #[props(default)]
    pub attrs: Vec<Attribute>,
    /// The consumer's own attributes on the input: its hooks.
    #[props(default)]
    pub input_attrs: Vec<Attribute>,
}

/// The field.
#[component]
pub fn Field(props: FieldProps) -> Element {
    let FieldProps {
        value,
        look,
        aria_label,
        placeholder,
        on_input,
        label,
        required,
        error,
        open,
        secret,
        reveal: secret_reveal,
        clear,
        on_cleared,
        on_commit,
        on_cancel,
        on_focus,
        on_blur,
        on_mounted,
        attrs,
        input_attrs,
        cursor,
    } = props;

    let mut mounted = use_focus_open(open);
    let mut reveal = cursor_reveal(cursor);
    let mut attrs = field_attrs(look, attrs);
    if cursor {
        attrs.push(Attribute::new("data-settings-cursor", "", None, false));
    }
    // A refused field marks its frame, so a consumer or a test finds the field
    // the refusal names without the error's text (design D11).
    if error.is_some() {
        attrs.push(Attribute::new("data-field-invalid", "", None, false));
    }
    // A secret field shows its typed text while the consumer's shown fact says
    // so (change `unify-service-setup-lifecycle`, design D6): the input's type
    // and its face both follow the one fact, so a shown field paints its text.
    let shown = secret_reveal.as_ref().is_some_and(|reveal| reveal.shown);
    let masked = secret && !shown;
    let mut input_style = field_input_style().to_owned();
    if secret {
        // The input is one item of the secret field's row, so the control takes
        // the row's trailing edge.
        input_style.push_str(field_secret_row_input_style());
    }
    if masked {
        input_style.push_str(field_secret_input_style());
    }
    if error.is_some() {
        input_style.push_str(field_invalid_input_style());
    }
    let holds_text = !value.is_empty();
    // A Settings field's placeholder names its label, as the field painted
    // before FIELD BASE owned it; a look with no label paints what it is given.
    let placeholder = placeholder.or_else(|| label.clone()).unwrap_or_default();
    // The hint (user request 2026-11-29): Blitz paints no `placeholder`
    // attribute (`blitz-dom` 0.3.0-beta.6 paints only the input's editor text),
    // so the field paints the hint itself, over the input's text box, while the
    // field holds no text. The look decides whether it paints one.
    let hint = if holds_text {
        String::new()
    } else {
        placeholder.clone()
    };

    // The show/hide control, where the consumer names one: it stands beside the
    // input, so a secret field's row holds both.
    let reveal_control = match secret_reveal {
        Some(secret_reveal) => paint_reveal(secret_reveal, &aria_label),
        None => rsx! {},
    };
    // The input, and the row a secret field paints it in.
    let input = rsx! {
        input {
            "type": if masked { "password" } else { "text" },
            "data-field-secret": if secret { "true" } else { "false" },
            "data-field-input": "",
            "aria-required": if required { "true" } else { "false" },
            "aria-invalid": if error.is_some() { "true" } else { "false" },
            style: "{input_style}",
            placeholder: placeholder,
            "aria-label": "{aria_label}",
            value: "{value}",
            onmounted: move |event: Event<MountedData>| {
                mounted.set(Some(event.clone()));
                reveal.set(Some(event.clone()));
                if let Some(on_mounted) = on_mounted {
                    on_mounted.call(event);
                }
            },
            onfocus: move |_| {
                if let Some(on_focus) = on_focus {
                    on_focus.call(());
                }
            },
            onblur: move |_| {
                if let Some(on_blur) = on_blur {
                    on_blur.call(());
                }
            },
            oninput: move |event: FormEvent| on_input.call(event.value()),
            onkeydown: move |event: KeyboardEvent| {
                if take_key(&event.data, on_commit, on_cancel) {
                    event.stop_propagation();
                }
            },
            ..input_attrs,
        }
    };
    let input = if secret {
        rsx! {
            div {
                style: field_secret_row_style(),
                {input}
                {reveal_control}
            }
        }
    } else {
        input
    };

    rsx! {
        label {
            style: field_frame_style(),
            ..attrs,
            // The label and its required mark are one flex item, so the mark
            // paints beside the label text and not as a row of its own.
            if label.is_some() || required {
                span {
                    if let Some(label) = label.as_ref() {
                        "{label}"
                    }
                    if required {
                        span {
                            "data-field-required": "",
                            "aria-hidden": "true",
                            style: field_required_style(),
                            " *"
                        }
                    }
                }
            }
            {input}
            if !hint.is_empty() {
                span {
                    "data-field-placeholder": "",
                    "aria-hidden": "true",
                    style: field_placeholder_style(),
                    "{hint}"
                }
            }
            if holds_text {
                if let Some(clear) = clear {
                    { paint_clear(clear, on_input, on_cleared) }
                }
            }
            if let Some(error) = error.as_ref() {
                span {
                    "data-field-error": "",
                    style: field_error_style(),
                    "{error}"
                }
            }
        }
    }
}
