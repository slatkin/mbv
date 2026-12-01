//! The pinned window (`add-gui-pin-window`): the GUI window docked by its
//! in-process panel host. This module holds the seam the pin logic calls, and
//! `pinwin_host` adapts pinwin's `embed` host to that seam.

pub mod edge_handle;
pub mod host;
pub mod panel_settings;
pub mod pinwin_host;
pub mod request;
pub mod size_effect;
pub mod start;
pub mod state;
pub mod visibility;

#[cfg(test)]
mod tests;
