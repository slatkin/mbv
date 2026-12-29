//! Desktop surfaces for a Local process: MPRIS D-Bus server, system tray, the
//! launches a Local process starts, and the desktop portal folder picker.
//!
//! The `mpris` media-player endpoint serves the local Owner process, which runs
//! `mpris::start_publisher` twice: it holds `org.mpris.MediaPlayer2.mbv` for its own
//! playback for its lifetime, and `org.mpris.MediaPlayer2.mbv.remote` for the Player
//! owner it follows. No Client publishes MPRIS. The `tray` status icon lives here for
//! the local Owner process and its Clients. The headless `mbvd` server daemon never has
//! either: desktop features belong to Local processes, which show the tray while
//! Stay-alive is enabled or the `Show systray icon` preference is on.

pub mod bluez;
pub mod launch;
pub mod mpris;
pub mod portal;
pub mod tray;
