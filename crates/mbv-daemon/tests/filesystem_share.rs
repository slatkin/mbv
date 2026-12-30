//! Public-API tests for the Owner's share registry: which role holds one, what
//! it is filled with at start, what it may serve, how its listener answers, what
//! its applied folder list ends, and what its lines log (change
//! `add-filesystem-service` rows 5.1 to 5.5, design D7).
//!
//! The inline `mod filesystem_share` makes the child files resolve against
//! `tests/filesystem_share/` (no `mod.rs`).

mod filesystem_share {
    mod apply;
    mod listener;
    mod registry;
    mod scratch;
    mod share;
}
