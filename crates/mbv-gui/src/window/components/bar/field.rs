//! The bar's field slot (the Library list's `/` filter, user request
//! 2026-12-11) and its collapse (user request 2026-12-13): FIELD BASE's field
//! as band data while the line holds it, and a Search icon whose press drops
//! the field down under itself when the line cannot.
//!
//! The slot measures the box the band gives it, through the same `onresize`
//! write every measured box carries: the box is the flex middle the band's
//! title slot takes, so its width is the room the field actually has. Below
//! the usable width the field gives way to the icon, so the heading keeps its
//! mark and name where the field once painted over them. The icon's press
//! asks the field to take the keyboard — the same write the field's own focus
//! fires — and the open fact the consumer already holds paints the field in a
//! card under the icon, over the rows; the consumer's blur, Esc, and
//! activation writes close it again. The filter text stays applied through the
//! collapse both ways.
//!
//! The measured width is presentation state of this slot, so the bar that
//! mounts it holds neither, as the tab strip's measured width is the strip's
//! (`bar/tabs.rs`).

use dioxus_native::prelude::*;

use crate::window::components::control::glyph::ControlGlyph;
use crate::window::components::control::icon_button::{IconButton, IconButtonLook, IconButtonTone};
use crate::window::components::field::input::Field;
use crate::window::components::field::look::FieldLook;
use crate::window::layout::width_resize;

#[cfg(test)]
mod tests;

/// The painted width below which the inline field gives way to the icon
/// (user request 2026-12-13): a narrower field cannot be read or typed in.
const INLINE_MIN_WIDTH_PX: f32 = 140.0;

/// The dropdown field's width, in CSS pixels: the top bar's expanded Search
/// field is 220 px, and the collapsed control sits over the rows with the
/// whole panel free beside it.
const DROPDOWN_WIDTH_PX: f32 = 240.0;

/// The slot's own box: the flex middle the band's title slot hands it, and the
/// dropdown's positioning context. The width is definite in both forms, so the
/// measured fact the collapse reads does not move when the form swaps.
const SLOT_STYLE: &str =
    "position: relative; flex: 1 1 0; min-width: 0; display: flex; align-items: center;";

/// The dropdown card's box: under the icon, over the rows, above the Queue
/// stage's top layer and below the toast stack, as the Search results' card
/// stacks (`library_search_control.rs`).
const DROPDOWN_STYLE: &str = "position: absolute; left: 0; top: calc(100% + 4px); z-index: 35;";

/// Whether the inline field gives way to the icon at `width`. An unmeasured
/// line (zero) paints the field: the first resolve that lays the box out
/// queues its `onresize`, and the write lands before the frame paints.
fn filter_collapses(width: f32) -> bool {
    width > 0.0 && width < INLINE_MIN_WIDTH_PX
}

/// A field a band paints inline: FIELD BASE's look over the consumer's text,
/// its open fact, and its writes. The Library list's `/` filter is the one
/// field a band carries, on the heading line beside the list's title (user
/// request 2026-12-11); a field's own look, hooks, and keys stay its own, and
/// the band only places it.
#[derive(Debug, Clone, PartialEq)]
pub struct BarField {
    /// The field's look.
    pub look: FieldLook,
    /// The field's text.
    pub value: String,
    /// The field's accessible name.
    pub label: String,
    /// The hint an empty field paints.
    pub placeholder: Option<String>,
    /// Whether the field holds the keyboard. While the line holds the field
    /// this is the focus-while-open fact; while the line holds the icon it
    /// paints the field in the dropdown under the icon.
    pub open: bool,
    /// The clear control's accessible name, where the field paints one.
    pub clear: Option<String>,
    /// The field's own attributes: its hooks.
    pub attrs: Vec<Attribute>,
    /// The input's own attributes: its hooks.
    pub input_attrs: Vec<Attribute>,
    /// A keystroke: the field's new text.
    pub on_input: Callback<String>,
    /// The field took the keyboard. The collapsed icon's press lands here too:
    /// the press asks the field to take the keyboard, and the open fact this
    /// write arms paints the field in the dropdown.
    pub on_focus: Callback<()>,
    /// The keyboard left the field, or Enter was pressed.
    pub on_commit: Callback<()>,
    /// Esc was pressed while the field held the keyboard.
    pub on_cancel: Callback<()>,
}

impl BarField {
    pub(super) fn paint(self) -> Element {
        rsx! { BarFieldSlot { field: self } }
    }

    /// FIELD BASE's field with this data's look, text, open fact, and writes.
    /// The inline form and the collapsed dropdown's field paint the same one.
    fn field(&self) -> Element {
        let commit = self.on_commit;
        rsx! {
            Field {
                value: self.value.clone(),
                look: self.look,
                aria_label: self.label.clone(),
                placeholder: self.placeholder.clone(),
                open: Some(self.open),
                clear: self.clear.clone(),
                on_input: self.on_input,
                on_focus: self.on_focus,
                on_blur: Some(commit),
                on_commit: Some(commit),
                on_cancel: Some(self.on_cancel),
                attrs: self.attrs.clone(),
                input_attrs: self.input_attrs.clone(),
            }
        }
    }
}

/// The slot: the field while the line holds it, the icon and its dropdown
/// field while it does not. The measured width is this instance's
/// presentation state.
#[component]
fn BarFieldSlot(field: BarField) -> Element {
    let width = use_signal(|| 0.0_f32);
    let collapsed = filter_collapses(width.cloned());
    let dropdown = collapsed && field.open;
    let label = field.label.clone();
    let tone = if field.value.is_empty() {
        IconButtonTone::Look
    } else {
        IconButtonTone::Selected
    };
    let open_press = field.on_focus;
    rsx! {
        div {
            style: "{SLOT_STYLE}",
            onresize: width_resize(width),
            if collapsed {
                IconButton {
                    glyph: ControlGlyph::Search,
                    label,
                    // The collapsed form is an icon-only control, so its short
                    // action label is its tooltip (design D5 of `gui-tooltips`).
                    tooltip: "Filter".to_owned(),
                    look: IconButtonLook::Header,
                    tone,
                    disabled: false,
                    spin: false,
                    onpress: Some(open_press),
                    attrs: vec![Attribute::new("data-library-filter-icon", "", None, false)],
                }
            } else {
                { field.field() }
            }
            if dropdown {
                div {
                    style: "{DROPDOWN_STYLE} width: {DROPDOWN_WIDTH_PX}px;",
                    "data-library-filter-dropdown": "",
                    { field.field() }
                }
            }
        }
    }
}
