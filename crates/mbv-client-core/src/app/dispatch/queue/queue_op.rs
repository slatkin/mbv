//! Answered owner queue operations (queue-owner-process row 5.1, design D6).
//!
//! `App::queue_op` sends one [`QueueOp`] to the link's Player owner and,
//! when the owner advertises `answered-queue-ops`, pumps that link's event
//! receiver until the correlated `QueueOpResult` arrives or
//! [`QUEUE_OP_ANSWER_BOUND`] passes. Snapshots seen along the way are adopted
//! inline so the answer applies to current state; every other event is
//! deferred to the drain for the link that produced it.

use super::{App, QueueLink, QueueTarget, ToastSeverity};
use crate::app::inbox::{LinkId, discards, owner_player, owner_player_event};
use mbv_ctrl::player::PlayerEvent;
use mbv_ctrl::{FilesystemShareRejection, QueueOpId, UnifiedQueueStateData};
use mbv_queue::QueueItem;
use std::collections::VecDeque;
use std::ops::ControlFlow;
use std::sync::mpsc::RecvTimeoutError;
use std::time::{Duration, Instant};

/// Whether an edit sent through [`App::send_queue_edit`] reached the
/// owner's queue: `Applied` when the owner answered `Applied`, `SentLegacy`
/// when a legacy owner took the edit with no answer to wait for, and
/// `NotApplied` when the owner rejected it or did not answer in time.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::app) enum QueueOpEdit {
    Applied,
    SentLegacy,
    NotApplied,
}

/// How long `await_queue_op` waits for the owner's answer before reporting
/// the owner did not respond and leaving the edit unapplied (design D6).
pub(in crate::app) const QUEUE_OP_ANSWER_BOUND: Duration = Duration::from_millis(250);

/// The Filesystem track a local Owner refused to share, and the rule it
/// breaks (change `add-filesystem-service`, design D8).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app) struct ShareRefusal {
    pub(in crate::app) library: String,
    pub(in crate::app) path: String,
    pub(in crate::app) reason: FilesystemShareRejection,
}

/// The outcome of [`App::pump_owner_until`].
pub(in crate::app) enum PumpOutcome<T> {
    /// The caller's matcher matched its awaited event and returned `T`.
    Matched(T),
    /// The answer bound expired before a matching event arrived.
    Timeout,
    /// The link closed before a matching event arrived.
    Disconnected,
}

/// What [`App::pump_step`] did with one event of the pumped link.
enum PumpStep<T> {
    /// The matcher accepted the event.
    Matched(T),
    /// The link ended with this event. It stays in `deferred` for the drain.
    Ended(PlayerEvent),
    /// The pump leaves the event for its drain.
    Defer(PlayerEvent),
    /// The pump handled the event inline.
    Handled,
}

impl App {
    /// Send a whole-queue replacement to the Player owner `target` names as an
    /// answered op (row 5.3, design D6): the owner replaces its canonical
    /// queue, begins playback at `start_idx`, and answers with the snapshot
    /// the Client adopts — the Client holds no editable queue of its own.
    /// Slot identities are minted client-side (1..=n).
    ///
    /// `target` names the Named queue the replacement reaches (design D7 of
    /// `gui-named-queues`): the GUI Client's shown queue, so a replacement of
    /// a resting queue makes it current and plays it, or the current queue.
    pub(in crate::app) fn replace_queue_on_owner(
        &mut self,
        target: QueueTarget,
        items: Vec<mbv_queue::QueueItem>,
        start_idx: usize,
        source: mbv_queue::QueueSource,
    ) -> QueueOpEdit {
        let slots: Vec<mbv_ctrl::UnifiedQueueSlot> = items
            .into_iter()
            .enumerate()
            .map(|(index, item)| mbv_ctrl::UnifiedQueueSlot {
                slot_id: (index + 1) as u64,
                item,
            })
            .collect();
        self.queue_op(
            target,
            mbv_remote_player::QueueOp::Replace {
                items: slots,
                start_idx: Some(start_idx),
                source,
                start_position_secs: None,
                credentials: Vec::new(),
            },
        )
    }

    pub(in crate::app) fn replace_emby_queue_on_owner(
        &mut self,
        target: QueueTarget,
        items: Vec<mbv_emby_model::EmbyItem>,
        start_idx: usize,
        source: mbv_queue::QueueSource,
    ) -> QueueOpEdit {
        self.replace_queue_on_owner(
            target,
            items
                .into_iter()
                .map(|item| mbv_queue::QueueItem::Emby(Box::new(item)))
                .collect(),
            start_idx,
            source,
        )
    }

    /// Send `operation` to the Player owner `target` names, then adopt its
    /// answer. Owners without the capability get the legacy form and no wait
    /// (the displayed queue follows their later snapshots instead). Returns
    /// whether the owner's queue now holds the edit (design D6):
    /// [`QueueOpEdit::Applied`] on an `Applied` answer, [`QueueOpEdit::SentLegacy`]
    /// for a legacy owner, and [`QueueOpEdit::NotApplied`] on rejection,
    /// timeout, or a failed send.
    ///
    /// `target` names the Named queue the operation reaches (design D7 of
    /// `gui-named-queues`): the GUI Client's shown queue for an edit of the
    /// shown queue, the undone entry's queue for an undo, or the current
    /// queue. Each caller states its own target, so an edit resolved against
    /// one queue's slots can never be sent as another queue's edit.
    ///
    /// A Replace or an Append to an owner that advertised `queue-credentials`
    /// gets its Queue credentials here (design D7 of `mbvd-queue-credentials`).
    /// The one replacement that does not pass here, the cold start of a queue
    /// play, attaches its own.
    ///
    /// A Replace or an Append that leaves for an owner other than the local
    /// Owner gets the shares of its Filesystem tracks first, and sends nothing
    /// when one cannot be shared (change `add-filesystem-service`, design D10).
    pub(in crate::app) fn queue_op(
        &mut self,
        target: QueueTarget,
        mut operation: mbv_remote_player::QueueOp,
    ) -> QueueOpEdit {
        let owner_admits = self.queue_owner_player(target.link).can_admit_filesystem();
        let carries_filesystem = op_items_mut(&mut operation)
            .into_iter()
            .any(|item| matches!(item, QueueItem::Filesystem(_)));
        if self.refuse_filesystem_submission(carries_filesystem, owner_admits) {
            return QueueOpEdit::NotApplied;
        }
        if target.link != QueueLink::Local
            && self
                .share_filesystem_items(&mut operation, target.link)
                .is_err()
        {
            return QueueOpEdit::NotApplied;
        }
        if self
            .queue_link(target.link)
            .remote()
            .supports_queue_credentials()
        {
            self.attach_queue_credentials(&mut operation);
        }
        let remote = self.queue_link(target.link).remote();
        let answer = match remote.send_queue_op(operation, target.queue) {
            Ok(answer) => answer,
            Err(e) => {
                tracing::warn!(name: "queue.edit.send_failed", target: "queue", error = %e, "the queue edit did not reach the Player owner");
                self.flash_error(&e);
                return QueueOpEdit::NotApplied;
            }
        };
        let Some(id) = answer else {
            // Legacy owner: the edit is sent, and there is no answer to wait for.
            return QueueOpEdit::SentLegacy;
        };
        if self.await_queue_op(target.link, id) {
            QueueOpEdit::Applied
        } else {
            tracing::warn!(name: "queue.edit.not_applied", target: "queue", "the Player owner did not apply the queue edit in the answer bound");
            QueueOpEdit::NotApplied
        }
    }

    /// Pump `link`'s link receiver until `QueueOpResult{op: id}` or
    /// [`QUEUE_OP_ANSWER_BOUND`]. Adopted inline: `UnifiedQueueUpdated` and
    /// the matching `Applied`. Other events are deferred to the next tick's
    /// drain for the link that produced them. Returns whether the matching
    /// answer was `Applied`; a late or unmatched
    /// `Applied` is adopted as a background snapshot, a late `Rejected`
    /// reports nothing more.
    pub(in crate::app) fn await_queue_op(&mut self, link: QueueLink, id: QueueOpId) -> bool {
        self.await_queue_op_with_bound(link, id, QUEUE_OP_ANSWER_BOUND)
    }

    /// Test seam: `bound` is injectable so tests can force the timeout
    /// without real sleeps (zeroed bound on an empty receiver).
    pub(in crate::app) fn await_queue_op_with_bound(
        &mut self,
        link: QueueLink,
        id: QueueOpId,
        bound: Duration,
    ) -> bool {
        let owner = self.link_id_for(link);
        match self.pump_owner_until(owner, bound, |app, event| match event {
            PlayerEvent::QueueOpResult { op, outcome } if op == id => match outcome {
                mbv_ctrl::QueueOpOutcome::Applied(snapshot) => {
                    app.adopt_queue_op_snapshot(link, &snapshot, true);
                    ControlFlow::Break(true)
                }
                mbv_ctrl::QueueOpOutcome::Rejected(reason) => {
                    app.flash(reason, ToastSeverity::Error);
                    ControlFlow::Break(false)
                }
            },
            other => ControlFlow::Continue(other),
        }) {
            PumpOutcome::Matched(applied) => applied,
            PumpOutcome::Timeout => {
                self.flash(
                    "Playback owner did not respond to the queue edit".to_string(),
                    ToastSeverity::Error,
                );
                false
            }
            PumpOutcome::Disconnected => false,
        }
    }

    /// Pump `link`'s events until `match_event` accepts one, `bound` expires,
    /// or the link ends with `RemoteDisconnected`, `DaemonShutdownAnnounced`,
    /// or `GuiWindowAlreadyOpen`.
    /// The events of `link` already in `deferred` come first, in order, with
    /// the handling of a new event, so an older snapshot is never adopted
    /// after the answer. Then the mailbox is read until the deadline. An
    /// event of another link or kind goes to the back of `deferred`.
    pub(in crate::app) fn pump_owner_until<T>(
        &mut self,
        link: LinkId,
        bound: Duration,
        mut match_event: impl FnMut(&mut Self, PlayerEvent) -> ControlFlow<T, PlayerEvent>,
    ) -> PumpOutcome<T> {
        if let Some(outcome) = self.pump_deferred_owner(link, &mut match_event) {
            return outcome;
        }
        let deadline = Instant::now() + bound;
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            let event = match self.inbox.recv_timeout(remaining) {
                Ok(event) => event,
                Err(RecvTimeoutError::Timeout) => return PumpOutcome::Timeout,
                Err(RecvTimeoutError::Disconnected) => return PumpOutcome::Disconnected,
            };
            if discards(&event, &self.live_owner_links()) {
                continue;
            }
            match owner_player(event, link) {
                Ok(player) => match self.pump_step(link, player, &mut match_event) {
                    PumpStep::Matched(answer) => return PumpOutcome::Matched(answer),
                    PumpStep::Ended(player) => {
                        self.inbox.push_back(owner_player_event(link, player));
                        return PumpOutcome::Disconnected;
                    }
                    PumpStep::Defer(player) => {
                        self.inbox.push_back(owner_player_event(link, player));
                    }
                    PumpStep::Handled => {}
                },
                Err(other) => self.inbox.push_back(other),
            }
        }
    }

    /// The first step of [`App::pump_owner_until`]: the events of `link`
    /// already in `deferred`, in order. Each event is taken out while it is
    /// handled, so a handler may read the mailbox. An event the pump leaves
    /// keeps its place ahead of the events after it. Returns the outcome when
    /// one ended the pump.
    fn pump_deferred_owner<T>(
        &mut self,
        link: LinkId,
        match_event: &mut impl FnMut(&mut Self, PlayerEvent) -> ControlFlow<T, PlayerEvent>,
    ) -> Option<PumpOutcome<T>> {
        let mut kept = VecDeque::new();
        let mut outcome = None;
        for _ in 0..self.inbox.deferred_len() {
            let Some(event) = self.inbox.pop_front() else {
                break;
            };
            if discards(&event, &self.live_owner_links()) {
                continue;
            }
            let player = match owner_player(event, link) {
                Ok(player) => player,
                Err(other) => {
                    kept.push_back(other);
                    continue;
                }
            };
            match self.pump_step(link, player, match_event) {
                PumpStep::Handled => {}
                PumpStep::Defer(player) => kept.push_back(owner_player_event(link, player)),
                PumpStep::Ended(player) => {
                    kept.push_back(owner_player_event(link, player));
                    outcome = Some(PumpOutcome::Disconnected);
                    break;
                }
                PumpStep::Matched(answer) => {
                    outcome = Some(PumpOutcome::Matched(answer));
                    break;
                }
            }
        }
        while let Some(event) = kept.pop_back() {
            self.inbox.push_front(event);
        }
        outcome
    }

    /// One event of `link` in a pump: a link-ending event stops the pump, the
    /// matcher gets the next look, the snapshot and answer kinds are adopted
    /// inline, and anything else is left for the drain.
    fn pump_step<T>(
        &mut self,
        link: LinkId,
        player: PlayerEvent,
        match_event: &mut impl FnMut(&mut Self, PlayerEvent) -> ControlFlow<T, PlayerEvent>,
    ) -> PumpStep<T> {
        if matches!(
            player,
            PlayerEvent::RemoteDisconnected(_)
                | PlayerEvent::DaemonShutdownAnnounced
                | PlayerEvent::GuiWindowAlreadyOpen
        ) {
            return PumpStep::Ended(player);
        }
        let queue_link = self.queue_link_of(link);
        match match_event(self, player) {
            ControlFlow::Break(answer) => PumpStep::Matched(answer),
            ControlFlow::Continue(other) => match other {
                PlayerEvent::UnifiedQueueUpdated(snapshot) => {
                    self.adopt_queue_op_snapshot(queue_link, &snapshot, false);
                    PumpStep::Handled
                }
                PlayerEvent::QueueOpResult { op, outcome } => {
                    let _ = self.route_queue_op_answer(queue_link, op, outcome);
                    PumpStep::Handled
                }
                // Owner Named-queue state, adopted inline like a snapshot:
                // the queue list must not wait behind the deferred drain,
                // because the create answer that follows it shows the new
                // queue. A stale list leaves that show with no resting view
                // and no subscription, so the panel would paint the current
                // queue's rows under the new queue's name (design D7, D8).
                PlayerEvent::NamedQueue(event) if queue_link == QueueLink::Local => {
                    self.adopt_named_queue_event(event);
                    PumpStep::Handled
                }
                other => PumpStep::Defer(other),
            },
        }
    }

    /// Adopt one owner snapshot seen by the answer pump: through
    /// `adopt_home_snapshot` for a suspended home link, like the tick drain,
    /// and through the live `UnifiedQueueUpdated` adoption otherwise. A
    /// snapshot that names a Named queue is a resting queue's answer (design
    /// D3, D5): its slots refill the shown resting view, and the current
    /// queue's view, its source fence, and the playback status stay as they
    /// were, because a resting queue holds no playhead. Returns whether the
    /// local generation fence ended the tick early, which only the drain that
    /// called in turns into a loop restart (design D6).
    pub(in crate::app) fn adopt_queue_op_snapshot(
        &mut self,
        link: QueueLink,
        unified: &UnifiedQueueStateData,
        own_answer: bool,
    ) -> bool {
        if let Some(queue) = unified.queue {
            self.adopt_named_queue_snapshot(queue, unified);
            return false;
        }
        if own_answer {
            // The answer's status belongs to the link that answered, whatever
            // the Client shows: an edit of the local link while a peer holds
            // the active one must never write the local Owner's status into
            // the peer's mirror (design D7 of `gui-named-queues`).
            self.queue_owner_player(link)
                .set_status(unified.status.clone());
            self.reconcile_owner_mute(link, &unified.status);
            self.queue_for_link_mut(link).adopt(
                unified,
                crate::app::state::queue_view::AdoptCause::OwnAnswer,
            );
            if link == QueueLink::Local {
                self.adopt_owner_source(unified);
            }
            false
        } else if link == QueueLink::Local && self.suspended_local.is_some() {
            self.adopt_home_snapshot(unified);
            false
        } else {
            self.handle_unified_queue_updated(link, unified)
        }
    }
}

/// The mutable queue items carried by a Replace or Append operation, and empty
/// for every other [`mbv_remote_player::QueueOp`] variant. Shared by Filesystem
/// capability checks and share preparation so only one exhaustive match covers
/// `QueueOp`.
pub(super) fn op_items_mut(operation: &mut mbv_remote_player::QueueOp) -> Vec<&mut QueueItem> {
    match operation {
        mbv_remote_player::QueueOp::Replace { items, .. } => {
            items.iter_mut().map(|slot| &mut slot.item).collect()
        }
        mbv_remote_player::QueueOp::Append { items, .. } => items.iter_mut().collect(),
        mbv_remote_player::QueueOp::RemoveSlot { .. }
        | mbv_remote_player::QueueOp::RemoveSlots { .. }
        | mbv_remote_player::QueueOp::MoveSlot { .. }
        | mbv_remote_player::QueueOp::MoveSlots { .. }
        | mbv_remote_player::QueueOp::PlaySlot { .. }
        | mbv_remote_player::QueueOp::PlayQueue { .. }
        | mbv_remote_player::QueueOp::Clear
        | mbv_remote_player::QueueOp::SourceUpdate { .. }
        | mbv_remote_player::QueueOp::Refresh
        | mbv_remote_player::QueueOp::ApplyProgress { .. } => Vec::new(),
    }
}
