//! The step contracts of the phase methods (design D5 of
//! `event-driven-core-mailbox`): the Owner phase reads one active-link Player
//! event, stale events leave nothing deferred, and a status update a pump reads
//! is still reported. Every event is injected through the mailbox, so no test
//! sleeps or opens a socket.

use super::*;
use crate::app::FeedHomeVideoSelection;
use crate::app::dispatch::library::stores::ClientLibraryEffect;
use crate::app::dispatch::queue::PumpOutcome;
use crate::app::inbox::{AppEvent, LinkId};
use crate::app::tests::make_app_stub;
use mbv_ctrl::player::PlayerEvent;
use mbv_remote_player::RemoteEvent;
use mbv_ws::WsEvent;
use std::ops::ControlFlow;
use std::time::Duration;

/// A Client with no library stores: the worker phase has no effect to apply.
struct NoStores;

impl ClientLibraryStores for NoStores {
    fn wants_feed_target(
        &self,
        _app: &App,
        _lib_idx: usize,
        _target: &FeedHomeVideoSelection,
    ) -> bool {
        false
    }

    fn apply(&mut self, _app: &mut App, _effect: ClientLibraryEffect) {}
}

/// Contract: one Owner phase reads one active-link Player event, and the next
/// phase reads the second one that was queued behind it (design D5 step 2).
#[test]
fn the_owner_phase_reads_one_active_player_event_and_defers_the_second() {
    let mut app = make_app_stub();
    let (events, _) = app.link_senders_for_test();
    events
        .send(PlayerEvent::TogglePinnedWindow)
        .expect("the link channel is live");
    events
        .send(PlayerEvent::TogglePinnedWindow)
        .expect("the link channel is live");

    let mut first = EventReport::default();
    app.run_owner_phase(&mut first);

    assert_eq!(
        first.lifecycle_events(),
        &[ClientLifecycle::TogglePinnedWindow]
    );
    assert!(app.has_deferred_events());

    let mut second = EventReport::default();
    app.run_owner_phase(&mut second);

    assert_eq!(
        second.lifecycle_events(),
        &[ClientLifecycle::TogglePinnedWindow]
    );
    assert!(!app.has_deferred_events());
}

/// Contract: after the phases, a stale event leaves nothing deferred and
/// records no origin. An Owner event of a replaced link, an Owner event of an
/// open transfer probe link (no phase reads it), and a socket event under an
/// old tag are all read and dropped, so the loop does not stay awake.
#[test]
fn stale_owner_and_socket_events_leave_nothing_deferred_after_the_phases() {
    let mut app = make_app_stub();
    let replaced = LinkId::fresh();
    let probe = LinkId::fresh();
    app.transfer_probe_links.push(probe);
    assert!(app.inbox.sender().send(AppEvent::Owner {
        link: replaced,
        event: Box::new(RemoteEvent::Player(PlayerEvent::TogglePinnedWindow)),
    }));
    assert!(app.inbox.sender().send(AppEvent::Owner {
        link: probe,
        event: Box::new(RemoteEvent::Player(PlayerEvent::TogglePinnedWindow)),
    }));
    assert!(app.inbox.sender().send(AppEvent::EmbyWs {
        tag: app.ws_tag + 1,
        event: WsEvent::Stop,
    }));
    let mut report = EventReport::default();

    app.collect_ready_events();
    app.run_owner_phase(&mut report);
    app.run_worker_phase(&mut NoStores, &mut report);

    assert!(!app.has_deferred_events());
    assert!(report.is_empty());
}

/// Contract: a `StatusUpdated` of the active link that a pump reads stays in
/// the mailbox, and the next Owner phase reports it as `OwnerStatus` (design
/// D2). A pump that does not match it must not lose it.
#[test]
fn an_active_status_update_a_pump_reads_is_reported_by_the_next_owner_phase() {
    let mut app = make_app_stub();
    let link = app.player_link;
    assert!(app.inbox.sender().send(AppEvent::Owner {
        link,
        event: Box::new(RemoteEvent::StatusUpdated),
    }));

    let outcome: PumpOutcome<()> = app.pump_owner_until(link, Duration::ZERO, |_app, event| {
        ControlFlow::Continue(event)
    });

    assert!(matches!(outcome, PumpOutcome::Timeout));
    assert!(app.has_deferred_events());

    let mut report = EventReport::default();
    app.run_owner_phase(&mut report);

    assert!(report.contains(EventOrigin::OwnerStatus));
    assert!(!app.has_deferred_events());
}
