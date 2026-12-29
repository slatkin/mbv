//! Public-API tests for the Owner's share registry: which role holds one, what
//! it is filled with at start, what it may serve, and how its listener answers
//! (change `add-filesystem-service` rows 5.1 to 5.3, design D7).
//!
//! The inline `mod filesystem_share` makes the child files resolve against
//! `tests/filesystem_share/` (no `mod.rs`).

mod filesystem_share {
    mod listener;
    mod registry;
    mod scratch;
    mod share;
}
