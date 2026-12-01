//! The Open token: the one-shot swap token an Owner Open launch sets for the
//! window it starts. The Client claims it once at start-up and presents it in
//! its Owner Hello, so the Owner can complete the launch.

use std::sync::OnceLock;

use mbv_ctrl::SWAP_TOKEN_ENV;

/// The swap token this launch was started with, claimed once at startup.
/// `None` for every launch the user started.
static SWAP_TOKEN: OnceLock<Option<String>> = OnceLock::new();

/// Read `name` from the environment and remove it from this process's
/// environment, so no spawned child inherits it. Called once at start-up, on
/// the main thread before any thread exists.
fn claim_env_once(name: &str) -> Option<String> {
    let value = std::env::var(name).ok();
    // SAFETY: this runs on the main thread before any thread exists, so no
    // other thread can observe the environment mid-update.
    unsafe { std::env::remove_var(name) };
    value
}

/// Read `MBV_SWAP_TOKEN` and remove it from this process's environment.
/// Called once, before any worker or child process spawns, so the token is
/// neither read twice nor inherited by a spawned daemon.
pub fn claim_swap_token() {
    let _ = SWAP_TOKEN.set(claim_env_once(SWAP_TOKEN_ENV));
}

/// The claimed swap token, `None` for every launch the user started.
#[must_use]
pub fn swap_token() -> Option<String> {
    SWAP_TOKEN.get().cloned().flatten()
}
