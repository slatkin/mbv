//! The Blitz window half (D3 of `replace-tauri-with-blitz`): the window
//! channel (D4), the launch copy (D5), and the window's own modules as the
//! port lands them. One Rust module per the former client component or TypeScript
//! module of the former `ui/src` tree (D15).

pub mod activate;
pub mod app;
pub mod arrangement;
pub mod brand_icons;
pub mod cells;
pub mod channel;
pub mod clock;
pub mod components;
pub mod icons;
pub mod input;
pub mod launch;
pub mod layout;
pub mod library;
pub mod list_states;
pub mod menu_anchor;
pub mod natural_size;
pub mod net;
pub mod panel;
pub mod pin;
pub mod playhead;
pub mod pointer_target;
pub mod resize;
pub mod screen_gate;
pub mod sections;
pub mod service_mark;
pub mod settings;
pub mod status;
pub mod swatch;
#[cfg(test)]
pub(crate) mod test_fixture;
pub mod theme;
pub mod time;
pub mod tokens;
pub mod tooltip;
pub mod truncate;
pub mod video_route;
mod wayland;
