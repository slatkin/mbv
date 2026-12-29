//! Public-API tests for the crate's disk-read contract.
//!
//! The inline `mod filesystem` makes the child files resolve against
//! `tests/filesystem/` (one binary per crate; no `mod.rs`).

mod filesystem {
    mod audio;
    mod cover;
    mod fixtures;
    mod folder;
    mod machine;
    mod music;
    mod play;
    mod scratch;
    mod track;
}
