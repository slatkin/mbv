use super::{
    AudiobookshelfOwnerContext, DaemonEvent, DaemonOwnerContext, DaemonPlayerOwner,
    EmbyOwnerContext, SubsonicOwnerContext, broadcast_queue_state, submit_queue_slots_for_replace,
};
use mbv_config::EmbySetup;
use mbv_ctrl::ServiceSetupRejection;
use mbv_player::{Player, PlayerOwnerState};
use mbv_queue::ExecSlot;
use mbv_queue::QueueSource;
use mbv_queue::{PlaybackQueue, QueueItem};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const EMBY_REPLACEMENT_FINALIZE_HARD_BOUND: Duration = Duration::from_secs(5);
pub const ABS_REPLACEMENT_FINALIZE_HARD_BOUND: Duration = Duration::from_secs(5);
const SUBSONIC_REPLACEMENT_FINALIZE_HARD_BOUND: Duration = Duration::from_secs(5);

fn normalized_server_url(url: &str) -> String {
    url.trim().trim_end_matches('/').to_string()
}

fn same_server(old: &EmbyOwnerContext, new_setup: &EmbySetup) -> bool {
    normalized_server_url(&old.client.lock().unwrap().config.server_url)
        == normalized_server_url(&new_setup.server_url)
}

pub(crate) fn remaining(deadline: Instant) -> Duration {
    deadline.saturating_duration_since(Instant::now())
}

fn stop_old_emby_run(player: &Player) -> bool {
    let deadline = Instant::now() + EMBY_REPLACEMENT_FINALIZE_HARD_BOUND;
    player.stop_for_shutdown(remaining(deadline));
    player.join_or_timeout(remaining(deadline));
    !player.status.lock().unwrap().active
}

/// Drop slots matching `drop` from the canonical queue, retaining the active
/// slot only if it survived. Returns the retained items and whether the purge
/// removed anything: a purge that removed nothing must not resubmit the
/// retained queue, which restarts the live run (add-subsonic-service review).
fn purge_queue(
    queue: &mut PlaybackQueue,
    drop: impl Fn(&QueueItem) -> bool,
) -> (Vec<ExecSlot>, bool) {
    let active = queue.active_slot_id();
    let retained: Vec<_> = queue
        .slot_pairs()
        .into_iter()
        .filter(|slot| !drop(&slot.item))
        .collect();
    if retained.len() == queue.len() {
        return (retained, false);
    }
    let active = active.filter(|id| retained.iter().any(|slot| slot.slot_id == *id));
    *queue = PlaybackQueue::from_slot_items(
        retained
            .iter()
            .map(|slot| (slot.slot_id, slot.item.clone()))
            .collect(),
        active,
        queue.revision_mint(),
    );
    (retained, true)
}

fn update_player_queue(
    player: &Player,
    items: Vec<ExecSlot>,
    active_index: Option<usize>,
    client: &Arc<Mutex<mbv_emby::EmbyClient>>,
) {
    let Some(active_index) = active_index else {
        return;
    };
    if items.is_empty() {
        player.stop();
        return;
    }
    let _ = submit_queue_slots_for_replace(player, items, active_index, None, client);
}

pub(super) fn reconcile_packaged_emby(
    requested_revision: u64,
    current: &mut Option<EmbyOwnerContext>,
    ws_send_tx: &mut Option<mbv_ws::WsSender>,
    merged_tx: &std::sync::mpsc::Sender<DaemonEvent>,
    direct_commands: &[String],
    audio_only: bool,
    ctx: &mut DaemonOwnerContext<'_>,
) -> Result<(), ServiceSetupRejection> {
    let DaemonPlayerOwner {
        core:
            PlayerOwnerState {
                queue,
                source,
                transitions,
                ..
            },
        ..
    } = &mut *ctx.owner;
    let owner_config = mbv_config::load_config().map_err(|error| {
        tracing::warn!(name: "daemon.owner_config_load.failed", target: "daemon", error = %error, "failed to load owner config during reconciliation");
        ServiceSetupRejection::StorageUnavailable
    })?;
    let setup = owner_config
        .emby_setup
        .as_ref()
        .ok_or(ServiceSetupRejection::StorageUnavailable)?;
    if setup.revision != requested_revision {
        return Err(ServiceSetupRejection::RevisionMismatch);
    }
    let next = EmbyOwnerContext::from_packaged_storage_result(&owner_config).map_err(|error| {
        tracing::warn!(name: "daemon.emby_context_load.failed", target: "daemon", error = %error, "failed to load Emby owner context");
        ServiceSetupRejection::StorageUnavailable
    })?;

    let is_replacement = current.as_ref().is_some_and(|old| !same_server(old, setup));
    if is_replacement {
        let active_old_emby = queue
            .active_slot()
            .is_some_and(|slot| matches!(slot.item, QueueItem::Emby(_)));
        if active_old_emby && !stop_old_emby_run(ctx.player) {
            return Err(ServiceSetupRejection::TransitionRejected);
        }
        let (items, _) = purge_queue(queue, |item| matches!(item, QueueItem::Emby(_)));
        let active_index = queue.active_index();
        *source = if items.is_empty() {
            QueueSource::Unknown
        } else {
            source.clone()
        };
        *ctx.shared_queue.queue.lock().unwrap() = queue.clone();
        *ctx.shared_queue.source.lock().unwrap() = source.clone();
        // Purging a service's slots interrupts any slot jump; a reset here
        // cannot strand a queued-transition origin (see daemon_ws).
        transitions.reset();
        broadcast_queue_state(
            ctx.ctrl_clients,
            ctx.player,
            ctx.shared_queue,
            queue,
            source,
            transitions,
            None,
        );
        *ctx.client.lock().unwrap() = next.client.lock().unwrap().clone();
        update_player_queue(ctx.player, items, active_index, ctx.client);
    } else {
        *ctx.client.lock().unwrap() = next.client.lock().unwrap().clone();
    }

    let generation = current
        .as_ref()
        .map(|old| mbv_core::service_runtime::SetupGeneration::new(old.generation.value() + 1))
        .unwrap_or_default();
    let mut next = next;
    next.generation = generation;
    next.revision = requested_revision;
    *current = Some(next.clone());

    if let Some(previous_ws) = ws_send_tx.take() {
        previous_ws.shutdown();
    }
    let (ws_tx, ws_rx) = std::sync::mpsc::channel();
    let ws_sender = mbv_ws::start(next.client.lock().unwrap().ws_url(), ws_tx);
    *ws_send_tx = Some(ws_sender.clone());
    ctx.player.update_emby_runtime(
        setup.server_url.clone(),
        next.client.lock().unwrap().token.clone(),
        ws_sender.clone(),
    );
    std::thread::spawn({
        let direct_commands = direct_commands.to_vec();
        let next_client = next.client.lock().unwrap().clone();
        move || next_client.register_capabilities_with_options(&direct_commands, audio_only)
    });
    let merged_tx = merged_tx.clone();
    std::thread::spawn(move || {
        for event in ws_rx {
            let _ = merged_tx.send(DaemonEvent::Ws { generation, event });
        }
    });
    let _ = ws_sender.send_text("{\"MessageType\":\"KeepAlive\"}".to_string());
    Ok(())
}

/// Reconcile owner-local Audiobookshelf state by rereading owner storage.
/// A removal (no persisted setup) finalizes any live active Audiobookshelf
/// session, purges Audiobookshelf Bound slots, and resumes the retained
/// queue before dropping the context. A replacement with a different server
/// finalizes and purges before installing the new context. A matching
/// revision installs a fresh context with an advanced generation; a
/// mismatched revision or unreadable storage rejects without changing the
/// runtime.
pub(super) fn reconcile_packaged_audiobookshelf(
    requested_revision: u64,
    current: &mut Option<AudiobookshelfOwnerContext>,
    ctx: &mut DaemonOwnerContext<'_>,
) -> Result<(), ServiceSetupRejection> {
    let DaemonPlayerOwner {
        core:
            PlayerOwnerState {
                queue,
                source,
                transitions,
                ..
            },
        ..
    } = &mut *ctx.owner;
    let owner_config = mbv_config::load_config().map_err(|error| {
        tracing::warn!(name: "daemon.owner_config_load.failed", target: "daemon", error = %error, "failed to load owner config during reconciliation");
        ServiceSetupRejection::StorageUnavailable
    })?;
    let Some(setup) = owner_config.audiobookshelf_setup.as_ref() else {
        if !finalize_active_audiobookshelf(ctx.player, queue) {
            return Err(ServiceSetupRejection::TransitionRejected);
        }
        let (items, _) = purge_queue(queue, QueueItem::is_audiobookshelf);
        let active_index = queue.active_index();
        *source = if items.is_empty() {
            QueueSource::Unknown
        } else {
            source.clone()
        };
        *ctx.shared_queue.queue.lock().unwrap() = queue.clone();
        *ctx.shared_queue.source.lock().unwrap() = source.clone();
        // Purging a service's slots interrupts any slot jump; a reset here
        // cannot strand a queued-transition origin (see daemon_ws).
        transitions.reset();
        broadcast_queue_state(
            ctx.ctrl_clients,
            ctx.player,
            ctx.shared_queue,
            queue,
            source,
            transitions,
            None,
        );
        update_player_queue(ctx.player, items, active_index, ctx.client);
        *current = None;
        return Ok(());
    };
    if setup.revision != requested_revision {
        return Err(ServiceSetupRejection::RevisionMismatch);
    }
    let next = AudiobookshelfOwnerContext::from_packaged_storage_result(&owner_config).map_err(
        |error| {
            tracing::warn!(name: "daemon.audiobookshelf_context_load.failed", target: "daemon", error = %error, "failed to load Audiobookshelf owner context");
            ServiceSetupRejection::StorageUnavailable
        },
    )?;
    let is_replacement = current
        .as_ref()
        .is_some_and(|old| !same_audiobookshelf_server(old, setup));
    if is_replacement {
        if !finalize_active_audiobookshelf(ctx.player, queue) {
            return Err(ServiceSetupRejection::TransitionRejected);
        }
        let (items, _) = purge_queue(queue, QueueItem::is_audiobookshelf);
        let active_index = queue.active_index();
        *source = if items.is_empty() {
            QueueSource::Unknown
        } else {
            source.clone()
        };
        *ctx.shared_queue.queue.lock().unwrap() = queue.clone();
        *ctx.shared_queue.source.lock().unwrap() = source.clone();
        // Purging a service's slots interrupts any slot jump; a reset here
        // cannot strand a queued-transition origin (see daemon_ws).
        transitions.reset();
        broadcast_queue_state(
            ctx.ctrl_clients,
            ctx.player,
            ctx.shared_queue,
            queue,
            source,
            transitions,
            None,
        );
        update_player_queue(ctx.player, items, active_index, ctx.client);
    }
    let generation = current
        .as_ref()
        .map(|old| mbv_core::service_runtime::SetupGeneration::new(old.generation.value() + 1))
        .unwrap_or_default();
    let mut next = next;
    next.generation = generation;
    *current = Some(next);
    Ok(())
}

fn same_audiobookshelf_server(
    old: &AudiobookshelfOwnerContext,
    new_setup: &mbv_config::AudiobookshelfSetup,
) -> bool {
    normalized_server_url(&old.setup.server_url) == normalized_server_url(&new_setup.server_url)
}

/// Reconcile owner-local Subsonic state by rereading owner storage. A removal
/// (no persisted setup) stops an active Subsonic item, purges Subsonic Bound
/// slots, publishes the retained queue, then drops the context; the
/// capability stays advertised, so a later first setup still arrives. A
/// replacement with a different server stops and purges the same way before
/// installing the new context. A matching revision installs a fresh context
/// with an advanced generation; a mismatched revision or unreadable storage
/// rejects without changing the runtime. The context also gates item
/// admission (add-subsonic-service design D10).
pub(super) fn reconcile_packaged_subsonic(
    requested_revision: u64,
    current: &mut Option<SubsonicOwnerContext>,
    ctx: &mut DaemonOwnerContext<'_>,
) -> Result<(), ServiceSetupRejection> {
    // `output` binds in the same destructure as the core fields: a later
    // `ctx.owner.output` access would conflict with the live field borrows
    // above (borrow checker).
    let DaemonPlayerOwner {
        core:
            PlayerOwnerState {
                queue,
                source,
                transitions,
                ..
            },
        output,
        ..
    } = &mut *ctx.owner;
    let owner_config = mbv_config::load_config().map_err(|error| {
        tracing::warn!(name: "daemon.owner_config_load.failed", target: "daemon", error = %error, "failed to load owner config during reconciliation");
        ServiceSetupRejection::StorageUnavailable
    })?;
    let Some(setup) = owner_config.subsonic_setup.as_ref() else {
        if !finalize_active_subsonic(ctx.player, output, queue, ctx.ctrl_clients) {
            return Err(ServiceSetupRejection::TransitionRejected);
        }
        let (items, purged) = purge_queue(queue, QueueItem::is_subsonic);
        let active_index = queue.active_index();
        *source = if items.is_empty() {
            QueueSource::Unknown
        } else {
            source.clone()
        };
        *ctx.shared_queue.queue.lock().unwrap() = queue.clone();
        *ctx.shared_queue.source.lock().unwrap() = source.clone();
        // Purging a service's slots interrupts any slot jump; a reset here
        // cannot strand a queued-transition origin (see daemon_ws).
        transitions.reset();
        broadcast_queue_state(
            ctx.ctrl_clients,
            ctx.player,
            ctx.shared_queue,
            queue,
            source,
            transitions,
            None,
        );
        // Resubmitting the retained queue stops and reloads the live run even
        // when the purge removed nothing, so skip it when every slot survived
        // (add-subsonic-service review): the player's queue did not change.
        if purged {
            update_player_queue(ctx.player, items, active_index, ctx.client);
        }
        *current = None;
        return Ok(());
    };
    if setup.revision != requested_revision {
        return Err(ServiceSetupRejection::RevisionMismatch);
    }
    let next = SubsonicOwnerContext::from_packaged_storage_result(&owner_config).map_err(
        |error| {
            tracing::warn!(name: "daemon.subsonic_context_load.failed", target: "daemon", error = %error, "failed to load Subsonic owner context");
            ServiceSetupRejection::StorageUnavailable
        },
    )?;
    let is_replacement = current
        .as_ref()
        .is_some_and(|old| !same_subsonic_server(old, setup));
    if is_replacement {
        if !finalize_active_subsonic(ctx.player, output, queue, ctx.ctrl_clients) {
            return Err(ServiceSetupRejection::TransitionRejected);
        }
        let (items, purged) = purge_queue(queue, QueueItem::is_subsonic);
        let active_index = queue.active_index();
        *source = if items.is_empty() {
            QueueSource::Unknown
        } else {
            source.clone()
        };
        *ctx.shared_queue.queue.lock().unwrap() = queue.clone();
        *ctx.shared_queue.source.lock().unwrap() = source.clone();
        // Purging a service's slots interrupts any slot jump; a reset here
        // cannot strand a queued-transition origin (see daemon_ws).
        transitions.reset();
        broadcast_queue_state(
            ctx.ctrl_clients,
            ctx.player,
            ctx.shared_queue,
            queue,
            source,
            transitions,
            None,
        );
        // Resubmitting the retained queue stops and reloads the live run even
        // when the purge removed nothing, so skip it when every slot survived
        // (add-subsonic-service review): the player's queue did not change.
        if purged {
            update_player_queue(ctx.player, items, active_index, ctx.client);
        }
    }
    let generation = current
        .as_ref()
        .map(|old| mbv_core::service_runtime::SetupGeneration::new(old.generation.value() + 1))
        .unwrap_or_default();
    let mut next = next;
    next.generation = generation;
    *current = Some(next);
    Ok(())
}

fn same_subsonic_server(old: &SubsonicOwnerContext, new_setup: &mbv_config::SubsonicSetup) -> bool {
    normalized_server_url(&old.setup.server_url) == normalized_server_url(&new_setup.server_url)
}

/// Finalize any live active Audiobookshelf session within the teardown budget
/// before its owner context is dropped or replaced. Reuses the player's
/// existing shutdown coordination point, mirroring Emby replacement.
fn finalize_active_audiobookshelf(player: &Player, queue: &PlaybackQueue) -> bool {
    let active_is_audiobookshelf = queue
        .active_slot()
        .is_some_and(|slot| slot.item.is_audiobookshelf());
    if !active_is_audiobookshelf {
        return true;
    }
    let deadline = Instant::now() + ABS_REPLACEMENT_FINALIZE_HARD_BOUND;
    player.stop_for_shutdown(remaining(deadline));
    player.join_or_timeout(remaining(deadline));
    !player.status.lock().unwrap().active
}

/// Finalize any live active Subsonic item within the teardown budget before
/// its owner context is dropped or replaced, as
/// [`finalize_active_audiobookshelf`] does for Audiobookshelf.
///
/// A Subsonic track loaded on a remote output plays through that output's
/// device (cast-owner-output design D4), so the local stop above ends only
/// the Local arm. The active output's own media stop — the receiver's, or an
/// Emby Session device's — ends the loaded track before its slot is purged
/// (add-subsonic-service review). `LoadedItemOnly` keeps the scope to the
/// Owner's own load: this is a service teardown, not a user stop.
fn finalize_active_subsonic(
    player: &Player,
    output: &mut crate::cast::PlaybackOutput,
    queue: &PlaybackQueue,
    ctrl_clients: &crate::ctrl::ClientRegistry,
) -> bool {
    let active_is_subsonic = queue
        .active_slot()
        .is_some_and(|slot| slot.item.is_subsonic());
    if !active_is_subsonic {
        return true;
    }
    let deadline = Instant::now() + SUBSONIC_REPLACEMENT_FINALIZE_HARD_BOUND;
    player.stop_for_shutdown(remaining(deadline));
    player.join_or_timeout(remaining(deadline));
    crate::cast::stop_active_output(
        player,
        output,
        queue,
        ctrl_clients,
        crate::cast::StopScope::LoadedItemOnly,
    );
    !player.status.lock().unwrap().active
}

#[cfg(test)]
mod tests {
    use super::purge_queue;
    use mbv_queue::{PlaybackQueue, QueueItem, QueueRevisionMint};
    use std::sync::Arc;

    /// Contract: a purge that removed nothing keeps the queue revision and
    /// reports it (add-subsonic-service review): the caller skips the player
    /// resubmission on that report.
    #[test]
    fn purge_that_removes_nothing_keeps_the_queue_revision() {
        let mint = Arc::new(QueueRevisionMint::default());
        let mut queue = PlaybackQueue::from_queue_items(
            vec![QueueItem::Emby(Box::new(crate::tests::item(
                "keep", "Audio", "Audio",
            )))],
            Some(0),
            mint,
        );
        let revision = queue.revision();

        let (_, removed) = purge_queue(&mut queue, |_| false);

        assert_eq!(queue.revision(), revision);
        assert!(!removed);
    }

    /// Contract: a purge that dropped slots reports it (add-subsonic-service
    /// review): the caller resubmits the retained queue on that report.
    #[test]
    fn purge_that_removes_slots_reports_it() {
        let mint = Arc::new(QueueRevisionMint::default());
        let mut queue = PlaybackQueue::from_queue_items(
            vec![
                QueueItem::Emby(Box::new(crate::tests::item("keep", "Audio", "Audio"))),
                crate::tests::subsonic_qi("drop"),
            ],
            Some(0),
            mint,
        );

        let (items, removed) = purge_queue(&mut queue, QueueItem::is_subsonic);

        assert!(removed);
        assert_eq!(items.len(), 1);
    }
}
