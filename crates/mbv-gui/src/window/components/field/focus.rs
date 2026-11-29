//! The field's focus-while-open (`gui-component-architecture` design D1): the
//! one copy of the mounted-field focus effect the window's text fields share. A
//! field that takes the keyboard while a fact holds — the list's `/` filter, the
//! Search field, a menu popover's filter row — names that fact as its `open`
//! prop, attaches the returned handle to its input's `onmounted`, and the effect
//! reads the fact and writes no signal: the DOM focus is the write. A field with
//! no such fact (`open` is `None`) leaves the DOM focus alone, so the platform's
//! own focus and a form's first-field focus stand.

use dioxus_native::prelude::*;

/// The mounted input's focus signal, handed to the input's `onmounted`. The
/// effect reads the `open` fact (through `use_reactive`, because the prop is a
/// plain value rather than a signal) and the mount signal, so it runs when the
/// node mounts after the fact already held and when the fact changes after the
/// mount.
pub(super) fn use_focus_open(open: Option<bool>) -> Signal<Option<Event<MountedData>>> {
    let mounted: Signal<Option<Event<MountedData>>> = use_signal(|| None);
    use_effect(use_reactive(&(open,), move |(open,)| {
        let Some(open) = open else {
            return;
        };
        let mounted = mounted.cloned();
        spawn(async move {
            if let Some(event) = mounted {
                let _ = event.set_focus(open).await;
            }
        });
    }));
    mounted
}
