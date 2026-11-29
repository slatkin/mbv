//! The Library panel's window-content logic (`replace-tauri-with-blitz`, the
//! port of `lib/library/`): the interaction state, the section readers, and the
//! key routing. One Rust module per TypeScript module (D15). The lists' scroll
//! and row painting live at LIST BASE (`crate::window::components::list`).

pub mod keys;
pub mod list;
pub mod reset;
pub mod search;
pub mod state;

/// The Library row-title weight, in CSS font-weight units: one value for
/// every Library row title, tree and flat, painted and measured.
pub const LIBRARY_ROW_TITLE_WEIGHT: f32 = 500.0;
