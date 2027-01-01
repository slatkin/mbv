//! Tests of the input layer (D16): the contracts of `input.test.ts` that the
//! Dioxus path keeps — a keydown forwards the DOM fields to the core and a
//! routed key sends nothing, and a coordinate outside `f32`'s range reads as
//! the neutral zero. The dioxus event data is built from test fixtures over
//! the public traits; no document, window, or wait runs.

use crate::core_thread::test_input_channel;
use std::rc::Rc;

use dioxus_native::prelude::*;

use super::{KeyOutcome, KeyRoute, forward_every_key, on_keydown};
use crate::bridge::keys::KeyTarget;
use crate::core_thread::{CoreInput, TestInputReceiver};
use crate::window::channel::CoreLink;
use mbv_ui_msg::{Key as NeutralKey, KeyModifiers};

/// A `HasKeyboardData` fixture over the fields `dom_key` reads.
struct TestKey {
    key: Key,
    code: Code,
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
        self.code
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

/// The core link and the receiver the assertions read.
fn link() -> (CoreLink, TestInputReceiver) {
    let (sender, receiver) = test_input_channel();
    (CoreLink::new(sender), receiver)
}

/// The one input the core received.
fn one_input(receiver: &TestInputReceiver) -> CoreInput {
    receiver
        .try_recv()
        .expect("the forward reached the core once")
}

/// A keydown event over a fixture.
fn keydown(key: Key, code: Code, modifiers: Modifiers) -> KeyboardEvent {
    Event::new(
        Rc::new(KeyboardData::new(TestKey {
            key,
            code,
            modifiers,
        })),
        false,
    )
}

/// Contract 1 (task 3.3): a keydown the router leaves to the core forwards
/// the DOM key fields' translation — Shift+Alt+N arrives as the neutral `n`
/// with SHIFT and ALT, and no Meta.
#[test]
fn a_keydown_forwards_the_dom_fields_to_the_core() {
    let (link, receiver) = link();

    on_keydown(
        &keydown(
            Key::Character("N".into()),
            Code::KeyN,
            Modifiers::SHIFT | Modifiers::ALT,
        ),
        &forward_every_key,
        &link,
    );

    let CoreInput::Key { key: event, target } = one_input(&receiver) else {
        panic!("the key reached the core as a key")
    };
    assert_eq!(target, KeyTarget::None, "no Queue target was resolved");
    assert_eq!(event.code, NeutralKey::Char('n'));
    assert!(event.modifiers.contains(KeyModifiers::SHIFT));
    assert!(event.modifiers.contains(KeyModifiers::ALT));
}

/// A key the router took — `handled` or `text` — sends nothing to the core.
#[rstest::rstest]
#[case::handled(KeyOutcome::Handled)]
#[case::text(KeyOutcome::Text)]
fn a_key_the_router_took_sends_nothing(#[case] outcome: KeyOutcome) {
    let (link, receiver) = link();
    let route: Box<KeyRoute> = Box::new(move |_key| outcome);

    on_keydown(
        &keydown(Key::Character("n".into()), Code::KeyN, Modifiers::empty()),
        route.as_ref(),
        &link,
    );

    receiver.try_recv().unwrap_err();
}

/// A coordinate that is not finite, or that lies outside `f32`'s range, reads
/// as the neutral 0.0 — none of it round-trips as NaN or an infinity the
/// neutral position cannot name (review P2-1 of replace-tauri-with-blitz).
#[test]
fn a_non_finite_or_out_of_range_value_reads_as_the_neutral_zero() {
    assert_eq!(super::f32_from_f64(f64::NAN), 0.0);
    assert_eq!(super::f32_from_f64(f64::INFINITY), 0.0);
    assert_eq!(super::f32_from_f64(f64::NEG_INFINITY), 0.0);
    assert_eq!(super::f32_from_f64(1.0e300), 0.0);
    assert_eq!(super::f32_from_f64(-1.0e300), 0.0);
}
