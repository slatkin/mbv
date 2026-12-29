//! Public-API tests for the crate's disk-read contract.
//!
//! The inline `mod filesystem` makes the child files resolve against
//! `tests/filesystem/` (one binary per crate; no `mod.rs`).

mod filesystem {
    mod audio;
    mod folder;
    mod machine;
    mod scratch;
}
