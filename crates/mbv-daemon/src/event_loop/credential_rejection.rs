//! What the packaged owner does when a Service explicitly rejects the Queue
//! credential it presented (change `mbvd-queue-credentials`, design D5a).
//!
//! No daemon-side credential-rejection path existed before this change: every
//! failure was logged and ignored. The owner now reports the kind, keeps the
//! queue and its slots, drops that kind's runtime, and forgets the credential,
//! so the next edit that adds an item of that kind must carry a valid one. A
//! transient failure reports nothing and keeps the credential.

use super::EventOutcome;
use super::{DaemonLoop, DaemonRole};
use mbv_ctrl::CtrlEvent;
use mbv_queue::ServiceKind;

impl DaemonLoop {
    /// Report Emby's explicit rejection of the credential a lookup presented
    /// (design D5a). A transient lookup failure keeps the credential.
    pub(super) fn report_emby_lookup_rejection(&self, error: &crate::DaemonLibError) {
        if crate::is_emby_rejection(error) {
            crate::send_credential_rejection(&self.merged_tx, ServiceKind::Emby);
        }
    }

    /// `DaemonEvent::ServiceCredentialRejected`: report and drop the rejected
    /// credential of `kind`. The Local owner keeps its own storage, so it
    /// ignores the event.
    pub(super) fn handle_service_credential_rejected(&mut self, kind: ServiceKind) -> EventOutcome {
        if self.role != DaemonRole::Packaged {
            return EventOutcome::CONTINUE;
        }
        tracing::warn!(
            name: "daemon.service_credential.rejected",
            target: "daemon",
            kind = ?kind,
            "a Service rejected the credential the queue holds"
        );
        // The report names the kind only: never a value (design D9).
        crate::broadcast(
            &self.ctrl_clients,
            &CtrlEvent::CommandRejected(crate::rejected_credential_report(kind)),
        );
        // The queue keeps every slot; only the credential and its runtime go.
        // A later edit that adds an item of that kind must carry a valid
        // credential, and its install advances the generation past the rejected
        // one, so in-flight work from the rejected credential cannot change the
        // new runtime.
        let live = self.service_runtime_generation(kind);
        self.owner.service_runtimes.next_generation(kind, live);
        self.owner.queue_credentials.remove(kind);
        self.clear_service_runtime(kind);
        EventOutcome::CONTINUE
    }
}
