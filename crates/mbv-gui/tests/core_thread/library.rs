//! The Library panel's shared support (add-gui-library-panel rows 3.1, 3.4):
//! the stubs and the command sender the destination's tests read. The Emby
//! answers come from the in-memory mock transport, so no request leaves the
//! process, and no live Owner, Service, or window runs (design D13).
//!
//! The child module `destination` holds the destination's own contracts (the
//! focus handoff). The child file resolves under `tests/core_thread/library/`
//! (one binary per crate; no `mod.rs`).

use std::sync::mpsc::Receiver;

use mbv_client_core::{ClientTickHost, stub_app_with_queue_and_cmd_rx};
use mbv_ctrl::CtrlCmd;
use mbv_gui::bridge::library::GuiLibraryCommand;
use mbv_gui::core_thread::CoreInput;
use mbv_gui::gui_core::test_support::GuiStateSeams;
use mbv_net::mock_http::MockHttp;

use crate::{TestCore, test_core_with, test_emby_client};

mod destination;
mod music_frames;

/// A core thread over an App with an empty queue and a player whose command
/// channel records what an action sends, with the grouped Music library seeded
/// after the core exists: the launch Home load sees no Service, so it starts
/// no Emby request the test would have to script (design D13).
fn music_core(http: &MockHttp) -> (TestCore, Receiver<CtrlCmd>) {
    let (app, cmd_rx) = stub_app_with_queue_and_cmd_rx(0);
    let mut test = test_core_with(app);
    let core = test.core.app_mut();
    core.seed_gui_music_library_for_test(test_emby_client(http));
    // The selection the restore would otherwise apply: a pinned set makes the
    // restore's own application skip this destination, so the mock answers
    // serve the test's commands alone.
    core.seed_gui_library_groups_for_test(0, "grp-hiphop");
    // Both groups' album lists are loaded, so a selection change covers only
    // groups that need no fetch and the mock's scripted answers belong to the
    // test's own commands.
    core.seed_gui_music_albums_for_test(0, "grp-hiphop", &[]);
    core.seed_gui_music_albums_for_test(0, "grp-soul", &[]);
    (test, cmd_rx)
}

/// Send one Library command, as the `library` command's bridge translation
/// hands it to the core, and run one step.
fn send_library(test: &mut TestCore, command: GuiLibraryCommand) {
    test.tx.send(CoreInput::Library(command.into())).unwrap();
    assert!(test.core.step());
}
