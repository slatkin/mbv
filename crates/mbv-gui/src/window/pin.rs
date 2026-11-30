//! The pinned window (`add-gui-pin-window`): the GUI window docked by its
//! in-process panel host. This module holds the seam the pin logic calls. The
//! pinwin adapter that implements `PanelHost` lands in task group 9.

pub mod edge_handle;
pub mod host;
pub mod panel_settings;
pub mod request;
pub mod size_effect;
pub mod start;
pub mod state;

#[cfg(test)]
mod tests;
