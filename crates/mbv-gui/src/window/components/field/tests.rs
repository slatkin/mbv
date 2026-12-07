//! Headless tests of FIELD BASE's commit and cancel keys (`gui-component-architecture`
//! design D1): a bare Enter commits the draft and a bare Esc cancels it where the
//! consumer names the act, and every other key stays the window's key router's.
//! The draft, the clear write, and focus-while-open are the consumer's state and
//! the DOM's, so no test here paints a field, opens a window, or waits. The
//! painted structure of a required and a refused field is `tests/paint.rs`.

use std::cell::Cell;
use std::rc::Rc;

use dioxus_native::prelude::*;
use rstest::rstest;

use super::keys::take_key;

mod paint;
mod secret;

/// A `HasKeyboardData` fixture over the fields `take_key` reads.
struct TestKey {
    key: Key,
    modifiers: Modifiers,
}

impl ModifiersInteraction for TestKey {
    fn modifiers(&self) -> Modifiers {
        self.modifiers
    }
}

impl HasKeyboardData for TestKey {
    fn key(&self) -> Key {
        self.key.clone()
    }

    fn code(&self) -> Code {
        Code::Unidentified
    }

    fn location(&self) -> Location {
        Location::Standard
    }

    fn is_auto_repeating(&self) -> bool {
        false
    }

    fn is_composing(&self) -> bool {
        false
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

/// What one `take_key` run did: whether the field claimed the key, and which
/// consumer act ran.
#[derive(Default)]
struct Run {
    handled: Cell<bool>,
    committed: Cell<bool>,
    cancelled: Cell<bool>,
}

/// Run the field's key decision once inside a mounted scope — `Callback::new`
/// needs one — and report what it did. `owns_commit` and `owns_cancel` say
/// whether the consumer names the act.
fn taken(
    key: Key,
    modifiers: Modifiers,
    owns_commit: bool,
    owns_cancel: bool,
) -> (bool, bool, bool) {
    let run = Rc::new(Run::default());
    let props = (key, modifiers, owns_commit, owns_cancel, Rc::clone(&run));
    let mut vdom = VirtualDom::new_with_props(
        |(key, modifiers, owns_commit, owns_cancel, run): (Key, Modifiers, bool, bool, Rc<Run>)| {
            let committed = Rc::clone(&run);
            let cancelled = Rc::clone(&run);
            let commit =
                owns_commit.then(|| Callback::new(move |()| committed.committed.set(true)));
            let cancel =
                owns_cancel.then(|| Callback::new(move |()| cancelled.cancelled.set(true)));
            let data = KeyboardData::new(TestKey { key, modifiers });
            run.handled.set(take_key(&data, commit, cancel));
            rsx! {}
        },
        props,
    );
    vdom.rebuild_in_place();
    (run.handled.get(), run.committed.get(), run.cancelled.get())
}

/// Contract (design D1): a bare Enter commits the draft, through the consumer's
/// commit act, and the field keeps the key.
#[test]
fn a_bare_enter_commits_the_draft() {
    let (handled, committed, cancelled) =
        taken(Key::Named(NamedKey::Enter), Modifiers::empty(), true, true);
    assert!(handled, "the field left a bare Enter to the router");
    assert!(committed, "a bare Enter did not commit the draft");
    assert!(!cancelled, "a bare Enter also cancelled the draft");
}

/// Contract (design D1): a bare Esc cancels the draft, through the consumer's
/// cancel act, and the field keeps the key.
#[test]
fn a_bare_escape_cancels_the_draft() {
    let (handled, committed, cancelled) =
        taken(Key::Named(NamedKey::Escape), Modifiers::empty(), true, true);
    assert!(handled, "the field left a bare Esc to the router");
    assert!(cancelled, "a bare Esc did not cancel the draft");
    assert!(!committed, "a bare Esc also committed the draft");
}

/// Contract (design D1): the field takes a bare Enter or Esc only where the
/// consumer names the act, and it takes no modified key, so every other key
/// stays the window's key router's and runs no act.
#[rstest]
#[case::modified_enter(Key::Named(NamedKey::Enter), Modifiers::SHIFT, true, true)]
#[case::unowned_enter(Key::Named(NamedKey::Enter), Modifiers::empty(), false, true)]
#[case::unowned_escape(Key::Named(NamedKey::Escape), Modifiers::empty(), true, false)]
#[case::a_letter(Key::Character("a".into()), Modifiers::empty(), true, true)]
fn a_key_the_field_does_not_own_runs_nothing(
    #[case] key: Key,
    #[case] modifiers: Modifiers,
    #[case] owns_commit: bool,
    #[case] owns_cancel: bool,
) {
    let (handled, committed, cancelled) = taken(key, modifiers, owns_commit, owns_cancel);
    assert!(!handled, "the field claimed a key it does not own");
    assert!(
        !committed && !cancelled,
        "a key the field does not own ran an act"
    );
}
