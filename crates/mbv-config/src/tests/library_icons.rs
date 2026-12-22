//! `[library_icons]` config save (change `add-miniview-navigation-rail`, design
//! D6).
//!
//! The table has no `ConfigSection` save: only `App::set_library_icon`'s write
//! touches it, and that write merges one key into the table on disk, so a
//! settings save from a stale snapshot cannot rewrite it and one window's
//! choice cannot erase another's (PR 1164 review). The per-key write needs the
//! `cfg(test)`-only temp config directory and `save_library_icon_at`, so these
//! tests live here, as the `[keys]` section save's do.

#[cfg(test)]
use crate::{TestStateDirGuard, config_path, save_library_icon_at};

/// Contract (design D6): an icon key this build does not know is kept as text,
/// so it stays saved and reads as the automatic icon downstream.
#[test]
fn an_unknown_icon_key_stays_saved() {
    let _guard = TestStateDirGuard::new();

    save_library_icon_at("emby:1234", Some("not-a-known-icon"), &config_path()).unwrap();

    let saved = std::fs::read_to_string(config_path()).unwrap();
    assert!(
        saved.contains("\"emby:1234\" = \"not-a-known-icon\""),
        "an unknown icon key stays saved:\n{saved}"
    );
}
