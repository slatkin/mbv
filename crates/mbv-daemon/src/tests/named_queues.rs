//! The Named queues of `gui-named-queues`: the current queue's start slot, the
//! edits that name a queue, the close, the per-connection subscription, the swap
//! that plays a resting queue, and the restore a restart makes. The helpers here
//! are shared by the submodules; each submodule holds one seam of the contract.

use super::*;

/// An Emby-configured client, so an Emby item is admissible.
fn queue_client() -> Arc<Mutex<EmbyClient>> {
    let mut client = EmbyClient::new(Config::default());
    client.token = "test-token".to_string();
    Arc::new(Mutex::new(client))
}

/// An Owner holding the Named queues `names` in queue order: the first is the
/// current queue and the rest rest. Every queue is empty.
fn owner_holding(names: &[&str]) -> DaemonPlayerOwner {
    let mut owner = DaemonPlayerOwner::default();
    let (current, resting) = names.split_first().expect("a table row names a queue");
    owner.named_queues.current_name = (*current).to_string();
    for name in resting {
        let index = owner.named_queues.push_new_queue(revision_mint());
        if let Some(queue) = owner.named_queues.resting.get_mut(index) {
            queue.name = (*name).to_string();
        }
    }
    owner
}

/// Adds one empty resting queue to `owner` and returns its identity.
fn add_resting_queue(owner: &mut DaemonPlayerOwner, name: &str) -> mbv_queue::NamedQueueId {
    let index = owner.named_queues.push_new_queue(revision_mint());
    let queue = owner
        .named_queues
        .resting
        .get_mut(index)
        .expect("the queue the store just added rests");
    queue.name = name.to_string();
    queue.id
}

/// Runs one ctrl command on a Local Owner with its own shared queue state, and
/// hands back the merged-event receiver so a test can read the persistence
/// request the command sent.
fn run_named_command(
    cmd: CtrlCmd,
    client_id: u64,
    reply_tx: &mpsc::Sender<CtrlOutbound>,
    client: &Arc<Mutex<EmbyClient>>,
    player: &Player,
    owner: &mut DaemonPlayerOwner,
    shared_queue: &SharedQueueState,
    registry: &Arc<Mutex<CtrlClients>>,
) -> mpsc::Receiver<DaemonEvent> {
    let (merged_tx, merged_rx) = mpsc::channel::<DaemonEvent>();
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
    merged_rx
}

/// The Named-queue state a Named-queue command marks for persistence (design
/// D6): the command sends `NamedQueuesDirty`, and the loop writes the live
/// state at handling time, so the test snapshots the store the same way the
/// handler will.
fn persisted_named_queues(
    merged_rx: &mpsc::Receiver<DaemonEvent>,
    owner: &DaemonPlayerOwner,
    shared_queue: &SharedQueueState,
) -> mbv_config::NamedQueuesState {
    match merged_rx.recv().expect("the command persisted the store") {
        DaemonEvent::NamedQueuesDirty => crate::named_queues_state(owner, shared_queue),
        _ => panic!("expected the Named-queue persistence request"),
    }
}

// The current queue's start slot, and the Play that resumes it (design D4).
mod start_slot;
// The edits that name a resting queue, and the create and rename of a queue
// (design D5).
mod edits;
// The close of a queue (design D5).
mod close;
// The per-connection subscription to a resting queue (design D3).
mod subscription;
// The swap that plays or replaces a resting queue (design D2).
mod swap;
// The state file a restart reloads, and the restore it makes (design D6).
mod restore;
