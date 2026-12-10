//! Configurable keyboard bindings: the declared action registry, the chord
//! grammar, and load-time compilation/validation of the `[keys]` config.
//!
//! The submodules each own one reason to change: `registry` declares every
//! configurable action, `chord` parses and renders chord strings, and
//! `config` compiles raw file entries into validated `Keybinds`.

mod chord;
mod config;
mod registry;

#[doc(inline)]
pub use chord::{Chord, ChordParseError, Key, KeyMods};
#[doc(inline)]
pub use config::{Keybinds, KeybindsError, RawKeybinds, RawSection, SectionBindings, load};
#[doc(inline)]
pub use registry::{
    ActionScope, KEY_SECTIONS, KEYBIND_ACTIONS, KeyGate, KeySection, KeybindAction,
    RESERVED_CHORDS, UNBOUND_BY_DEFAULT, action_by_id,
};

#[cfg(test)]
mod tests;
