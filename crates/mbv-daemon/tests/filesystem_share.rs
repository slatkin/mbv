//! Public-API tests for the Owner's share registry: which role holds one, what
//! it is filled with at start, and what it may serve (change
//! `add-filesystem-service` rows 5.1 and 5.2, design D7).
//!
//! The inline `mod filesystem_share` makes the child files resolve against
//! `tests/filesystem_share/` (no `mod.rs`).

mod filesystem_share {
    mod registry;
    mod scratch;
    mod share;
}
