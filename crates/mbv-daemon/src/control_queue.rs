use super::{
    ClientRegistry, DaemonPlayerOwner, QueueTransport, SharedQueueState, serialize_ctrl_event,
};
use mbv_ctrl::CtrlEvent;
use mbv_filesystem::{MachineId, play_target};
use mbv_player::Player;
use mbv_queue::{AudiobookshelfItem, PlaybackQueue, QueueItem};

/// Builds a `QueueState` from the daemon's canonical queue and player status.
/// Used for coordinated shutdown persistence. The snapshot is handed to the
/// injected `store`, so tests can observe it without touching real state.
pub(crate) fn stay_alive_owner_queue_snapshot(
    owner: &DaemonPlayerOwner,
    player: &Player,
    shared_queue: &SharedQueueState,
) -> mbv_config::StayAliveQueueState {
    mbv_config::StayAliveQueueState {
        queue: project_queue_state(
            &owner.core.queue,
            &owner.core.source,
            &player.status.lock().unwrap(),
        ),
        lineage: *shared_queue.lineage.lock().unwrap(),
    }
}

pub(crate) fn persist_stay_alive_owner_queue(
    owner: &DaemonPlayerOwner,
    player: &Player,
    shared_queue: &SharedQueueState,
    store: &mut dyn FnMut(&mbv_config::StayAliveQueueState) -> Result<(), crate::DaemonLibError>,
) -> Result<(), crate::DaemonLibError> {
    store(&stay_alive_owner_queue_snapshot(
        owner,
        player,
        shared_queue,
    ))
}

pub(crate) fn project_queue_state(
    queue: &PlaybackQueue,
    source: &mbv_queue::QueueSource,
    player_status: &mbv_ctrl::player::PlayerStatus,
) -> mbv_queue::QueueState {
    use std::collections::HashMap;

    let slots = queue.slots();
    let active_idx = queue.active_index().unwrap_or(0);

    // Collect positions for non-audio items that have progress.
    let mut positions: HashMap<String, i64> = HashMap::new();
    for slot in slots {
        if slot.item.is_video() {
            let pos = slot.local_progress().position_ticks;
            if pos > 0 {
                positions.insert(slot.item.id().to_string(), pos);
            }
        }
    }

    // Incorporate the latest valid position for the active video item.
    if player_status.active
        && player_status.video_height > 0
        && active_idx < slots.len()
        && let Some(slot) = slots.get(active_idx)
        && slot.item.is_video()
    {
        let position = if player_status.last_valid_pos > 0 {
            player_status.last_valid_pos
        } else {
            player_status.position_ticks
        };
        positions.insert(slot.item.id().to_string(), position);
    }

    let last_played_item_id = (player_status.active && active_idx < slots.len())
        .then(|| slots[active_idx].item.id().to_string());

    let queue_items: Vec<QueueItem> = slots.iter().map(|s| s.item.clone()).collect();

    mbv_queue::QueueState {
        source: source.clone(),
        items: queue_items,
        cursor: active_idx,
        last_played_content_id: (player_status.active && active_idx < slots.len())
            .then(|| slots[active_idx].item.content_id()),
        last_played_item_id,
        last_played_completed: false,
        positions,
    }
}

/// Projects the canonical queue into `UnifiedQueueStateData` for one
/// connection. Audiobookshelf slots are included only when the peer
/// negotiated the matching capability (`abs-queue` for episodes,
/// `abs-book-queue` for books), Twitch slots only with `twitch-queue`
/// (twitch-url-playback design D6), Subsonic slots only with
/// `subsonic-queue` (add-subsonic-service design D10), and Filesystem slots
/// only with `filesystem-queue` (add-filesystem-service design D8); when a
/// slot is dropped, `active_slot` is cleared too if the active slot was itself
/// dropped, so a peer never receives an `active_slot` pointing at a slot
/// missing from `slots`.
/// `start_slot` is the current queue's start slot (gui-named-queues design D4)
/// and is dropped on the same terms, so a start slot the Owner no longer holds
/// never reaches a peer. `named_queue` names the queue this snapshot describes
/// when it is a resting Named queue, and is `None` for the current queue
/// (design D3).
pub(crate) fn unified_queue_state_for_peer(
    named_queue: Option<mbv_queue::NamedQueueId>,
    status: &mbv_ctrl::player::PlayerStatus,
    queue: &PlaybackQueue,
    source: &mbv_queue::QueueSource,
    lineage: mbv_queue::QueueLineage,
    observed_active_slot: Option<mbv_queue::QueueSlotId>,
    start_slot: Option<mbv_queue::QueueSlotId>,
    in_flight_transition: Option<mbv_ctrl::TransitionSummary>,
    queued_latest_transition: Option<mbv_ctrl::TransitionSummary>,
    queue_transport: QueueTransport,
) -> CtrlEvent {
    let slots: Vec<mbv_ctrl::UnifiedQueueSlot> = queue
        .slots()
        .iter()
        .filter(|s| match &s.item {
            QueueItem::Audiobookshelf(AudiobookshelfItem::Episode(_)) => {
                queue_transport.abs_episode
            }
            QueueItem::Audiobookshelf(AudiobookshelfItem::Book(_)) => queue_transport.abs_book,
            QueueItem::Twitch(_) => queue_transport.twitch,
            QueueItem::Subsonic(_) => queue_transport.subsonic.is_supported(),
            QueueItem::Filesystem(_) => queue_transport.filesystem.is_supported(),
            QueueItem::Emby(_) | QueueItem::Feed(_) => true,
        })
        .map(|s| mbv_ctrl::UnifiedQueueSlot {
            slot_id: mbv_ctrl::slot_id_to_u64(s.slot_id),
            item: s.item.clone(),
        })
        .collect();
    // A Playback-run observation is the authority for the active slot (design
    // D3), but a cold-started queue (a fresh run spawned at an index) plays its
    // first track without any track-to-track transition, so no observation is
    // ever emitted and `observed_active_slot` stays `None`. Fall back to the
    // canonical queue's own active slot when the daemon is actually playing,
    // so peers don't strand their now-playing highlight on a stale row.
    let active_slot = observed_active_slot
        .or_else(|| status.active.then(|| queue.active_slot_id()).flatten())
        .map(mbv_ctrl::slot_id_to_u64)
        .filter(|active_id| slots.iter().any(|s| s.slot_id == *active_id));
    let start_slot = start_slot
        .map(mbv_ctrl::slot_id_to_u64)
        .filter(|start_id| slots.iter().any(|s| s.slot_id == *start_id));
    CtrlEvent::UnifiedQueueState(mbv_ctrl::UnifiedQueueStateData {
        queue: named_queue,
        start_slot,
        status: status.clone(),
        slots,
        active_slot,
        // Owner-local diagnostic only; clients mint their own projection revision.
        revision: queue.revision().raw(),
        source: source.clone(),
        lineage,
        in_flight_transition,
        queued_latest_transition,
    })
}

/// Broadcasts a queue snapshot to clients and shared state.
pub(crate) fn broadcast_queue_state(
    ctrl_clients: &ClientRegistry,
    player: &Player,
    shared_queue: &SharedQueueState,
    queue: &PlaybackQueue,
    source: &mbv_queue::QueueSource,
    transitions: &mbv_player::transition::OwnerTransitionState,
    except: Option<crate::CtrlClientId>,
) {
    let status = player.status.lock().unwrap().clone();
    let (in_flight, queued_latest) = transitions.summaries();
    let observed_active_slot = *shared_queue.observed_active_slot.lock().unwrap();
    let start_slot = shared_queue.start_slot();
    let lineage = *shared_queue.lineage.lock().unwrap();

    // ── Unified-queue peers, gate ABS episodes, books, Twitch, and
    //    Subsonic independently ──. The projection serializes lazily, once
    //    per distinct capability combination among the connected peers.
    let mut projected: std::collections::HashMap<QueueTransport, Option<String>> =
        std::collections::HashMap::new();
    ctrl_clients.lock().unwrap().broadcast_state_gated(
        |queue_transport| {
            projected
                .entry(queue_transport)
                .or_insert_with(|| {
                    serialize_ctrl_event(&unified_queue_state_for_peer(
                        None,
                        &status,
                        queue,
                        source,
                        lineage,
                        observed_active_slot,
                        start_slot,
                        in_flight.clone(),
                        queued_latest.clone(),
                        queue_transport,
                    ))
                })
                .clone()
        },
        except,
    );

    // Update the reconnect snapshot.
    *shared_queue.queue.lock().unwrap() = queue.clone();
    *shared_queue.source.lock().unwrap() = source.clone();
}

/// The Service runtimes the Owner holds, as admission reads them. A Service
/// with no runtime fails `QueueItem::required_service`; the ctrl transport
/// capability decides only what is sent to or accepted from a peer, never
/// admission (add-subsonic-service design D10).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct OwnerServices {
    pub(crate) emby: bool,
    pub(crate) audiobookshelf: bool,
    pub(crate) subsonic: bool,
}

/// Every input `daemon_admits` reads: the audio-only rule, the Service runtimes
/// the Owner holds, and this process's own machine label. A params struct, not a
/// growing list of booleans (add-subsonic-service design D10).
#[derive(Debug, Eq, PartialEq)]
pub(crate) struct DaemonAdmission {
    pub(crate) audio_only: bool,
    pub(crate) services: OwnerServices,
    /// This Owner's own machine label, the `this_machine` `play_target` reads:
    /// a Filesystem track is admissible when its origin names this machine and
    /// the file reads, or when it carries a share (design D6 of
    /// `add-filesystem-service`).
    pub(crate) this_machine: MachineId,
    /// The Filesystem folders this Owner plays a local file from, as the
    /// registry holds them now: empty when the Service is disabled or the
    /// Owner holds no registry (PR 1174 review; `play_target`).
    pub(crate) local_folders: Vec<std::path::PathBuf>,
}

/// Filters `original` to the entries the daemon admits, in one pass, and
/// rebases `requested_cursor` past any entries dropped ahead of it.
/// `item_of` projects each entry to the `QueueItem` `daemon_admits` judges,
/// so the same admission/rebase logic serves both bare-item and slot-tagged
/// callers without evaluating the admission predicate twice per entry.
fn admit_queue<T>(
    original: Vec<T>,
    requested_cursor: Option<usize>,
    admission: &DaemonAdmission,
    item_of: impl Fn(&T) -> &QueueItem,
) -> (Vec<T>, usize) {
    let requested = requested_cursor.unwrap_or(0);
    let mut rebased = 0;
    let admitted: Vec<T> = original
        .into_iter()
        .enumerate()
        .filter(|(index, entry)| {
            let admitted = daemon_admits(item_of(entry), admission);
            if admitted && *index < requested {
                rebased += 1;
            }
            admitted
        })
        .map(|(_, entry)| entry)
        .collect();
    let cursor = if admitted.is_empty() {
        0
    } else {
        rebased.min(admitted.len() - 1)
    };
    (admitted, cursor)
}

pub(crate) fn admit_queue_items(
    original: Vec<QueueItem>,
    requested_cursor: Option<usize>,
    admission: &DaemonAdmission,
) -> (Vec<QueueItem>, usize) {
    admit_queue(original, requested_cursor, admission, |item| item)
}

pub(crate) fn admit_queue_slots(
    original: Vec<(mbv_queue::QueueSlotId, QueueItem)>,
    requested_cursor: Option<usize>,
    admission: &DaemonAdmission,
) -> (Vec<(mbv_queue::QueueSlotId, QueueItem)>, usize) {
    admit_queue(original, requested_cursor, admission, |(_, item)| item)
}

pub(crate) fn daemon_admits(item: &QueueItem, admission: &DaemonAdmission) -> bool {
    let services = admission.services;
    if item.is_emby() && !services.emby {
        return false;
    }
    item.admissible_for_owner_with_audiobookshelf(
        admission.audio_only,
        |kind| match kind {
            mbv_queue::ServiceKind::Emby => services.emby,
            mbv_queue::ServiceKind::Subsonic => services.subsonic,
            // Audiobookshelf has its own input below, which decides whether
            // the Owner holds a runtime for it.
            mbv_queue::ServiceKind::Audiobookshelf => true,
            // A Filesystem track is admitted by where this Owner can play it
            // from (design D6 of `add-filesystem-service`).
            mbv_queue::ServiceKind::Filesystem => plays_filesystem(item, admission),
        },
        services.audiobookshelf,
    )
}

/// Whether this Owner can play `item` from where design D6 of
/// `add-filesystem-service` resolves it: the file on this machine, or the share
/// the machine that holds it serves.
fn plays_filesystem(item: &QueueItem, admission: &DaemonAdmission) -> bool {
    let QueueItem::Filesystem(track) = item else {
        return false;
    };
    play_target(track, &admission.this_machine, &admission.local_folders).is_some()
}

/// Returns a rejection reason when `items` contains an item the Owner cannot
/// serve (design D3 step 4 of `mbvd-queue-credentials`, design D4 of
/// `mbvd-emby-stored-setup`, design D6 of `add-filesystem-service`): Emby by
/// the runtime it runs, Audiobookshelf and Subsonic by a Queue credential, a
/// Filesystem track by where its owner can play it from. A Service item is
/// never dropped silently. The `Local` role keeps its own rule for the
/// credential kinds: it admits an item by the runtimes it installed, so an item
/// without a Queue credential is not its rejection. A Filesystem track needs no
/// credential, so every role rejects one it cannot play.
pub(crate) fn missing_service_reason<'a>(
    role: crate::DaemonRole,
    admission: &DaemonAdmission,
    items: impl IntoIterator<Item = &'a QueueItem>,
) -> Option<String> {
    items.into_iter().find_map(|item| {
        let kind = item.service_kind()?;
        (!service_held(role, admission, item, kind)).then(|| missing_service_item_reason(kind))
    })
}

/// Whether the Owner holds the capability the Service `kind` of `item` names.
fn service_held(
    role: crate::DaemonRole,
    admission: &DaemonAdmission,
    item: &QueueItem,
    kind: mbv_queue::ServiceKind,
) -> bool {
    match kind {
        // A Filesystem track needs no credential: it is held only by where the
        // track plays from, for every role (design D6).
        mbv_queue::ServiceKind::Filesystem => plays_filesystem(item, admission),
        // The other kinds are packaged `mbvd`'s rule; the `Local` role admits an
        // item by the runtimes it installed.
        _ if role != crate::DaemonRole::Packaged => true,
        mbv_queue::ServiceKind::Emby => admission.services.emby,
        mbv_queue::ServiceKind::Audiobookshelf => admission.services.audiobookshelf,
        mbv_queue::ServiceKind::Subsonic => admission.services.subsonic,
    }
}

/// The reason a queue edit is rejected because it adds an item of `kind` the
/// Owner cannot serve: Audiobookshelf and Subsonic need the Queue credential
/// the edit must carry, Emby the runtime its stored setup installs, and a
/// Filesystem track a path the Owner can play from. The reason names the kind
/// and no secret (design D9 of `mbvd-queue-credentials`, design D6 of
/// `add-filesystem-service`).
fn missing_service_item_reason(kind: mbv_queue::ServiceKind) -> String {
    match kind {
        mbv_queue::ServiceKind::Emby => {
            "no Emby runtime; an edit that adds an Emby item needs a stored Emby setup".to_string()
        }
        mbv_queue::ServiceKind::Audiobookshelf | mbv_queue::ServiceKind::Subsonic => format!(
            "no {} credential; an edit that adds a {} item must carry one",
            kind.display_name(),
            kind.display_name()
        ),
        mbv_queue::ServiceKind::Filesystem => {
            "no Filesystem source; an edit that adds a Filesystem item needs a track this owner can read"
                .to_string()
        }
    }
}

/// Returns a rejection reason when `items` contains an Audiobookshelf item
/// submitted by a peer that did not negotiate the matching queue transport
/// (`abs-queue` for episodes, `abs-book-queue` for books). Checked ahead of
/// queue mutation so an incapable peer's operation is refused outright rather
/// than silently dropping the unsupported item.
pub(crate) fn abs_queue_transport_rejection<'a>(
    items: impl IntoIterator<Item = &'a QueueItem> + Clone,
    queue_transport: QueueTransport,
) -> Option<String> {
    if !queue_transport.abs_episode
        && items
            .clone()
            .into_iter()
            .any(|item| item.as_audiobookshelf().is_some())
    {
        Some("peer did not negotiate Audiobookshelf queue transport".to_string())
    } else if !queue_transport.abs_book
        && items
            .into_iter()
            .any(|item| item.as_audiobookshelf_book().is_some())
    {
        Some("peer did not negotiate Audiobookshelf book queue transport".to_string())
    } else {
        None
    }
}

/// Returns a rejection reason when `items` contains a Twitch item submitted
/// by a peer that did not negotiate the `twitch-queue` queue transport
/// (twitch-url-playback design D6, spec *Twitch item transport is additively
/// negotiated*). Checked ahead of queue mutation so an incapable peer's
/// operation is refused outright rather than silently dropping the
/// unsupported item.
pub(crate) fn twitch_queue_transport_rejection<'a>(
    items: impl IntoIterator<Item = &'a QueueItem>,
    queue_transport: QueueTransport,
) -> Option<String> {
    (!queue_transport.twitch
        && items
            .into_iter()
            .any(|item| matches!(item, QueueItem::Twitch(_))))
    .then(|| "peer did not negotiate Twitch queue transport".to_string())
}

/// Returns a rejection reason when `items` contains a Subsonic item submitted
/// by a peer that did not negotiate the `subsonic-queue` queue transport
/// (add-subsonic-service design D10, spec *Subsonic item transport is
/// additively negotiated*). Checked ahead of queue mutation so an incapable
/// peer's operation is refused outright rather than silently dropping the
/// unsupported item.
pub(crate) fn subsonic_queue_transport_rejection<'a>(
    items: impl IntoIterator<Item = &'a QueueItem>,
    queue_transport: QueueTransport,
) -> Option<String> {
    (!queue_transport.subsonic.is_supported()
        && items
            .into_iter()
            .any(|item| matches!(item, QueueItem::Subsonic(_))))
    .then(|| "peer did not negotiate Subsonic queue transport".to_string())
}

/// Returns a rejection reason when `items` contains a Filesystem item
/// submitted by a peer that did not negotiate the `filesystem-queue` queue
/// transport (add-filesystem-service design D8, spec *Filesystem item
/// transport is additively negotiated*). Checked ahead of queue mutation so an
/// incapable peer's operation is refused outright rather than silently
/// dropping the unsupported item.
pub(crate) fn filesystem_queue_transport_rejection<'a>(
    items: impl IntoIterator<Item = &'a QueueItem>,
    queue_transport: QueueTransport,
) -> Option<String> {
    (!queue_transport.filesystem.is_supported()
        && items
            .into_iter()
            .any(|item| matches!(item, QueueItem::Filesystem(_))))
    .then(|| "peer did not negotiate Filesystem queue transport".to_string())
}
