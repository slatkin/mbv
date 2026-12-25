//! The `mbv-gui` library: the native window Client's core thread (design D3
//! of the archived `add-tauri-gui-client`) and the bridge between the window
//! and the Rust Client core (design D4).

pub mod art;
pub mod attach;
/// The `mbv-book` scheme's vocabulary and the worker thread that answers it
/// (design D6 of `add-opds-ebook-reader`): the book a reader has open, its
/// resources, and its rasterized pages.
pub mod book;
pub mod bridge;
pub mod core_thread;
/// The GUI Client's own core: the `App` it owns, wrapped by composition, with
/// the GUI modules and the GUI routing entry (`crate::gui_core::GuiCore`).
pub mod gui_core;
mod leaves;
mod painted_choices;
pub mod sections;
/// The startup marks the launch logs (`gui.startup.*`), so a slow launch names
/// its phase. The test binary `tests/startup.rs` owns the Service startup step;
/// this module owns only the launch's timing lines.
pub mod startup_marks;

/// Test support for the GUI Client's own tests: the `App` a wrapper parks while
/// it moves the live one into a `GuiCore` for a single call.
pub mod test_support;

/// The window half (D3 of `replace-tauri-with-blitz`): the Dioxus tree, the
/// launch copy, and the window channel. The `blitz` feature and its gate went
/// at the switch (D18).
pub mod window;
