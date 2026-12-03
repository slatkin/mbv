//! The form focus helper (the port of `lib/settings/focus.ts`'s
//! `focusOnMount` action): hand the keyboard to a form's first text field when
//! the form mounts, so a user who picked the action by key types without
//! reaching for the pointer (the spec's *keyboard reachability*).
//!
//! The former client action focuses the first `input` descendant of the node it
//! mounts on, and on an input the input itself. Blitz exposes no descendant
//! query from a mount handle, so the Rust call sites attach this helper to
//! the mounted element that takes the keyboard — the input itself, or the
//! form's first field's input — and the helper focuses that element.
//!
//! Only a form that mounts when it opens uses this: the feed add/edit form,
//! whose field exists exactly while the form does. A setup well is always
//! visible (the Sources pane's visible fields), so its fields mount with the
//! section and hold no keyboard then. What puts the keyboard in one is the act
//! that asks for it — the content cursor's field entry, run by its press or by
//! Enter, arms the hold (`SettingsState::ask_settings_field`) and the asked
//! field takes the DOM focus through its `open` fact — or a click into the
//! form, whose `focusin` arms the hold. Esc in a field drops the hold and
//! gives the keyboard back, so an always-visible well never swallows the
//! screen's keys (PR 1091 review, 2026-12-03).
//!
//! The mount also arms the router's text-field hold (`state.ts`'s
//! `focusSettingsField`): Blitz's `set_focus` writes the document's focus
//! directly and emits no `focusin`, so the form host's `onfocusin` never runs
//! for the mount's own focus, and without the arm the hold stays `None` while
//! the keyboard hands the letters to the core instead of the field. The host's
//! `onfocusin` then re-arms the hold on every later field-to-field move.

use dioxus_native::prelude::*;

use crate::window::settings::state::{SettingsForm, SettingsState};

/// Focus the mounted field and arm the form's keyboard hold (`focus.ts`'s
/// `focusOnMount`): the `onmounted` handler of a form field that exists only
/// while its form does — the feed form's — calls it, and a setup well never
/// does, because its fields mount with the section. The hold is armed here,
/// before the focus lands, so the key router already types into the field when
/// the first key arrives.
pub fn focus_on_mount(event: Event<MountedData>, settings: &SettingsState, form: SettingsForm) {
    settings.focus_settings_field(form);
    spawn(async move {
        let _ = event.set_focus(true).await;
    });
}
