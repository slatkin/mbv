//! The Library panel's window-content logic (`replace-tauri-with-blitz`, the
//! port of `lib/library/`): the interaction state, the section readers, and the
//! key routing. One Rust module per TypeScript module (D15). The lists' scroll
//! and row painting live at LIST BASE (`crate::window::components::list`).

pub mod keys;
pub mod list;
pub mod reset;
pub mod search;
pub mod state;

/// The Library row-title weight, in CSS font-weight units: what every Library
/// row title hands `title_role`, which reads it as the type scale's
/// `BodyMedium` role (D1 of `gui-ui-refresh`). The scale's own size, weight, and
/// face live in `assets/app.css`, so this names the role a row title takes, not
/// the type it paints.
pub const LIBRARY_ROW_TITLE_WEIGHT: f32 = 500.0;
