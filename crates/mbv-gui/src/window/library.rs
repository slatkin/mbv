//! The Library panel's window-content logic (`replace-tauri-with-blitz`, the
//! port of `lib/library/`): the interaction state, the section readers, the
//! scroll stores, and the key routing. One Rust module per TypeScript module
//! (D15).

pub mod favourites;
pub mod keys;
pub mod list;
pub mod parts;
pub mod reset;
pub mod row_memo;
pub mod scroll;
pub mod search;
pub mod state;
pub mod status;

/// The Library row-title weight, in CSS font-weight units: one value for
/// every Library row title, tree and flat, painted and measured.
pub const LIBRARY_ROW_TITLE_WEIGHT: f32 = 500.0;
