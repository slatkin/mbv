//! Service runtimes that follow the Queue credentials of the packaged owner
//! (change `mbvd-queue-credentials`, design D3 step 5, D5).
//!
//! A ctrl handler holds the owner's credential set but not its runtimes, so it
//! records each kind whose credential changed. The event loop applies that
//! record here: it installs the runtime of a kind the queue now holds a
//! credential for, and drops the runtime of a kind it no longer holds.

use super::{DaemonLoop, DaemonRole};
use crate::DaemonOwnerContext;
use mbv_ctrl::QueueCredential;
use mbv_queue::ServiceKind;

impl DaemonLoop {
    /// Drop every credential whose kind has no slot left in the queue, then
    /// apply every Service runtime change the queue edits of this loop pass
    /// left behind. The loop calls it after each ctrl dispatch and each
    /// consumed or completed slot, so every queue mutation reaches the prune
    /// (design D3). A no-op on the Local role, whose runtimes follow its
    /// storage.
    pub(super) fn apply_service_runtimes(&mut self) {
        if self.role != DaemonRole::Packaged {
            return;
        }
        let owner = &mut self.owner;
        crate::prune_credentials_to_queue(
            &owner.core.queue,
            &mut owner.queue_credentials,
            &mut owner.service_runtimes,
        );
        for kind in self.owner.service_runtimes.take() {
            match kind {
                // The Emby runtime follows its stored setup, never a Queue
                // credential (design D5). Filesystem needs no Queue credential
                // and no Service runtime: the Owner's share registry follows
                // `[filesystem]` instead (task 5.1), so a credential change
                // leaves both kinds as they are.
                ServiceKind::Emby | ServiceKind::Filesystem => {}
                ServiceKind::Audiobookshelf => self.apply_audiobookshelf_runtime(),
                ServiceKind::Subsonic => self.apply_subsonic_runtime(),
            }
        }
    }

    /// The generation the live runtime of `kind` runs at, when the owner runs
    /// one.
    pub(super) fn service_runtime_generation(
        &self,
        kind: ServiceKind,
    ) -> Option<mbv_core::service_runtime::SetupGeneration> {
        match kind {
            ServiceKind::Emby => self.emby_runtime.as_ref().map(|runtime| runtime.generation),
            ServiceKind::Audiobookshelf => self
                .audiobookshelf_runtime
                .as_ref()
                .map(|runtime| runtime.generation),
            ServiceKind::Subsonic => self
                .subsonic_runtime
                .as_ref()
                .map(|runtime| runtime.generation),
            // The Owner runs no Filesystem runtime, so the kind has no
            // generation; its share registry is not a setup generation
            // (task 5.1).
            ServiceKind::Filesystem => None,
        }
    }

    /// Clear the runtime of `kind` and leave the queue alone (design D5a of
    /// `mbvd-queue-credentials`): a rejected credential keeps every slot, and
    /// each held slot of that kind is unplayable until an edit brings a valid
    /// credential. The task-4.1 drop functions also purge their slots, which is
    /// what a queue mutation wants and a rejection does not.
    pub(super) fn clear_service_runtime(&mut self, kind: ServiceKind) {
        match kind {
            // An Emby authentication failure is a reported failure that keeps
            // the runtime: the store never holds an Emby credential, so the
            // rejection path never reaches it (design D5). Filesystem holds no
            // credential either, so no rejection ever names it.
            ServiceKind::Emby | ServiceKind::Filesystem => {}
            ServiceKind::Audiobookshelf => {
                self.audiobookshelf_runtime = None;
                crate::install_daemon_audiobookshelf_context(&self.player, None, &self.merged_tx);
            }
            ServiceKind::Subsonic => {
                self.subsonic_runtime = None;
                crate::install_daemon_subsonic_context(&self.player, None, &self.merged_tx);
            }
        }
    }

    /// Install the Audiobookshelf runtime from the held credential, or drop it.
    /// The player's Audiobookshelf context follows the runtime either way.
    fn apply_audiobookshelf_runtime(&mut self) {
        let credential = self
            .owner
            .queue_credentials
            .get(ServiceKind::Audiobookshelf)
            .cloned();
        if let Some(QueueCredential::Audiobookshelf {
            server_url,
            api_key,
        }) = credential
        {
            let generation = self.owner.service_runtimes.next_generation(
                ServiceKind::Audiobookshelf,
                self.audiobookshelf_runtime
                    .as_ref()
                    .map(|runtime| runtime.generation),
            );
            let values = crate::AudiobookshelfRuntimeValues {
                setup: mbv_config::AudiobookshelfSetup::new(server_url),
                api_key,
            };
            crate::install_audiobookshelf_runtime(
                values,
                generation,
                &mut self.audiobookshelf_runtime,
            );
        } else {
            let mut context = DaemonOwnerContext {
                player: &self.player,
                client: &self.client,
                owner: &mut self.owner,
                shared_queue: &self.shared_queue,
                ctrl_clients: &self.ctrl_clients,
                merged_tx: &self.merged_tx,
                audiobookshelf: None,
                subsonic: self.subsonic_runtime.as_ref(),
                filesystem_share: self.filesystem_share.as_mut(),
            };
            if let Err(error) =
                crate::drop_audiobookshelf_runtime(&mut self.audiobookshelf_runtime, &mut context)
            {
                tracing::warn!(name: "daemon.audiobookshelf_runtime_drop.failed", target: "daemon", reason = ?error, "the Audiobookshelf runtime did not drop cleanly");
            }
        }
        crate::install_daemon_audiobookshelf_context(
            &self.player,
            self.audiobookshelf_runtime.as_ref(),
            &self.merged_tx,
        );
    }

    /// Install the Subsonic runtime from the held credential, or drop it. The
    /// player's Subsonic context follows the runtime either way.
    fn apply_subsonic_runtime(&mut self) {
        let credential = self
            .owner
            .queue_credentials
            .get(ServiceKind::Subsonic)
            .cloned();
        if let Some(QueueCredential::Subsonic {
            server_url,
            username,
            token,
            salt,
        }) = credential
        {
            let generation = self.owner.service_runtimes.next_generation(
                ServiceKind::Subsonic,
                self.subsonic_runtime
                    .as_ref()
                    .map(|runtime| runtime.generation),
            );
            let values = crate::SubsonicRuntimeValues {
                setup: mbv_config::SubsonicSetup::new(server_url, username),
                auth: mbv_subsonic::SubsonicAuth::Token {
                    token: token.as_str().to_string(),
                    salt: salt.as_str().to_string(),
                },
            };
            crate::install_subsonic_runtime(values, generation, &mut self.subsonic_runtime);
        } else {
            let mut context = DaemonOwnerContext {
                player: &self.player,
                client: &self.client,
                owner: &mut self.owner,
                shared_queue: &self.shared_queue,
                ctrl_clients: &self.ctrl_clients,
                merged_tx: &self.merged_tx,
                audiobookshelf: self.audiobookshelf_runtime.as_ref(),
                subsonic: None,
                filesystem_share: self.filesystem_share.as_mut(),
            };
            if let Err(error) =
                crate::drop_subsonic_runtime(&mut self.subsonic_runtime, &mut context)
            {
                tracing::warn!(name: "daemon.subsonic_runtime_drop.failed", target: "daemon", reason = ?error, "the Subsonic runtime did not drop cleanly");
            }
        }
        crate::install_daemon_subsonic_context(
            &self.player,
            self.subsonic_runtime.as_ref(),
            &self.merged_tx,
        );
    }
}
