//! The reader's display preferences (design D3, D7 of
//! `add-opds-ebook-reader`): the font size, theme, fit, and zoom the toolbar's
//! controls and the reader's keys move are `[reader]` values, so a change the
//! reader paints is a preference the window stores rather than the state of one
//! book.
//!
//! Both paths — a toolbar press and a key — write the one state the reader
//! paints ([`ReaderKeys`]), so this hook watches that state and hands the four
//! values over whenever they move. The reader's own facts (where it shows,
//! whether the drawer or focus mode is on) are not preferences, and a request it
//! spends is not one either, so neither is reported.

use dioxus_native::prelude::*;
use mbv_config::ReaderSettings;

use super::keys::ReaderKeys;

/// Hands every display preference the reader's controls move to `sink` (design
/// D3): one report per change, and none for a write that leaves the four values
/// as they were.
pub(super) fn use_settings_sink(
    keys: Signal<ReaderKeys>,
    sink: Option<EventHandler<ReaderSettings>>,
) {
    let mut followed = use_signal(|| settings_of(&keys.peek()));
    use_effect(move || {
        let settings = settings_of(&keys.read());
        if *followed.peek() == settings {
            return;
        }
        followed.set(settings);
        if let Some(sink) = sink {
            sink.call(settings);
        }
    });
}

/// The `[reader]` values `keys` holds.
fn settings_of(keys: &ReaderKeys) -> ReaderSettings {
    ReaderSettings {
        epub_font_size_px: keys.font_px,
        epub_theme: keys.theme,
        page_fit_mode: keys.fit,
        page_zoom_percent: keys.zoom_percent,
    }
}
