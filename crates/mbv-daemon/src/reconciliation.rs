use super::{
    AudiobookshelfOwnerContext, DaemonEvent, DaemonOwnerContext, DaemonPlayerOwner,
    EmbyOwnerContext, SubsonicOwnerContext, broadcast_queue_state, submit_queue_slots_for_replace,
};
use mbv_config::{AudiobookshelfSetup, SubsonicSetup};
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

/// The setup one Emby runtime install needs: the server, the account, its
/// token, and the setup revision the values came from. A Queue credential
/// installs through the same values as a local setup does.
pub(super) struct EmbyRuntimeValues {
    pub server_url: String,
    pub user_id: String,
    pub token: String,
    pub revision: u64,
}

/// The setup and API key one Audiobookshelf runtime install needs. The
/// packaged role fills the key from a Queue credential, the Local role from its
/// Service secret.
pub(super) struct AudiobookshelfRuntimeValues {
    pub setup: AudiobookshelfSetup,
    pub api_key: mbv_ctrl::ServiceSecret,
}

/// The setup and auth one Subsonic runtime install needs. The packaged role
/// fills the auth from a Queue credential's token and salt, the Local role from
/// its Service password.
pub(super) struct SubsonicRuntimeValues {
    pub setup: SubsonicSetup,
    pub auth: mbv_subsonic::SubsonicAuth,
}

impl EmbyRuntimeValues {
    /// Point `client` at these values' server and account, with their token.
    pub(super) fn apply_to(&self, client: &mut mbv_emby::EmbyClient) {
        client.config.server_url.clone_from(&self.server_url);
        client.user_id.clone_from(&self.user_id);
        client.token.clone_from(&self.token);
    }
}

pub(crate) fn remaining(deadline: Instant) -> Duration {
    deadline.saturating_duration_since(Instant::now())
}

/// The generation the next install uses: it advances the generation of the
/// runtime it replaces, so work started by an earlier credential is ignored.
fn next_generation(
    current: Option<mbv_core::service_runtime::SetupGeneration>,
) -> mbv_core::service_runtime::SetupGeneration {
    current
        .map(mbv_core::service_runtime::SetupGeneration::next)
        .unwrap_or_default()
}

/// The owner storage this reconcile reads. A read failure rejects the
/// reconcile and changes no runtime.
fn load_owner_config() -> Result<mbv_config::Config, ServiceSetupRejection> {
    mbv_config::load_config().map_err(|error| {
        tracing::warn!(name: "daemon.owner_config_load.failed", target: "daemon", error = %error, "failed to load owner config during reconciliation");
        ServiceSetupRejection::StorageUnavailable
    })
}

/// The Local role's Emby install input: the stored setup and its Service
/// secret. `None` means the owner storage holds no Emby setup, which a reconcile
/// rejects as unreadable storage.
pub(super) fn read_emby_values(
    config: &mbv_config::Config,
) -> Result<Option<EmbyRuntimeValues>, crate::DaemonLibError> {
    let Some(setup) = config.emby_setup.as_ref() else {
        return Ok(None);
    };
    let token = mbv_config::load_service_secret(mbv_queue::ServiceKind::Emby)
        .filter(|token| !token.trim().is_empty())
        .ok_or_else(|| {
            crate::DaemonLibError::owner_context("Emby Service secret is unavailable")
        })?;
    if setup.server_url.trim().is_empty() || setup.user_id.trim().is_empty() {
        return Err(crate::DaemonLibError::owner_context(
            "Emby setup is incomplete in owner storage",
        ));
    }
    Ok(Some(EmbyRuntimeValues {
        server_url: setup.server_url.clone(),
        user_id: setup.user_id.clone(),
        token,
        revision: setup.revision,
    }))
}

/// The Local role's Audiobookshelf install input: the stored setup and its
/// Service secret. `None` means the owner storage holds no Audiobookshelf setup,
/// which a reconcile treats as a removal.
pub(super) fn read_audiobookshelf_values(
    config: &mbv_config::Config,
) -> Result<Option<AudiobookshelfRuntimeValues>, crate::DaemonLibError> {
    let Some(setup) = config.audiobookshelf_setup.as_ref() else {
        return Ok(None);
    };
    let api_key = mbv_config::load_service_secret(mbv_queue::ServiceKind::Audiobookshelf)
        .filter(|api_key| !api_key.trim().is_empty());
    let Some(api_key) = api_key else {
        return Err(crate::DaemonLibError::owner_context(
            "Audiobookshelf Service secret is unavailable",
        ));
    };
    if setup.server_url.trim().is_empty() {
        return Err(crate::DaemonLibError::owner_context(
            "Audiobookshelf setup is incomplete in owner storage",
        ));
    }
    Ok(Some(AudiobookshelfRuntimeValues {
        setup: setup.clone(),
        api_key: api_key.into(),
    }))
}

/// The Local role's Subsonic install input: the stored setup and its Service
/// secret. `None` means the owner storage holds no Subsonic setup, which a
/// reconcile treats as a removal.
pub(super) fn read_subsonic_values(
    config: &mbv_config::Config,
) -> Result<Option<SubsonicRuntimeValues>, crate::DaemonLibError> {
    let Some(setup) = config.subsonic_setup.as_ref() else {
        return Ok(None);
    };
    let password = mbv_config::load_service_secret(mbv_queue::ServiceKind::Subsonic)
        .filter(|password| !password.trim().is_empty());
    let Some(password) = password else {
        return Err(crate::DaemonLibError::owner_context(
            "Subsonic Service secret is unavailable",
        ));
    };
    if setup.server_url.trim().is_empty() || setup.username.trim().is_empty() {
        return Err(crate::DaemonLibError::owner_context(
            "Subsonic setup is incomplete in owner storage",
        ));
    }
    Ok(Some(SubsonicRuntimeValues {
        setup: setup.clone(),
        auth: mbv_subsonic::SubsonicAuth::Password(password),
    }))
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
    let _ = submit_queue_slots_for_replace(player, items, active_index, None, None, 100, client);
}

/// Install the Emby runtime from `values` at `generation` (design D5). A
/// server change finalizes the active Emby run and purges its Bound slots
/// before the new client installs. Every install starts the new client's
/// WebSocket, updates the Player's Emby pair, and registers capabilities.
pub(super) fn install_emby_runtime(
    values: &EmbyRuntimeValues,
    generation: mbv_core::service_runtime::SetupGeneration,
    current: &mut Option<EmbyOwnerContext>,
    ws_send_tx: &mut Option<mbv_ws::WsSender>,
    merged_tx: &std::sync::mpsc::Sender<DaemonEvent>,
    direct_commands: &[String],
    audio_only: bool,
    ctx: &mut DaemonOwnerContext<'_>,
) {
    retarget_emby_client(ctx.client, values);

    let next = EmbyOwnerContext {
        client: Arc::clone(ctx.client),
        generation,
        revision: values.revision,
    };
    *current = Some(next.clone());

    if let Some(previous_ws) = ws_send_tx.take() {
        previous_ws.shutdown();
    }
    let (ws_tx, ws_rx) = std::sync::mpsc::channel();
    let ws_sender = mbv_ws::start(next.client.lock().unwrap().ws_url(), ws_tx);
    *ws_send_tx = Some(ws_sender.clone());
    ctx.player.update_emby_runtime(
        values.server_url.clone(),
        values.token.clone(),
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
}

/// Finalize the active Emby run and purge every Emby Bound slot before a
/// different server's runtime installs. A stored setup that names another
/// server invalidates the queue's Emby items; a Queue credential never does,
/// because the edit that carries it carries the items too.
fn purge_replaced_emby(
    values: &EmbyRuntimeValues,
    ctx: &mut DaemonOwnerContext<'_>,
) -> Result<(), ServiceSetupRejection> {
    let queue = &mut ctx.owner.core.queue;
    let active_old_emby = queue
        .active_slot()
        .is_some_and(|slot| matches!(slot.item, QueueItem::Emby(_)));
    if active_old_emby && !stop_old_emby_run(ctx.player) {
        return Err(ServiceSetupRejection::TransitionRejected);
    }
    let (items, _) = purge_queue(queue, |item| matches!(item, QueueItem::Emby(_)));
    retarget_emby_client(ctx.client, values);
    publish_purged_queue(ctx, items);
    Ok(())
}

/// Publish the queue a Service purge left: reset an emptied queue's source,
/// copy the queue and source to the shared state, interrupt any slot jump,
/// broadcast the queue state, and hand the remaining items to the player.
fn publish_purged_queue(ctx: &mut DaemonOwnerContext<'_>, items: Vec<ExecSlot>) {
    let PlayerOwnerState {
        queue,
        source,
        transitions,
        ..
    } = &mut ctx.owner.core;
    let active_index = queue.active_index();
    if items.is_empty() {
        *source = QueueSource::Unknown;
    }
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

/// Retarget the owner's one Emby client at the values' server and account.
/// Retargeting never authenticates and keeps the config the daemon started
/// with.
fn retarget_emby_client(client: &Arc<Mutex<mbv_emby::EmbyClient>>, values: &EmbyRuntimeValues) {
    values.apply_to(&mut client.lock().unwrap());
}

/// Install the Audiobookshelf runtime from `values` at `generation` (design
/// D5): the owner context with the setup, the API key, and the owner's stable
/// device identity.
pub(super) fn install_audiobookshelf_runtime(
    values: AudiobookshelfRuntimeValues,
    generation: mbv_core::service_runtime::SetupGeneration,
    current: &mut Option<AudiobookshelfOwnerContext>,
) {
    *current = Some(AudiobookshelfOwnerContext::from_values(values, generation));
}

/// Install the Subsonic runtime from `values` at `generation` (design D5).
pub(super) fn install_subsonic_runtime(
    values: SubsonicRuntimeValues,
    generation: mbv_core::service_runtime::SetupGeneration,
    current: &mut Option<SubsonicOwnerContext>,
) {
    *current = Some(SubsonicOwnerContext::from_values(values, generation));
}

/// The Emby runtime a starting owner reads from its own storage. A missing or
/// unreadable setup leaves it out, so the daemon still starts (design D2).
pub(super) fn stored_emby_runtime(config: &mbv_config::Config) -> Option<EmbyOwnerContext> {
    let generation = mbv_core::service_runtime::SetupGeneration::default();
    read_emby_values(config)
        .ok()
        .flatten()
        .map(|values| EmbyOwnerContext::from_values(&values, config, generation))
}

/// The Service runtimes a starting owner reads from its own storage: one for
/// each Service that holds a complete setup and secret. A failed read leaves
/// that Service out, so the daemon still starts.
pub(super) fn stored_runtimes(
    config: &mbv_config::Config,
) -> (
    Option<EmbyOwnerContext>,
    Option<AudiobookshelfOwnerContext>,
    Option<SubsonicOwnerContext>,
) {
    let generation = mbv_core::service_runtime::SetupGeneration::default();
    let emby = stored_emby_runtime(config);
    let audiobookshelf = read_audiobookshelf_values(config)
        .ok()
        .flatten()
        .map(|values| AudiobookshelfOwnerContext::from_values(values, generation));
    let subsonic = read_subsonic_values(config)
        .ok()
        .flatten()
        .map(|values| SubsonicOwnerContext::from_values(values, generation));
    (emby, audiobookshelf, subsonic)
}

/// Drop the Emby runtime: finalize an active Emby run, purge its Bound slots,
/// stop the WebSocket and capability updates, clear the shared client's
/// credentials, and set the runtime to `None`.
fn drop_emby_runtime(
    current: &mut Option<EmbyOwnerContext>,
    ws_send_tx: &mut Option<mbv_ws::WsSender>,
    ctx: &mut DaemonOwnerContext<'_>,
) -> Result<(), ServiceSetupRejection> {
    let active_old_emby = ctx
        .owner
        .core
        .queue
        .active_slot()
        .is_some_and(|slot| matches!(slot.item, QueueItem::Emby(_)));
    if active_old_emby && !stop_old_emby_run(ctx.player) {
        return Err(ServiceSetupRejection::TransitionRejected);
    }
    let (items, purged) = purge_queue(&mut ctx.owner.core.queue, |item| {
        matches!(item, QueueItem::Emby(_))
    });
    if purged {
        publish_purged_queue(ctx, items);
    }
    if let Some(previous_ws) = ws_send_tx.take() {
        previous_ws.shutdown();
    }
    {
        let mut client = ctx.client.lock().unwrap();
        client.config.server_url.clear();
        client.user_id.clear();
        client.token.clear();
    };
    ctx.player.clear_emby_runtime();
    *current = None;
    Ok(())
}

/// Reconcile the Local owner's Emby runtime by rereading owner storage. It is a
/// storage read, then an install when a setup is stored. When storage has no
/// setup but the installed runtime carries the requested revision, the request
/// is the removal signal: the runtime drops and confirms Applied. A missing
/// runtime, mismatched revision, or unreadable storage rejects without a change.
pub(super) fn reconcile_packaged_emby(
    requested_revision: u64,
    current: &mut Option<EmbyOwnerContext>,
    ws_send_tx: &mut Option<mbv_ws::WsSender>,
    merged_tx: &std::sync::mpsc::Sender<DaemonEvent>,
    direct_commands: &[String],
    audio_only: bool,
    ctx: &mut DaemonOwnerContext<'_>,
) -> Result<(), ServiceSetupRejection> {
    let config = load_owner_config()?;
    let Some(values) = read_emby_values(&config).map_err(|error| {
        tracing::warn!(name: "daemon.emby_context_load.failed", target: "daemon", error = %error, "failed to load Emby owner context");
        ServiceSetupRejection::StorageUnavailable
    })? else {
        let Some(runtime) = current.as_ref() else {
            return Err(ServiceSetupRejection::StorageUnavailable);
        };
        if runtime.revision != requested_revision {
            return Err(ServiceSetupRejection::RevisionMismatch);
        }
        return drop_emby_runtime(current, ws_send_tx, ctx);
    };
    if values.revision != requested_revision {
        return Err(ServiceSetupRejection::RevisionMismatch);
    }
    if current.as_ref().is_some_and(|old| {
        !mbv_config::same_server_url(
            &old.client.lock().unwrap().config.server_url,
            &values.server_url,
        )
    }) {
        purge_replaced_emby(&values, ctx)?;
    }
    let generation = next_generation(current.as_ref().map(|old| old.generation));
    install_emby_runtime(
        &values,
        generation,
        current,
        ws_send_tx,
        merged_tx,
        direct_commands,
        audio_only,
        ctx,
    );
    Ok(())
}

/// Finalize any live active Audiobookshelf session and purge the
/// Audiobookshelf Bound slots, then publish the retained queue. Shared by the
/// removal path and a different-server replacement.
fn purge_audiobookshelf_slots(
    ctx: &mut DaemonOwnerContext<'_>,
) -> Result<(), ServiceSetupRejection> {
    let queue = &mut ctx.owner.core.queue;
    if !finalize_active_audiobookshelf(ctx.player, queue) {
        return Err(ServiceSetupRejection::TransitionRejected);
    }
    let (items, purged) = purge_queue(queue, QueueItem::is_audiobookshelf);
    // A purge that removed nothing leaves the queue, its transitions, and the
    // live run alone: only the runtime goes.
    if purged {
        publish_purged_queue(ctx, items);
    }
    Ok(())
}

/// Drop the Audiobookshelf runtime (design D5): finalize its active session,
/// purge its Bound slots, then set the runtime to `None`.
pub(super) fn drop_audiobookshelf_runtime(
    current: &mut Option<AudiobookshelfOwnerContext>,
    ctx: &mut DaemonOwnerContext<'_>,
) -> Result<(), ServiceSetupRejection> {
    purge_audiobookshelf_slots(ctx)?;
    *current = None;
    Ok(())
}

/// Reconcile the Local owner's Audiobookshelf runtime by rereading owner
/// storage. A removal (no stored setup) drops the runtime. A replacement with
/// a different server purges the Audiobookshelf Bound slots before installing
/// the new context. A matching revision installs a fresh context with an
/// advanced generation; a mismatched revision or unreadable storage rejects
/// without changing the runtime.
pub(super) fn reconcile_packaged_audiobookshelf(
    requested_revision: u64,
    current: &mut Option<AudiobookshelfOwnerContext>,
    ctx: &mut DaemonOwnerContext<'_>,
) -> Result<(), ServiceSetupRejection> {
    let config = load_owner_config()?;
    let Some(values) = read_audiobookshelf_values(&config).map_err(|error| {
        tracing::warn!(name: "daemon.audiobookshelf_context_load.failed", target: "daemon", error = %error, "failed to load Audiobookshelf owner context");
        ServiceSetupRejection::StorageUnavailable
    })? else {
        return drop_audiobookshelf_runtime(current, ctx);
    };
    if values.setup.revision != requested_revision {
        return Err(ServiceSetupRejection::RevisionMismatch);
    }
    if current.as_ref().is_some_and(|old| {
        !mbv_config::same_server_url(&old.setup.server_url, &values.setup.server_url)
    }) {
        purge_audiobookshelf_slots(ctx)?;
    }
    let generation = next_generation(current.as_ref().map(|old| old.generation));
    install_audiobookshelf_runtime(values, generation, current);
    Ok(())
}

/// Finalize any live active Subsonic item and purge the Subsonic Bound slots,
/// then publish the retained queue. Shared by the removal path and a
/// different-server replacement.
fn purge_subsonic_slots(ctx: &mut DaemonOwnerContext<'_>) -> Result<(), ServiceSetupRejection> {
    // `output` binds in the same destructure as the queue: a later
    // `ctx.owner.output` access would conflict with the live queue borrow
    // (borrow checker).
    let DaemonPlayerOwner {
        core: PlayerOwnerState { queue, .. },
        output,
        ..
    } = &mut *ctx.owner;
    if !finalize_active_subsonic(ctx.player, output, queue, ctx.ctrl_clients) {
        return Err(ServiceSetupRejection::TransitionRejected);
    }
    let (items, purged) = purge_queue(queue, QueueItem::is_subsonic);
    // A purge that removed nothing leaves the queue, its transitions, and the
    // live run alone: only the runtime goes.
    if purged {
        publish_purged_queue(ctx, items);
    }
    Ok(())
}

/// Drop the Subsonic runtime (design D5): finalize its active item, purge its
/// Bound slots, then set the runtime to `None`. The `subsonic-queue`
/// capability stays advertised, so a later first setup still arrives.
pub(super) fn drop_subsonic_runtime(
    current: &mut Option<SubsonicOwnerContext>,
    ctx: &mut DaemonOwnerContext<'_>,
) -> Result<(), ServiceSetupRejection> {
    purge_subsonic_slots(ctx)?;
    *current = None;
    Ok(())
}

/// Reconcile the Local owner's Subsonic runtime by rereading owner storage. A
/// removal (no stored setup) drops the runtime. A replacement with a different
/// server purges the Subsonic Bound slots before installing the new context. A
/// matching revision installs a fresh context with an advanced generation; a
/// mismatched revision or unreadable storage rejects without changing the
/// runtime. The context also gates item admission (add-subsonic-service design
/// D10).
pub(super) fn reconcile_packaged_subsonic(
    requested_revision: u64,
    current: &mut Option<SubsonicOwnerContext>,
    ctx: &mut DaemonOwnerContext<'_>,
) -> Result<(), ServiceSetupRejection> {
    let config = load_owner_config()?;
    let Some(values) = read_subsonic_values(&config).map_err(|error| {
        tracing::warn!(name: "daemon.subsonic_context_load.failed", target: "daemon", error = %error, "failed to load Subsonic owner context");
        ServiceSetupRejection::StorageUnavailable
    })? else {
        return drop_subsonic_runtime(current, ctx);
    };
    if values.setup.revision != requested_revision {
        return Err(ServiceSetupRejection::RevisionMismatch);
    }
    if current.as_ref().is_some_and(|old| {
        !mbv_config::same_server_url(&old.setup.server_url, &values.setup.server_url)
    }) {
        purge_subsonic_slots(ctx)?;
    }
    let generation = next_generation(current.as_ref().map(|old| old.generation));
    install_subsonic_runtime(values, generation, current);
    Ok(())
}

/// Reconcile the Local owner's share registry by rereading owner storage
/// (design D8): the committed `[filesystem]` folders and the Filesystem enabled
/// flag replace the registry's, so the tokens of a folder the new list drops
/// end and a Service with no folder left closes every share listener (design
/// D7). A mismatched revision or unreadable storage rejects without changing
/// the registry.
pub(super) fn reconcile_filesystem_share(
    requested_revision: u64,
    registry: &mut crate::ShareRegistry,
    player: &mbv_player::Player,
) -> Result<(), ServiceSetupRejection> {
    let config = load_owner_config()?;
    if config.filesystem.revision != requested_revision {
        return Err(ServiceSetupRejection::RevisionMismatch);
    }
    registry.apply(
        config.filesystem.folders.clone(),
        config.service_enabled(mbv_config::Service::Filesystem),
    );
    // The player plays a local file only from these folders, so it gets the
    // list the registry now holds, disabled Service included (PR 1174 review).
    player.update_filesystem_folders(registry.local_folders().to_vec());
    Ok(())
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
