//! The pure half of the Owner attach-refusal handling: what an attach
//! refusal means for a Client.
//!
//! The wait for a shutting-down Owner lives with each Client's own run loop.
//! [`follow_up`] is pure over the error so the mapping is unit-testable
//! without `process::exit` (design D6).

use mbv_remote_player::RemotePlayerError;

/// What a Client does about an attach refusal.
#[derive(Debug, PartialEq, Eq)]
pub enum FollowUp {
    /// The old Owner is shutting down. Wait for it to exit, then attach.
    WaitForOwnerExit,
    /// Another Client already holds the Owner. Refuse.
    RefuseSecondTerminal,
    /// Anything else. Report the error.
    Other,
}

pub fn follow_up(error: &RemotePlayerError) -> FollowUp {
    if error.is_owner_shutting_down() {
        return FollowUp::WaitForOwnerExit;
    }
    if error.is_exclusive_owner() {
        return FollowUp::RefuseSecondTerminal;
    }
    FollowUp::Other
}
