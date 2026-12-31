// Direct `handle_ctrl` coverage for the unified-queue mutation commands
// (Append / MoveSlot / RemoveSlot branches / Clear). These arms mutate the
// daemon's canonical queue and mirror the change to the player; the tests
// assert both the resulting canonical order and the forwarded PlayerCommand.

use super::*;

fn queue_op_client(token: &str) -> Arc<Mutex<mbv_emby::EmbyClient>> {
    let mut client = mbv_emby::EmbyClient::new(Config::default());
    client.token = token.to_string();
    Arc::new(Mutex::new(client))
}

fn run_queue_cmd(
    cmd: CtrlCmd,
    client_id: u64,
    reply_tx: &mpsc::Sender<CtrlOutbound>,
    client: &Arc<Mutex<mbv_emby::EmbyClient>>,
    player: &Player,
    owner: &mut DaemonPlayerOwner,
    registry: &Arc<Mutex<CtrlClients>>,
) {
    let (merged_tx, _merged_rx) = mpsc::channel::<DaemonEvent>();
    handle_ctrl_for_role(
        cmd,
        CtrlContext {
            reply_tx,
            client_id,
            client,
            player,
            audio_only: false,
            owner,
            shared_queue: &shared_queue_state(),
            ctrl_clients: registry,
            audiobookshelf: None,
            subsonic: None,
            snapclient: None,
            merged_tx: &merged_tx,
            owner_settings: crate::owner_settings::fixed_reader(false),
            role: crate::DaemonRole::Local,
            op: std::cell::Cell::new(None),
            filesystem_share: None,
        },
    );
}

/// Same as [`run_queue_cmd`], but with an explicit shared queue snapshot so a
/// test can seed and then assert on `observed_active_slot`.
fn run_queue_cmd_with_shared(
    cmd: CtrlCmd,
    client_id: u64,
    reply_tx: &mpsc::Sender<CtrlOutbound>,
    client: &Arc<Mutex<mbv_emby::EmbyClient>>,
    player: &Player,
    owner: &mut DaemonPlayerOwner,
    shared_queue: &SharedQueueState,
    registry: &Arc<Mutex<CtrlClients>>,
) {
    let (merged_tx, _merged_rx) = mpsc::channel::<DaemonEvent>();
    handle_ctrl_for_role(
        cmd,
        CtrlContext {
            reply_tx,
            client_id,
            client,
            player,
            audio_only: false,
            owner,
            shared_queue,
            ctrl_clients: registry,
            audiobookshelf: None,
            subsonic: None,
            snapclient: None,
            merged_tx: &merged_tx,
            owner_settings: crate::owner_settings::fixed_reader(false),
            role: crate::DaemonRole::Local,
            op: std::cell::Cell::new(None),
            filesystem_share: None,
        },
    );
}

/// Contract for a whole-order edit that forwards one reorder
/// (queue-content-shuffle task 3.3, gui-native-drag-and-drop design D15): the
/// run receives exactly one command — a `QueueReorder` carrying the full new
/// order — and no per-slot `QueueMove`, so the reorder applies inside one
/// command handler and no mpv `EndFile` can land against a partially applied
/// order.
pub(super) fn assert_one_queue_reorder(
    cmd_rx: &mpsc::Receiver<PlayerCommand>,
    after_order: &[mbv_queue::QueueSlotId],
) {
    let mut reorder = None;
    while let Ok(cmd) = cmd_rx.try_recv() {
        match cmd {
            PlayerCommand::QueueReorder(order) => reorder = Some(order),
            PlayerCommand::QueueMove(..) => {
                panic!("a whole-order edit must not forward per-slot QueueMove commands")
            }
            other => panic!("expected a QueueReorder, got {other:?}"),
        }
    }
    assert_eq!(reorder.as_deref(), Some(after_order));
}

pub fn owner_with(items: Vec<QueueItem>, active: usize) -> DaemonPlayerOwner {
    DaemonPlayerOwner {
        core: PlayerOwnerState::new(
            PlaybackQueue::from_queue_items(items, Some(active), crate::tests::revision_mint()),
            QueueSource::Unknown,
        ),
        ..Default::default()
    }
}

// Queue mutations preserve canonical order and mirror changes to the player.
mod queue_mutations;
// A slot-run move applies as one edit with one snapshot (design D15).
mod queue_move_slots;
// Shuffle reorders the queue once with the active slot first.
mod queue_shuffle;
// Queue state persists and is taken over across owner restarts.
mod queue_persistence;
// Queue replacements and source updates publish lineage-consistent snapshots.
mod queue_source_updates;
// Refresh and progress operations answer while preserving active-slot authority.
mod queue_refresh_progress;
// Slot jumps start playback even on a cold owner whose run is not alive.
mod queue_play_slot;
