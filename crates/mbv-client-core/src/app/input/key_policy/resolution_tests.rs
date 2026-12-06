//! Unarmed policy resolution: precedence, gates, rebinds, and registry parity.
use super::test_support::*;
use super::*;
use crate::app::dispatch::action::{PanelIntent, PlaybackIntent, VisualIntent};
use crate::app::tests::{make_app_stub, transport_client_capabilities};
use mbv_keybinds::{Chord, KEYBIND_ACTIONS};
use mbv_ui_model::playback::VOLUME_STEP;

/// A neutral key press with `mods`, the shape the router resolves.
fn neutral_key(code: Key, mods: KeyModifiers) -> mbv_ui_msg::KeyEvent {
    mbv_ui_msg::KeyEvent::new(code, mods)
}

/// The router's neutral prefix access for these unarmed rows (design D6, row
/// 8.4): the core `App`, whose armed bit is false in a fresh stub.
fn disarmed() -> impl RouterNow {
    make_app_stub()
}

/// Resolve one chord through the router's entry with prefix mode unarmed.
fn route(key: mbv_ui_msg::KeyEvent, snapshot: &RouterSnapshot) -> crate::RouterOutcome {
    crate::app::input::router::resolve_router_outcome(
        KeyChord::from_key(key),
        snapshot,
        &disarmed(),
        None,
        &keybinds(),
    )
}

#[test]
fn policy_entries_have_unique_ordered_names() {
    let mut names = KEY_POLICY
        .iter()
        .map(|entry| entry.name)
        .collect::<Vec<_>>();
    let mut sorted = names.clone();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(sorted.len(), names.len());
    assert_eq!(names.remove(0), "prefix_arm");
    assert_eq!(names.remove(0), "settings_open");
}

#[test]
fn panel_mode_cycle_falls_through_during_text_entry() {
    let key = neutral_key(Key::Char('x'), KeyModifiers::NONE);
    let mut text_entry = snapshot();
    text_entry.overlays.text_entry_focused = true;
    assert_eq!(
        route(key, &text_entry),
        crate::app::input::router::RouterOutcome::FallThrough
    );

    let normal = snapshot();
    assert_eq!(
        route(key, &normal),
        crate::app::input::router::RouterOutcome::Command(PanelIntent::CyclePanelMode.into())
    );
}

#[test]
fn hide_visual_slot_routes_to_command_without_overlay() {
    let key = neutral_key(Key::Char('h'), KeyModifiers::NONE);
    assert_eq!(
        route(key, &snapshot()),
        crate::app::input::router::RouterOutcome::Command(
            VisualIntent::ToggleVisualSlotHidden.into()
        )
    );
}

/// The Sessions sidebar's fixed transfer keys (design D6): while the
/// sidebar is mounted, `h`/`t` resolve to the commandless transfer layer,
/// so the router folds them to `FallThrough` and the focused leaf keeps
/// its request instead of the global `hide_visual_slot` command owning
/// `h`. Outside the sidebar the global binding owns `h` as before.
#[test]
fn sessions_transfer_keys_fall_through_to_the_sidebar_leaf() {
    let mut sessions = snapshot();
    sessions.overlays.sessions_sidebar = true;
    for code in [Key::Char('h'), Key::Char('t')] {
        assert_eq!(
            resolve_policy(chord(code, KeyModifiers::NONE), &sessions, &keybinds())
                .unwrap()
                .name,
            "sessions_sidebar_transfer"
        );
        assert_eq!(
            route(neutral_key(code, KeyModifiers::NONE), &sessions),
            crate::app::input::router::RouterOutcome::FallThrough
        );
    }
    assert_eq!(
        resolve_policy(
            chord(Key::Char('h'), KeyModifiers::NONE),
            &snapshot(),
            &keybinds()
        )
        .unwrap()
        .name,
        "hide_visual_slot",
        "with the sidebar closed the global binding owns `h` again"
    );
}

#[test]
fn playback_gate_uses_per_key_resolution_and_idle_feed_path() {
    let mut active = snapshot();
    active.playback.player_active = true;
    assert_eq!(
        resolve_policy(
            chord(Key::Char(' '), KeyModifiers::NONE),
            &active,
            &keybinds()
        )
        .unwrap()
        .name,
        "toggle_play_pause"
    );
    assert_eq!(
        resolve_policy(
            chord(Key::Char('a'), KeyModifiers::CONTROL),
            &active,
            &keybinds()
        )
        .map(|entry| entry.name),
        None
    );

    let mut idle_feed = snapshot();
    idle_feed.playback.idle_feed_link_available = true;
    assert_eq!(
        resolve_policy(
            chord(Key::Char('o'), KeyModifiers::NONE),
            &idle_feed,
            &keybinds()
        )
        .unwrap()
        .name,
        "open_idle_feed_link"
    );

    // A focused text entry (e.g. Inline Search) keeps every playback letter
    // as a typed character rather than routing it to a playback command.
    idle_feed.overlays.text_entry_focused = true;
    assert_eq!(
        resolve_policy(
            chord(Key::Char('o'), KeyModifiers::NONE),
            &idle_feed,
            &keybinds()
        )
        .map(|entry| entry.name),
        None
    );
    let mut typing = snapshot();
    typing.playback.player_active = true;
    typing.overlays.text_entry_focused = true;
    assert_eq!(
        resolve_policy(
            chord(Key::Char(' '), KeyModifiers::NONE),
            &typing,
            &keybinds()
        )
        .map(|entry| entry.name),
        None
    );
}

/// `gate: Playback` is a routing bucket, not a shared
/// eligibility condition. Each split action resolves from its default
/// chord under exactly the condition its key had before the split —
/// gated keys need an active player or a remote session, the Speaker
/// control's keys need its open dropdown, and the idle-feed link keeps its
/// own availability gate.
#[test]
fn rebound_transport_action_fires_on_configured_chord_only() {
    // The Speaker control's rebind: volume_up off the `+`/`=` alias onto `k`,
    // resolving while the Speaker dropdown is the open overlay.
    let keybinds = rebound("volume_up", "k");
    let new_chord = chord(Key::Char('k'), KeyModifiers::NONE);
    let mut dropdown = snapshot();
    dropdown.overlays.focus = OverlayFocus::SpeakerDropdown;
    assert_eq!(
        resolve_policy(new_chord, &dropdown, &keybinds)
            .unwrap()
            .name,
        "volume_up"
    );
    assert_eq!(
        command_for_policy(KeyPolicyBinding::VolumeUp, new_chord),
        Some(PlaybackIntent::AdjustVolume(VOLUME_STEP).into())
    );
    for inert in ['+', '='] {
        assert_eq!(
            resolve_policy(
                chord(Key::Char(inert), KeyModifiers::NONE),
                &dropdown,
                &keybinds
            )
            .map(|entry| entry.name),
            None,
            "declared default `{inert}` of volume_up is inert after the rebind"
        );
    }

    // Gated rebind: toggle_play_pause off Space onto Ctrl+p; fires only
    // under its own eligibility condition.
    let keybinds = rebound("toggle_play_pause", "Ctrl+p");
    let new_chord = chord(Key::Char('p'), KeyModifiers::CONTROL);
    let mut active = snapshot();
    active.playback.player_active = true;
    assert_eq!(
        resolve_policy(new_chord, &active, &keybinds).unwrap().name,
        "toggle_play_pause"
    );
    assert_eq!(
        command_for_policy(KeyPolicyBinding::TogglePlayPause, new_chord),
        Some(PlaybackIntent::TogglePlayPause.into())
    );
    assert_eq!(
        resolve_policy(new_chord, &snapshot(), &keybinds).map(|entry| entry.name),
        None,
        "a rebound gated action stays gated"
    );
    assert_eq!(
        resolve_policy(
            chord(Key::Char(' '), KeyModifiers::NONE),
            &active,
            &keybinds
        )
        .map(|entry| entry.name),
        None,
        "the declared default Space is inert after the rebind"
    );
}

/// The blocking swallow guard stays outside the registry —
/// not configurable, not listed — and keeps its literal match.
#[test]
fn alt_swallow_stays_outside_the_registry_and_still_swallows() {
    // Not configurable: no declared action to assign a chord to.
    assert!(action_by_id("alt_swallow").is_none());
    // Not listed, structurally for any future blocking-only entry: a
    // blocking policy layer must never name a registry action.
    for entry in KEY_POLICY.iter().filter(|entry| entry.blocking) {
        assert!(
            action_by_id(entry.name).is_none(),
            "blocking entry `{}` must stay outside the registry",
            entry.name
        );
    }
    // Still swallows: an Alt-modified chord resolves to the guard and the
    // router folds it to Swallow.
    let key = chord(Key::Char('k'), KeyModifiers::ALT);
    assert_eq!(
        resolve_policy(key, &snapshot(), &keybinds()).unwrap().name,
        "alt_swallow"
    );
    assert_eq!(
        route(neutral_key(Key::Char('k'), KeyModifiers::ALT), &snapshot()),
        crate::app::input::router::RouterOutcome::Swallow
    );
}

/// The split transport entries are exactly the registry's
/// `Playback`-gated actions, one policy layer each, still named by the
/// action id so chord matching resolves through the registry.
#[test]
fn clear_queue_is_gated_when_context_menu_is_open() {
    let key = chord(Key::Char('c'), KeyModifiers::NONE);
    assert_eq!(
        resolve_policy(key, &snapshot(), &keybinds()).unwrap().name,
        "clear_queue_prompt_c"
    );

    let mut menu = snapshot();
    menu.overlays.focus = OverlayFocus::ContextMenu;
    assert_ne!(
        resolve_policy(key, &menu, &keybinds()).map(|entry| entry.name),
        Some("clear_queue_prompt_c")
    );
}

/// The Speaker control's keys (`local-audio-output` design D8, spec "Every
/// Speaker control action has key and pointer paths"): the dropdown is the
/// Client's blocking overlay, and the mute binding still resolves as a router
/// command while it is open, so its mute row and the mute key take one path.
/// The same binding also resolves on a plain snapshot with the dropdown
/// closed: the gate keeps the keys under the old `PlaybackUngated` condition,
/// so closing the dropdown never kills them (review regression of PR 1097).
#[test]
fn the_mute_binding_resolves_with_the_dropdown_closed_and_open() {
    let closed = snapshot();
    let mut dropdown = snapshot();
    dropdown.overlays.focus = OverlayFocus::SpeakerDropdown;

    for snap in [&closed, &dropdown] {
        assert_eq!(
            route(neutral_key(Key::Char('m'), KeyModifiers::NONE), snap),
            crate::app::input::router::RouterOutcome::Command(PlaybackIntent::ToggleMute.into()),
            "`m` must resolve as the mute command with the dropdown closed and open"
        );
    }
}

/// The same gate carries the volume keys (spec `local-audio-output` "The key
/// and the dropdown agree"): the configured volume-up chord reaches the shown
/// Player owner both on a plain snapshot and while the dropdown is the
/// Client's blocking overlay (review regression of PR 1097: the closed-dropdown
/// case must stay tested).
#[test]
fn the_volume_key_resolves_with_the_dropdown_closed_and_open() {
    let closed = snapshot();
    let mut dropdown = snapshot();
    dropdown.overlays.focus = OverlayFocus::SpeakerDropdown;

    for snap in [&closed, &dropdown] {
        assert_eq!(
            route(neutral_key(Key::Char('+'), KeyModifiers::NONE), snap),
            crate::app::input::router::RouterOutcome::Command(
                PlaybackIntent::AdjustVolume(VOLUME_STEP).into()
            ),
            "`+` must resolve as the volume-up command with the dropdown closed and open"
        );
    }
}

/// Every other blocking overlay closes the Speaker control's keys: the
/// daemon-lost dialog and a confirmation modal report the generic blocking
/// situation, so `m` and the volume chord resolve to no transport action and
/// are swallowed with no overlay leaf focused.
#[test]
fn a_generic_blocking_overlay_closes_the_speaker_control_keys() {
    let mut blocking = snapshot();
    blocking.overlays.focus = OverlayFocus::Blocking;

    for code in [Key::Char('m'), Key::Char('+')] {
        assert_eq!(
            route(neutral_key(code, KeyModifiers::NONE), &blocking),
            crate::app::input::router::RouterOutcome::Swallow,
            "`{code:?}` must reach no transport action under a blocking overlay"
        );
    }
}

#[test]
fn exact_chord_narrowing_keeps_accidental_superset_chords_inert() {
    // Deliberate exact-chord semantics: only the declared
    // chords fire an action. Chords that the old permissive literals
    // happened to catch — Ctrl+C for the clear-queue prompt, the
    // Ctrl+Shift terminal encodings of `/` for search — stay inert.
    assert_eq!(
        resolve_policy(
            chord(Key::Char('c'), KeyModifiers::CONTROL),
            &snapshot(),
            &keybinds()
        )
        .map(|entry| entry.name),
        None,
        "Ctrl+C must not fire clear_queue_prompt_c"
    );
    for code in [Key::Char('/'), Key::Char('_')] {
        assert_eq!(
            resolve_policy(
                chord(code, KeyModifiers::CONTROL.union(KeyModifiers::SHIFT),),
                &snapshot(),
                &keybinds()
            )
            .map(|entry| entry.name),
            None,
            "Ctrl+Shift+`/` (both terminal encodings) must not fire search_open"
        );
    }
}

#[test]
fn defaults_reproduce_todays_resolution() {
    // With the default configuration every declared action matches
    // exactly its declared default chords, under the snapshot condition
    // its key carries (per-action transport eligibility).
    let keybinds = Keybinds::default();
    for action in KEYBIND_ACTIONS {
        for chord_str in action.default_chords {
            let key = KeyChord::from_keybinds_chord(Chord::parse(chord_str).unwrap());
            let mut snap = snapshot();
            match action.id {
                "panel_right" => snap.panel_focus = PanelFocus::Queue,
                "panel_left" => snap.panel_focus = PanelFocus::Library,
                // Gated transport keys: one opener (an active player) is
                // enough to prove the default chord still routes.
                "toggle_play_pause" | "stop" | "seek_back" | "seek_forward" | "next_track"
                | "previous_track" | "cycle_audio" => {
                    snap.playback.player_active = true;
                }
                "open_idle_feed_link" => snap.playback.idle_feed_link_available = true,
                // The canvas transport's registry actions are gated on the
                // transport chips (add-tauri-gui-client row 6.4): their
                // default chords resolve only once the Client holds
                // `TransportChipKeys`.
                "seek_back_10"
                | "seek_forward_30"
                | "open_audio_popover"
                | "open_subtitle_popover"
                | "queue_move_down"
                | "queue_move_up" => {
                    snap.client_capabilities = transport_client_capabilities();
                }
                // The Speaker control's keys (`local-audio-output` design D8)
                // route on the plain snapshot, as under the old
                // `PlaybackUngated` gate; the open-dropdown case is covered by
                // the dedicated tests above.
                _ => {}
            }
            assert_eq!(
                resolve_policy(key, &snap, &keybinds).map(|entry| entry.name),
                Some(action.id),
                "default chord `{chord_str}` must resolve `{}` as today",
                action.id
            );
        }
    }
}

/// The GUI-only Queue controls (design D8 of `gui-named-queues`): `t`,
/// `Ctrl+T`, and `Ctrl+W` resolve to the chooser toggle and the two controls
/// only in the GUI Client, and only while the Queue list box is the pointer
/// target — the Panel focus the GUI core sets from the key's target.
#[test]
fn transport_queue_controls_need_the_queue_target() {
    let gui = RouterSnapshot {
        client_capabilities: transport_client_capabilities(),
        panel_focus: PanelFocus::Queue,
        ..snapshot()
    };
    let expected = [
        (
            Key::Char('t'),
            KeyModifiers::NONE,
            "transport_queue_chooser_toggle",
        ),
        (Key::Char('t'), KeyModifiers::CONTROL, "transport_new_queue"),
        (
            Key::Char('w'),
            KeyModifiers::CONTROL,
            "transport_close_queue",
        ),
    ];
    for (code, mods, name) in expected {
        assert_eq!(
            resolve_policy(chord(code, mods), &gui, &keybinds()).map(|entry| entry.name),
            Some(name)
        );
        let mut library = gui;
        library.panel_focus = PanelFocus::Library;
        assert_eq!(
            resolve_policy(chord(code, mods), &library, &keybinds()).map(|entry| entry.name),
            None,
            "{name} needs the Queue pointer target"
        );
        assert_eq!(
            resolve_policy(chord(code, mods), &snapshot(), &keybinds()).map(|entry| entry.name),
            None,
            "{name} is GUI-only"
        );
    }
}
