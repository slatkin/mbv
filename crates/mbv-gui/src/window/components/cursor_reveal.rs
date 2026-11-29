//! The Settings cursor reveal (`replace-tauri-with-blitz` task 8.3, the port
//! of the `scrollIntoView` effects of `SettingsScreen` and
//! `SettingsSidebar`; add-gui-settings-screen design D15's scroll
//! rule): the row that paints `data-settings-cursor` already knows it is the
//! cursor, so each such row calls this once per render with its own `cursor`
//! fact, attaches the returned handle with `onmounted`, and the effect keeps
//! the row in view while the keyboard walks the pane.
//!
//! the former client effects queried the pane for its cursor row; Blitz exposes no
//! descendant query, so the mounted row reveals itself. The effect reads the
//! cursor fact and the mounted handle, and writes no signal it reads: a row
//! reveals itself on mount and whenever the cursor lands on it.

use dioxus_native::prelude::*;

/// Hand one cursor-painting row its mounted handle and keep it in view: the
/// `use_effect` scrolls the row to `block: 'nearest', inline: 'nearest'`
/// whenever the cursor lands on it, as the former client
/// `row.scrollIntoView({ block: 'nearest' })` did.
#[must_use]
pub fn cursor_reveal(cursor: bool) -> Signal<Option<Event<MountedData>>> {
    let mounted: Signal<Option<Event<MountedData>>> = use_signal(|| None);
    use_effect(use_reactive(&(cursor,), move |(cursor,)| {
        if !cursor {
            return;
        }
        let mounted = mounted.cloned();
        spawn(async move {
            let Some(event) = mounted else {
                return;
            };
            let _ = event
                .scroll_to_with_options(ScrollToOptions {
                    behavior: ScrollBehavior::Instant,
                    vertical: ScrollLogicalPosition::Nearest,
                    horizontal: ScrollLogicalPosition::Nearest,
                })
                .await;
        });
    }));
    mounted
}
