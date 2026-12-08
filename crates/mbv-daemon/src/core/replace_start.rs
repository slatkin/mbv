//! The start of a replaced queue on packaged `mbvd` (change
//! `mbvd-queue-credentials`, design D3 step 5).
//!
//! A ctrl handler replaces the queue but cannot install the Service runtimes
//! the edit's Queue credentials stage: the event loop owns those. The handler
//! therefore records the start here, and the loop runs it once the runtimes are
//! installed, so the first play after a credential arrives uses it.

use crate::ctrl::CtrlClientId;
use mbv_ctrl::QueueOpId;

/// The start a queue replacement defers until its Service runtimes are
/// installed: the output it starts on, the slot it starts, and the queue op
/// whose answer follows it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PendingReplaceStart {
    /// The client whose queue op the start serves, so the broadcast the start
    /// publishes leaves it out (its op answer carries the state instead).
    pub(crate) except_op_client: Option<CtrlClientId>,
    /// The cursor the installed queue starts at.
    pub(crate) next_cursor: usize,
    /// The start slot's one-time position override.
    pub(crate) start_position_secs: Option<f64>,
    /// The op the replacement carries. Its answer is built after the start, so
    /// the client sees the state the start left.
    pub(crate) op: Option<QueueOpId>,
}
