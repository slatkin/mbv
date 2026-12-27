//! Text helpers for search matching and feed sanitizing.
//!
//! `fuzzy_match` holds the one acceptance rule over `SkimMatcherV2` scoring, `html`
//! decodes entities, and `text_safety` predicates control characters and strips
//! emoji (mbv paints no emoji — 2026-11-29 user rule). Keybinding
//! parsing lives in `mbv-keybinds` and painting in `mbv-render`, not here.

pub mod fuzzy_match;
pub mod html;
pub mod text_safety;

/// `text` with its first character uppercased and the remainder preserved.
/// Empty input stays empty.
#[must_use]
pub fn capitalize_first(text: &str) -> String {
    let mut chars = text.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    let mut out = String::with_capacity(text.len());
    for ch in first.to_uppercase() {
        out.push(ch);
    }
    out.push_str(chars.as_str());
    out
}
