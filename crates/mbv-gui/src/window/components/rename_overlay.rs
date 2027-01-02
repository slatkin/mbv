//! The window-modal Filesystem rename dialog (change
//! `filesystem-item-rename-delete`, task 3.2, design D5): the heading, the
//! name field with its read-only extension suffix, and the Rename and Cancel
//! choices, painted window-modal over every panel in POPUP BASE's modal scrim
//! and DIALOG's confirm card tokens.
//!
//! The core holds the target; the dialog paints what the frame carries and
//! answers through `CoreLink`'s commit and cancel intents, named by the
//! frame's `request_id` so a stale answer from a closed dialog drops against
//! a later one. The draft text is the window's own: a local signal the field
//! writes and the commit reads, reset when a fresh `request_id` arrives.
//!
//! A press on the scrim cancels the dialog; a press inside the card does not:
//! the card stops its own `onpointerdown`, as POPUP BASE's `inside_press`
//! does, so a press in the field never reaches the window root's outside
//! press, which would close the dialog. Blitz moves the input's focus to a
//! pressed button, so the Rename button puts the focus back into the field —
//! a refused commit keeps the dialog open and the user typing.

use dioxus_native::prelude::*;

use crate::window::channel::CoreLink;
use crate::window::components::field::input::Field;
use crate::window::components::field::look::FieldLook;
use crate::window::components::popup::PopupPlacement;
use crate::window::components::popup::dialog::body::DialogLineTone;
use crate::window::components::popup::dialog::button::BUTTON_STYLE;
use crate::window::components::popup::dialog::button::DialogButtonTone;
use crate::window::components::popup::dialog::{ACTIONS_STYLE, CARD_STYLE, DialogLook};
use crate::window::components::popup::look::PopupLook;
use crate::window::components::popup::style::card_style;

/// The dialog's props: the facts the frame's `RenameFilesystem` overlay
/// carries.
#[derive(Props, Clone, PartialEq)]
pub struct RenameOverlayProps {
    /// The request id the commit and cancel answers name, so a stale answer
    /// from a closed dialog drops against a later one.
    pub request_id: u64,
    /// The heading line: "Rename file" or "Rename folder".
    pub heading: String,
    /// The name the field opens with: the stem for a file, the full name for
    /// a folder.
    pub initial_name: String,
    /// The read-only extension suffix a file keeps (`.flac`), `None` for a
    /// folder.
    pub extension: Option<String>,
}

impl std::fmt::Debug for RenameOverlayProps {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RenameOverlayProps")
            .field("request_id", &self.request_id)
            .field("heading", &self.heading)
            .field("initial_name", &self.initial_name)
            .field("extension", &self.extension)
            .finish()
    }
}

/// The field row's inline style: the field and its extension suffix in one
/// row, the suffix at the field's trailing edge.
const FIELD_ROW_STYLE: &str = "display: flex; align-items: center; gap: 6px; ";

/// The extension suffix's inline style: the read-only text beside the field,
/// in the dialog's secondary ink and line size.
const EXTENSION_STYLE: &str = concat!(
    "color: var(--dialog-line-secondary-ink); ",
    "font-size: var(--dialog-line-font-size); ",
    "flex: none; ",
);

/// The dialog (task 3.2): its heading, its name field with the extension
/// suffix, and its choices in DIALOG's confirm look. The core raised it; the
/// dialog paints, a press or key answers through the core link, and the core
/// resolves the answer.
#[component]
pub fn RenameOverlay(props: RenameOverlayProps) -> Element {
    let RenameOverlayProps {
        request_id,
        heading,
        initial_name,
        extension,
    } = props;
    let link = try_consume_context::<CoreLink>();

    // The draft: the field's text, reset when a fresh request id arrives (a
    // new dialog opened over an open one), so a stale draft never paints in a
    // fresh dialog. The guard reads the seen id through `peek`, so the effect
    // never re-runs on its own write.
    let mut draft = use_signal(|| initial_name.clone());
    let mut seen_request = use_signal(|| request_id);
    let initial = initial_name.clone();
    use_effect(use_reactive(&(request_id,), move |(request_id,)| {
        if request_id == *seen_request.peek() {
            return;
        }
        seen_request.set(request_id);
        draft.set(initial.clone());
    }));

    // The input's mount event, held so the Rename button puts the focus back
    // into the field after Blitz moved it to the button on the press.
    let mut input_mounted: Signal<Option<Event<MountedData>>> = use_signal(|| None);

    // The commit answer: the draft the field holds, named by the request id.
    let commit_draft = draft;
    let commit_link = link.clone();
    let on_commit = Callback::new(move |()| {
        if let Some(link) = commit_link.as_ref() {
            link.commit_filesystem_rename(request_id, commit_draft.peek().clone());
        }
    });
    // The cancel answer, named by the same request id.
    let cancel_link = link.clone();
    let on_cancel = Callback::new(move |()| {
        if let Some(link) = cancel_link.as_ref() {
            link.cancel_filesystem_rename(request_id);
        }
    });

    let style = card_style(&PopupPlacement::default());
    rsx! {
        // The scrim: a press on it cancels the dialog and stops, so the window
        // root's outside press never also fires for the same press.
        div {
            style: "{style}",
            "data-popup": PopupLook::Modal.name(),
            "data-dialog": DialogLook::Confirm.name(),
            "role": "dialog",
            "aria-modal": "true",
            "aria-label": "{heading}",
            "data-rename-overlay": "",
            onpointerdown: move |event: PointerEvent| {
                if !matches!(
                    event.data.trigger_button(),
                    Some(dioxus_html::input_data::MouseButton::Primary)
                ) {
                    return;
                }
                event.stop_propagation();
                on_cancel.call(());
            },
            // The card: a press inside it stops here, so a press in the field
            // never reaches the window root as an outside press.
            div {
                "data-dialog-card": "",
                style: "{CARD_STYLE}",
                onpointerdown: move |event: PointerEvent| {
                    event.stop_propagation();
                },
                // The heading line.
                p {
                    "data-dialog-line": DialogLineTone::Heading.name(),
                    "{heading}"
                }
                // The field row: the name field and its read-only extension
                // suffix.
                div {
                    style: FIELD_ROW_STYLE,
                    Field {
                        value: draft.read().clone(),
                        look: FieldLook::Settings,
                        aria_label: "New name",
                        open: Some(true),
                        on_input: move |value: String| draft.set(value),
                        on_commit: on_commit,
                        on_cancel: on_cancel,
                        on_mounted: move |event: Event<MountedData>| {
                            input_mounted.set(Some(event));
                        },
                    }
                    if let Some(extension) = extension.as_ref() {
                        span {
                            "data-rename-extension": "",
                            style: EXTENSION_STYLE,
                            "{extension}"
                        }
                    }
                }
                // The button row: Rename affirmative, Cancel cancel.
                div {
                    "data-dialog-actions": "",
                    style: "{ACTIONS_STYLE}",
                    button {
                        "type": "button",
                        "data-dialog-button": "",
                        "data-dialog-tone": DialogButtonTone::Affirmative.name(),
                        "data-rename-commit": "",
                        style: "{BUTTON_STYLE}",
                        onpointerdown: move |event: PointerEvent| {
                            if !matches!(
                                event.data.trigger_button(),
                                Some(dioxus_html::input_data::MouseButton::Primary)
                            ) {
                                return;
                            }
                            event.stop_propagation();
                            on_commit.call(());
                            // Blitz moved the input's focus to the button on
                            // the press; a refused commit keeps the dialog
                            // open, so put the focus back into the field.
                            if let Some(mounted) = input_mounted.peek().cloned() {
                                spawn(async move {
                                    let _ = mounted.set_focus(true).await;
                                });
                            }
                        },
                        span { "data-dialog-label": "", "Rename" }
                    }
                    button {
                        "type": "button",
                        "data-dialog-button": "",
                        "data-dialog-tone": DialogButtonTone::Cancel.name(),
                        "data-rename-cancel": "",
                        style: "{BUTTON_STYLE}",
                        onpointerdown: move |event: PointerEvent| {
                            if !matches!(
                                event.data.trigger_button(),
                                Some(dioxus_html::input_data::MouseButton::Primary)
                            ) {
                                return;
                            }
                            event.stop_propagation();
                            on_cancel.call(());
                        },
                        span { "data-dialog-label": "", "Cancel" }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
