//! The Playlists screen's frame vocabulary: the rename draft's row key, which
//! the window's draft state, the neutral tree frame, and the screen's resolver
//! share, so the encoding has one owner. The screen's list frame is the neutral
//! [`GuiListFrame`](super::list::GuiListFrame) the core mints from the screen's
//! projection; no per-screen frame type lives here.

pub use crate::gui_core::rename_field_key;
