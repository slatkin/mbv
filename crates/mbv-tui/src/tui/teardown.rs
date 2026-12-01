//! The shell's exit teardown (design D3 of `split-tui-gui-clients`): the part
//! of the run-loop teardown that names the shell `Model` lives here. The
//! teardown every Client shares over `App` — and the terminal-restoring `App`
//! half — stays in `dispatch`.

use mbv_client_core::dispatch::run_loop::teardown::save_launch_state;
use std::time::Duration;

use super::Model;

impl Model {
    /// Finish an orderly TUI teardown after taking the selected destination's
    /// bounded launch snapshot. The App remains the persistence authority;
    /// this shell query is the only reverse read from the mounted owner.
    pub(in crate::tui) fn teardown(&mut self, quit_timeout: Duration) {
        save_launch_state(&self.launch_state_snapshot());
        self.app.teardown(quit_timeout);
    }
}
