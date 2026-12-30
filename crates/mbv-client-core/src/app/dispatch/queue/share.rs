//! The Filesystem share a Client gets before it sends tracks to another Player
//! owner (change `add-filesystem-service`, design D10).
//!
//! A Player owner on the machine that holds a file plays it from disk; a peer
//! on another machine can only fetch it from the listener this machine's
//! per-user Owner binds. So every submission that leaves for another owner
//! first asks the local Owner to share the tracks whose files this machine
//! holds, naming the address of this Client's own connection to that owner, and
//! carries each share in place of the item's earlier one. An item of another
//! origin keeps the share it has. A share URL carries a token, so nothing here
//! logs one.

use std::time::Duration;

use mbv_ctrl::FilesystemTrackRef;
use mbv_queue::{FilesystemQueueItem, QueueItem};
use mbv_remote_player::QueueOp;

use super::queue_op::{AnswerWait, PumpedAnswer, QUEUE_OP_ANSWER_BOUND, ShareRefusal};
use super::{App, QueueLink};
use crate::app::dispatch::notify::ToastSeverity;
use crate::app::music::filesystem::this_machine;

/// Why the Client sent no Filesystem track to another Player owner (design
/// D10): the target received nothing, and the user heard which track it was.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app) enum ShareFailure {
    /// This Client holds no link to its local Owner, so nothing can be shared.
    NoLocalOwner,
    /// The local Owner does not advertise `filesystem-share`: packaged `mbvd`,
    /// or an Owner that predates the Filesystem Service.
    NoCapability,
    /// The local Owner refused one track: its file is outside every folder, is
    /// not a readable audio file, or the Service is disabled.
    Refused(ShareRefusal),
    /// The local Owner did not answer within the bound.
    NoAnswer,
}

impl App {
    /// Share the Filesystem tracks this machine holds among the items of a
    /// Replace or an Append, so the owner `link` names can play them (design
    /// D10). The shares replace any earlier ones: an item that came back
    /// through Take, or that sits in a peer's queue, carries a token that can be
    /// dead and an address that can be wrong for this target.
    ///
    /// Returns `Ok` for an edit that carries no Filesystem track of this
    /// machine. On a refusal, a missing `filesystem-share`, or no answer the
    /// user hears which track could not be shared and the caller sends nothing.
    pub(in crate::app) fn share_filesystem_items(
        &mut self,
        op: &mut QueueOp,
        link: QueueLink,
    ) -> Result<(), ShareFailure> {
        let tracks = op_tracks(op, this_machine());
        let bound = share_answer_bound(tracks.len());
        self.share_tracks(tracks, link, bound)
    }

    /// Test seam: `bound` is injectable so a test can force the timeout with no
    /// real sleep.
    #[cfg(test)]
    pub(in crate::app) fn share_filesystem_items_with_bound(
        &mut self,
        op: &mut QueueOp,
        link: QueueLink,
        bound: Duration,
    ) -> Result<(), ShareFailure> {
        let tracks = op_tracks(op, this_machine());
        self.share_tracks(tracks, link, bound)
    }

    /// The share step of a submission that is not a [`QueueOp`] yet: the cold
    /// start of a queue play builds its own replacement (design D10).
    pub(in crate::app) fn share_filesystem_slot_items<'a>(
        &mut self,
        items: impl IntoIterator<Item = &'a mut QueueItem>,
        link: QueueLink,
    ) -> Result<(), ShareFailure> {
        let tracks = items_of_this_machine(items, this_machine());
        let bound = share_answer_bound(tracks.len());
        self.share_tracks(tracks, link, bound)
    }

    /// Ask the local Owner to share each of `tracks` for the address `link`'s
    /// owner is reached from, then put the shares into the items in request
    /// order.
    fn share_tracks(
        &mut self,
        tracks: Vec<&mut FilesystemQueueItem>,
        link: QueueLink,
        bound: Duration,
    ) -> Result<(), ShareFailure> {
        if tracks.is_empty() {
            return Ok(());
        }
        match self.request_shares(&tracks, link, bound) {
            Ok(shares) => {
                for (track, share) in tracks.into_iter().zip(shares) {
                    track.share = Some(share);
                }
                Ok(())
            }
            Err(failure) => {
                self.report_share_failure(&failure, &tracks);
                Err(failure)
            }
        }
    }

    /// Send one share request for `tracks` to the local Owner and pump its
    /// answer, in request order.
    fn request_shares(
        &mut self,
        tracks: &[&mut FilesystemQueueItem],
        link: QueueLink,
        bound: Duration,
    ) -> Result<Vec<mbv_queue::FilesystemShare>, ShareFailure> {
        let request: Vec<FilesystemTrackRef> = tracks
            .iter()
            .map(|track| FilesystemTrackRef {
                library: track.library.clone(),
                path: track.path.clone(),
            })
            .collect();
        let addr = self.queue_owner_player(link).remote().local_ip();
        let owner = self
            .local_owner_link()
            .ok_or(ShareFailure::NoLocalOwner)?
            .remote();
        if !owner.supports_filesystem_share() {
            return Err(ShareFailure::NoCapability);
        }
        let op = owner.share_filesystem_tracks(addr, request).map_err(|error| {
            tracing::warn!(name: "queue.share.send_failed", target: "queue", error = %error, tracks = tracks.len(), "the Filesystem share request did not reach the local Owner");
            ShareFailure::NoAnswer
        })?;
        tracing::info!(name: "queue.share.requested", target: "queue", tracks = tracks.len(), addr = %addr, "asked the local Owner to share Filesystem tracks for another Player owner");
        match self.pump_owner_answer(QueueLink::Local, AnswerWait::Share(op), bound) {
            PumpedAnswer::Shared(shares) => Ok(shares),
            PumpedAnswer::Refused(Some(refusal)) => Err(ShareFailure::Refused(refusal)),
            // A share wait ends on a share answer only: every other outcome
            // means no share arrived.
            PumpedAnswer::Refused(None) | PumpedAnswer::Applied | PumpedAnswer::NoAnswer => {
                Err(ShareFailure::NoAnswer)
            }
        }
    }

    /// Tell the user which Filesystem track could not be shared, and why.
    fn report_share_failure(
        &mut self,
        failure: &ShareFailure,
        tracks: &[&mut FilesystemQueueItem],
    ) {
        if let ShareFailure::Refused(refusal) = failure {
            tracing::warn!(name: "queue.share.refused", target: "queue", library = %refusal.library, path = %refusal.path, reason = ?refusal.reason, "the local Owner refused a Filesystem track; the Client sent nothing to the target owner");
        }
        let title = match failure {
            ShareFailure::Refused(refusal) => refused_title(tracks, refusal),
            ShareFailure::NoLocalOwner | ShareFailure::NoCapability | ShareFailure::NoAnswer => {
                tracks
                    .first()
                    .map_or_else(Default::default, |track| track.title.clone())
            }
        };
        let message = match failure {
            ShareFailure::Refused(_) => format!("Couldn't share \"{title}\" with the peer"),
            ShareFailure::NoLocalOwner => {
                format!("Couldn't share \"{title}\": the local Owner is not connected")
            }
            ShareFailure::NoCapability => format!(
                "Couldn't share \"{title}\": the local Owner cannot share Filesystem tracks"
            ),
            ShareFailure::NoAnswer => {
                format!("Couldn't share \"{title}\": the local Owner did not answer")
            }
        };
        self.flash(message, ToastSeverity::Error);
    }
}

/// The answer time one Filesystem track adds to a share request. The Owner
/// canonicalizes the folder and the file, then stats and opens the file, on its
/// main loop before it answers; 10 ms covers those few metadata calls on a
/// network mount (about 2 to 3 ms each), and a local disk finishes them far sooner.
const SHARE_ANSWER_PER_TRACK: Duration = Duration::from_millis(10);

/// How long one share request waits for the local Owner's answer for
/// `track_count` tracks: [`QUEUE_OP_ANSWER_BOUND`] plus
/// [`SHARE_ANSWER_PER_TRACK`] for each track (PR 1174 review). The base covers
/// a small request, as it does for a queue edit.
fn share_answer_bound(track_count: usize) -> Duration {
    let tracks = u32::try_from(track_count).unwrap_or(u32::MAX);
    QUEUE_OP_ANSWER_BOUND + SHARE_ANSWER_PER_TRACK.saturating_mul(tracks)
}

/// The Filesystem tracks of a Replace or an Append whose file this machine
/// holds: the items the Client shares before the edit leaves (design D10). An
/// item of another origin keeps the share it has, so it is left out.
fn op_tracks<'a>(op: &'a mut QueueOp, this_machine: &str) -> Vec<&'a mut FilesystemQueueItem> {
    match op {
        QueueOp::Replace { items, .. } => {
            items_of_this_machine(items.iter_mut().map(|slot| &mut slot.item), this_machine)
        }
        QueueOp::Append { items, .. } => items_of_this_machine(items.iter_mut(), this_machine),
        QueueOp::RemoveSlot { .. }
        | QueueOp::RemoveSlots { .. }
        | QueueOp::MoveSlot { .. }
        | QueueOp::MoveSlots { .. }
        | QueueOp::PlaySlot { .. }
        | QueueOp::PlayQueue { .. }
        | QueueOp::Clear
        | QueueOp::SourceUpdate { .. }
        | QueueOp::Refresh
        | QueueOp::ApplyProgress { .. } => Vec::new(),
    }
}

/// The items of `items` that hold a Filesystem track of this machine.
fn items_of_this_machine<'a>(
    items: impl IntoIterator<Item = &'a mut QueueItem>,
    this_machine: &str,
) -> Vec<&'a mut FilesystemQueueItem> {
    items
        .into_iter()
        .filter_map(|item| match item {
            QueueItem::Filesystem(track) if track.origin == this_machine => Some(track.as_mut()),
            _ => None,
        })
        .collect()
}

/// The title of the track a share request was refused for, or its path when
/// the request names a track this submission does not hold.
fn refused_title(tracks: &[&mut FilesystemQueueItem], refusal: &ShareRefusal) -> String {
    tracks
        .iter()
        .find(|track| track.library == refusal.library && track.path == refusal.path)
        .map_or_else(|| refusal.path.clone(), |track| track.title.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Contract (PR 1174 review; design D10): a share request waits longer for
    /// a large batch than for a small one, and never less than the queue-edit
    /// base.
    #[test]
    fn the_share_answer_bound_grows_with_the_track_count_from_the_base() {
        assert_eq!(share_answer_bound(0), QUEUE_OP_ANSWER_BOUND);
        assert!(share_answer_bound(500) > share_answer_bound(100));
    }
}
