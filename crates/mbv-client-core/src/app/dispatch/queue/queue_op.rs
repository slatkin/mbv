//! Answered owner queue operations (queue-owner-process row 5.1, design D6).
//!
//! `App::queue_op` sends one [`QueueOp`] to the link's Player owner and,
//! when the owner advertises `answered-queue-ops`, pumps that link's event
//! receiver until the correlated `QueueOpResult` arrives or
//! [`QUEUE_OP_ANSWER_BOUND`] passes. Snapshots seen along the way are adopted
//! inline so the answer applies to current state; every other event is
//! deferred to the drain for the link that produced it.

use super::{App, QueueLink, QueueTarget, ToastSeverity};
use mbv_ctrl::player::PlayerEvent;
use mbv_ctrl::{FilesystemShareRejection, QueueOpId, UnifiedQueueStateData};
use mbv_queue::{FilesystemShare, QueueItem};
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

/// The answer [`App::pump_owner_answer`] waits for on its link: one owner
/// request of the two the Client correlates by an id it minted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum AnswerWait {
    /// The owner's own answer to queue operation `op`.
    QueueOp(QueueOpId),
    /// The local Owner's answer to Filesystem share request `op`.
    Share(u64),
}

/// What [`App::pump_owner_answer`] ended on.
pub(in crate::app) enum PumpedAnswer {
    /// The awaited queue operation reached the owner's queue.
    Applied,
    /// The local Owner shared every track of the awaited request.
    Shared(Vec<FilesystemShare>),
    /// The awaited request was refused: the refused track of a share request,
    /// or `None` for a refused queue operation, whose pump reports it.
    Refused(Option<ShareRefusal>),
    /// No answer arrived within the bound, or the link closed first.
    NoAnswer,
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
        if self.refuse_filesystem_submission(op_carries_filesystem(&operation), owner_admits) {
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
            .0
            .remote()
            .supports_queue_credentials()
        {
            self.attach_queue_credentials(&mut operation);
        }
        let remote = self.queue_link(target.link).0.remote();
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
        matches!(
            self.pump_owner_answer(link, AnswerWait::QueueOp(id), bound),
            PumpedAnswer::Applied
        )
    }

    /// Pump `link`'s link receiver until `wait` answers or `bound`. Adopted
    /// inline: `UnifiedQueueUpdated`, the local link's Named-queue traffic, and
    /// the awaited answer. The new-queue control's answer is routed to its own
    /// request when it is the foreign op that arrives first (design D8 of
    /// `gui-named-queues`). Deferred to the next tick's source-link drain:
    /// every other event. A queue operation's refusal and timeout are reported
    /// here, its late or unmatched `Applied` is adopted as a background
    /// snapshot, and a late `Rejected` reports nothing more. A share request
    /// reports nothing here: its caller names the track the local Owner refused
    /// (change `add-filesystem-service`, design D10).
    pub(in crate::app) fn pump_owner_answer(
        &mut self,
        link: QueueLink,
        wait: AnswerWait,
        bound: Duration,
    ) -> PumpedAnswer {
        let deferred_home = link == QueueLink::Local && self.suspended_local.is_some();
        let deadline = Instant::now() + bound;
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            let event = self.queue_link(link).1.recv_timeout(remaining);
            match event {
                Ok(PlayerEvent::UnifiedQueueUpdated(snapshot)) => {
                    self.adopt_queue_op_snapshot(link, &snapshot, false);
                }
                Ok(PlayerEvent::QueueOpResult { op, outcome })
                    if wait == AnswerWait::QueueOp(op) =>
                {
                    match outcome {
                        mbv_ctrl::QueueOpOutcome::Applied(snapshot) => {
                            self.adopt_queue_op_snapshot(link, &snapshot, true);
                            return PumpedAnswer::Applied;
                        }
                        mbv_ctrl::QueueOpOutcome::Rejected(reason) => {
                            self.flash(reason, ToastSeverity::Error);
                            return PumpedAnswer::Refused(None);
                        }
                    }
                }
                Ok(PlayerEvent::FilesystemTracksShared { op, shares })
                    if wait == AnswerWait::Share(op) =>
                {
                    return PumpedAnswer::Shared(shares);
                }
                Ok(PlayerEvent::FilesystemShareRejected {
                    op,
                    library,
                    path,
                    reason,
                }) if wait == AnswerWait::Share(op) => {
                    return PumpedAnswer::Refused(Some(ShareRefusal {
                        library,
                        path,
                        reason,
                    }));
                }
                Ok(PlayerEvent::QueueOpResult { op, outcome }) => {
                    let _ = self.route_queue_op_answer(link, op, outcome);
                }
                Ok(PlayerEvent::NamedQueue(event)) if link == QueueLink::Local => {
                    // Owner Named-queue state, adopted inline like a snapshot:
                    // the queue list must not wait behind the deferred drain,
                    // because the create answer that follows it shows the new
                    // queue. A stale list leaves that show with no resting
                    // view and no subscription, so the panel would paint the
                    // current queue's rows under the new queue's name (design
                    // D7, D8).
                    self.adopt_named_queue_event(event);
                }
                Ok(other) => {
                    if deferred_home {
                        self.deferred_home_events.push_back(other);
                    } else {
                        self.deferred_player_events.push_back(other);
                    }
                }
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                    // A share request reports its own timeout with the track
                    // that could not be shared (design D10 of
                    // `add-filesystem-service`).
                    if matches!(wait, AnswerWait::QueueOp(_)) {
                        self.flash(
                            "Playback owner did not respond to the queue edit".to_string(),
                            ToastSeverity::Error,
                        );
                    }
                    return PumpedAnswer::NoAnswer;
                }
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                    return PumpedAnswer::NoAnswer;
                }
            }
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

/// Whether a queue operation carries a Filesystem item, the one kind a Player
/// owner must negotiate `filesystem-queue` to hold (PR 1174 review). An item of
/// any origin counts: the owner refuses the kind whoever shared it.
fn op_carries_filesystem(operation: &mbv_remote_player::QueueOp) -> bool {
    match operation {
        mbv_remote_player::QueueOp::Replace { items, .. } => items
            .iter()
            .any(|slot| matches!(slot.item, QueueItem::Filesystem(_))),
        mbv_remote_player::QueueOp::Append { items, .. } => items
            .iter()
            .any(|item| matches!(item, QueueItem::Filesystem(_))),
        mbv_remote_player::QueueOp::RemoveSlot { .. }
        | mbv_remote_player::QueueOp::RemoveSlots { .. }
        | mbv_remote_player::QueueOp::MoveSlot { .. }
        | mbv_remote_player::QueueOp::MoveSlots { .. }
        | mbv_remote_player::QueueOp::PlaySlot { .. }
        | mbv_remote_player::QueueOp::PlayQueue { .. }
        | mbv_remote_player::QueueOp::Clear
        | mbv_remote_player::QueueOp::SourceUpdate { .. }
        | mbv_remote_player::QueueOp::Refresh
        | mbv_remote_player::QueueOp::ApplyProgress { .. } => false,
    }
}
