//! The field's commit and cancel keys (`gui-component-architecture` design D1):
//! a bare Enter commits the draft and a bare Esc cancels it, where the consumer
//! names the act. The field takes the key before it reaches the window's key
//! router and stops it there, so an act has one owner; a field with no commit or
//! cancel callback takes neither key, and both stay the router's.

use dioxus_native::prelude::*;

/// Whether the key is the field's: a bare Enter runs `commit`, a bare Esc runs
/// `cancel`, and any other key — a modified one included — runs nothing. A
/// handled key is the caller's to stop.
pub(super) fn take_key(
    key: &KeyboardData,
    commit: Option<Callback<()>>,
    cancel: Option<Callback<()>>,
) -> bool {
    if !key.modifiers().is_empty() {
        return false;
    }
    let act = match key.key().to_string().as_str() {
        "Enter" => commit,
        "Escape" => cancel,
        _ => return false,
    };
    let Some(act) = act else {
        return false;
    };
    act.call(());
    true
}
