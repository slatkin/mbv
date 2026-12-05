//! The field (`gui-component-architecture` design D1, D2, D10): the frame, the
//! label above the input, the input itself, and the clear control. The look's
//! values come from the field tokens (`assets/app.css`), so this component names
//! no colour, size, or radius.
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

use dioxus_native::prelude::*;

use crate::window::components::cursor_reveal::cursor_reveal;
use crate::window::components::field::clear::paint_clear;
use crate::window::components::field::focus::use_focus_open;
use crate::window::components::field::keys::take_key;
use crate::window::components::field::look::FieldLook;
use crate::window::components::field::style::{
    field_attrs, field_frame_style, field_input_style, field_placeholder_style,
};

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
        open,
        secret,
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
    let holds_text = !value.is_empty();
    // A look that paints no label above the input names the field by its
    // placeholder; the Settings look keeps its label above and paints only the
    // placeholder it is given, such as a saved credential's stand-in.
    let placeholder = if look == FieldLook::Settings {
        placeholder.unwrap_or_default()
    } else {
        placeholder.or_else(|| label.clone()).unwrap_or_default()
    };
    // The hint (user request 2026-11-29): Blitz paints no `placeholder`
    // attribute (`blitz-dom` 0.3.0-beta.6 paints only the input's editor text),
    // so the field paints the hint itself, over the input's text box, while the
    // field holds no text. The look decides whether it paints one.
    let hint = if holds_text {
        String::new()
    } else {
        placeholder.clone()
    };

    rsx! {
        label {
            style: field_frame_style(),
            ..attrs,
            if let Some(label) = label.as_ref() {
                span { "{label}" }
            }
            input {
                "type": if secret { "password" } else { "text" },
                "data-field-input": "",
                style: field_input_style(),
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
        }
    }
}
