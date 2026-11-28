//! The list's `/` filter field (`replace-tauri-with-blitz` task 7.1, the port of
//! `LibraryFilterField`; add-gui-library-panel design D3, step 2, D7;
//! `gui-component-architecture` task 4.8): the panel's open text field, in the
//! one look every Library list paints it, painted by FIELD BASE — the input in
//! the canvas's bordered field, with a clear button while it holds text.
//!
//! This component is the field's consumer: it names the filter look, reads the
//! destination's filter text and its open fact from the Library store, and
//! hands the field the writes. The key router types into the field without
//! checking focus, so the field owns its focus: it takes the keyboard while the
//! filter is open, closes the filter when it loses focus keeping the text as
//! Enter does, and reports the focus and text through its props, because each
//! destination's list holds its own filter text.

use dioxus_native::prelude::*;

use crate::window::components::field::input::Field;
use crate::window::components::field::look::FieldLook;
use crate::window::library::state::LibraryState;

/// The props of the filter field (the `LibraryFilterField` props, in order).
#[derive(Props, Debug, Clone, PartialEq)]
pub struct LibraryFilterFieldProps {
    /// The field's current text: the destination's own filter text.
    pub value: String,
    /// The placeholder, naming what the list holds.
    pub placeholder: String,
    /// The input's accessible name.
    pub aria_label: String,
    /// A text change: the destination's set narrows its rows and follows the
    /// cursor.
    pub on_input: Callback<String>,
    /// The close that keeps the text: the blur's accept, as Enter's.
    pub on_accept: Callback<()>,
}

/// The filter field, over FIELD BASE.
#[component]
pub fn LibraryFilterField(props: LibraryFilterFieldProps) -> Element {
    let library = consume_context::<LibraryState>();
    let open = library.ui.cloned().filter_open;

    let focus_library = library.clone();
    let on_accept = props.on_accept;

    rsx! {
        Field {
            value: props.value.clone(),
            look: FieldLook::Filter,
            aria_label: props.aria_label.clone(),
            placeholder: Some(props.placeholder.clone()),
            open: Some(open),
            clear: Some("Clear filter".to_owned()),
            on_input: props.on_input,
            on_focus: move |()| focus_library.open_library_filter(),
            on_blur: move |()| on_accept.call(()),
            attrs: vec![Attribute::new("data-hover-frame", "", None, false)],
            input_attrs: vec![Attribute::new("data-library-filter", "", None, false)],
        }
    }
}
