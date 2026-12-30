// A Filesystem track on a Cast receiver (change `add-filesystem-service` task
// 9.3, design D10; spec `cast-media-dispatch` *Filesystem tracks use their share
// URL*): the Owner shares the slot's file on the event loop, on the local
// address that routes to the receiver, hands another machine's share over as it
// is, and makes a track of a folder it no longer serves uncastable.

use super::*;
use std::fs;
use std::path::Path;

use mbv_ctrl::OutputSelection;
use mbv_queue::QueueSlotId;

use super::cast_handoff::local_playing;
use super::cast_output::{connect_output_client, pump_cast_event, select_output};
use super::cast_playback::{drained_events, pump, status_connector};
use super::cast_resolve::wait_for_worker_jobs;
use super::filesystem_share_command::{TRACK_PATH, library, scratch};
use super::r#loop::{TestLoop, test_loop_with_queue};
use crate::cast::PlaybackOutput;

/// The title every case's track carries, so a report names it.
const TITLE: &str = "An Evening Track";

/// This machine's own track: an item whose origin is this machine and whose
/// file sits in `library`.
fn local_track(library: &Path) -> QueueItem {
    let QueueItem::Filesystem(track) = filesystem_qi(TRACK_PATH) else {
        panic!("a Filesystem item");
    };
    QueueItem::Filesystem(Box::new(mbv_queue::FilesystemQueueItem {
        origin: mbv_filesystem::this_machine().as_str().to_owned(),
        library: library.to_string_lossy().into_owned(),
        title: TITLE.to_owned(),
        ..*track
    }))
}

/// Selects a receiver on the loopback address, so the route lookup a share
/// needs answers without a network. Returns the selecting client, its event
/// channel, and the receiver's call log.
fn select_loopback_receiver(
    t: &mut TestLoop,
) -> (u64, mpsc::Receiver<CtrlOutbound>, Arc<Mutex<Vec<String>>>) {
    let (connector, calls) = status_connector(mbv_cast::CastStatus::idle());
    t.event_loop.cast_connector = Some(connector);
    let (client_id, reply_tx, rx) = connect_output_client(&t.event_loop.ctrl_clients, true);
    select_output(
        t,
        client_id,
        &reply_tx,
        OutputSelection::Cast {
            receiver_id: "rcv-1".to_string(),
            name: "Loopback".to_string(),
            host: "127.0.0.1".to_string(),
            port: 8009,
        },
    );
    pump_cast_event(t);
    (client_id, rx, calls)
}

/// Plays `slot` on the receiver and applies the resolve it starts.
fn play_slot(t: &mut TestLoop, client_id: u64, slot: QueueSlotId) {
    t.event_loop.handle_event(DaemonEvent::Ctrl(
        CtrlCmd::UnifiedQueuePlaySlot {
            queue: None,
            slot_id: mbv_ctrl::slot_id_to_u64(slot),
            op: None,
        },
        client_id,
        mpsc::channel().0,
    ));
    pump(t);
    wait_for_worker_jobs(&t.event_loop.owner.output);
}

/// The first slot of the loop's queue.
fn first_slot(t: &TestLoop) -> QueueSlotId {
    t.event_loop.owner.core.queue.slots()[0].slot_id
}

/// The URL the receiver was told to load.
fn loaded_url(t: &TestLoop) -> String {
    let PlaybackOutput::Cast(cast) = &t.event_loop.owner.output else {
        panic!("the receiver is the output");
    };
    cast.loaded
        .as_ref()
        .expect("the load records the item")
        .content_id
        .clone()
}

/// Whether the receiver was given a load at all.
fn load_calls(calls: &Arc<Mutex<Vec<String>>>) -> Vec<String> {
    calls
        .lock()
        .unwrap()
        .iter()
        .filter(|call| call.starts_with("load("))
        .cloned()
        .collect()
}

/// Asserts `url` is a share URL served on `addr`, `http://<addr>:<port>/fs/<32
/// hex>` (design D7): the address the owner shares on, a system-chosen port,
/// and one 16-byte hex token.
fn assert_share_url(url: &str, addr: &str) {
    let rest = url
        .strip_prefix("http://")
        .unwrap_or_else(|| panic!("a share URL is plain HTTP: {url}"));
    let (authority, path) = rest
        .split_once('/')
        .unwrap_or_else(|| panic!("a share URL names its path: {url}"));
    let (host, port) = authority
        .rsplit_once(':')
        .unwrap_or_else(|| panic!("a share URL names its port: {url}"));
    assert_eq!(
        host, addr,
        "the share is minted on the address that reaches the receiver"
    );
    assert!(
        port.parse::<u16>().is_ok(),
        "the listener's port is the system's to pick: {port}"
    );
    let token = path
        .strip_prefix("fs/")
        .unwrap_or_else(|| panic!("a share URL names its token: {url}"));
    assert_eq!(token.len(), 32, "a token is 16 hex-encoded bytes: {token}");
    assert!(
        token.chars().all(|c| c.is_ascii_hexdigit()),
        "a token is hex: {token}"
    );
}

/// Whether the registry holds a share token, and whether it bound a listener,
/// as its redacting `Debug` form prints them (design D7).
fn shares_and_listener(t: &TestLoop) -> (bool, bool) {
    let registry = t
        .event_loop
        .filesystem_share
        .as_ref()
        .expect("the Local role holds a registry");
    let debug = format!("{registry:?}");
    (
        !debug.contains("shares: 0"),
        !debug.contains("listeners: 0"),
    )
}

/// Contract: spec `cast-media-dispatch` *Filesystem tracks use their share
/// URL*, "A Filesystem track is dispatched" — a slot whose file is on this
/// machine is shared through the registry on the address that routes to the
/// receiver, and the receiver is given that new share URL (design D10).
#[test]
fn a_filesystem_slot_on_this_machine_is_loaded_from_a_new_share() {
    let root = scratch("cast_filesystem_local_file");
    let library = library(&root);
    let mut t = test_loop_with_queue(crate::DaemonRole::Local, vec![local_track(&library)], 0);
    t.event_loop.filesystem_share = Some(ShareRegistry::new(vec![library], true));
    let (client_id, _rx, _calls) = select_loopback_receiver(&mut t);

    let slot = first_slot(&t);
    play_slot(&mut t, client_id, slot);

    assert_share_url(&loaded_url(&t), "127.0.0.1");
    assert_eq!(
        shares_and_listener(&t),
        (true, true),
        "the share minted a token and bound the receiver's address's listener"
    );
}

/// Contract: spec `cast-media-dispatch` *Filesystem tracks use their share
/// URL*, "A track shared from another machine is dispatched" — an item another
/// machine holds and shares carries its own URL, which the receiver is given as
/// it is, and the Owner binds no share listener for it (design D10).
#[test]
fn a_filesystem_slot_shared_from_another_machine_is_loaded_from_its_share() {
    let root = scratch("cast_filesystem_shared_elsewhere");
    let item = shared_filesystem_qi(TRACK_PATH);
    let QueueItem::Filesystem(track) = &item else {
        panic!("a Filesystem item");
    };
    let share = track
        .share
        .as_ref()
        .expect("the fixture carries the other machine's share")
        .url
        .clone();
    let mut t = test_loop_with_queue(crate::DaemonRole::Local, vec![item], 0);
    // The registry could serve a folder here: sharing the item must still bind
    // nothing, because the file is another machine's.
    t.event_loop.filesystem_share = Some(ShareRegistry::new(vec![library(&root)], true));
    let (client_id, _rx, _calls) = select_loopback_receiver(&mut t);

    let slot = first_slot(&t);
    play_slot(&mut t, client_id, slot);

    assert_eq!(
        loaded_url(&t),
        share,
        "the item's own share URL is handed over"
    );
    assert_eq!(
        shares_and_listener(&t),
        (false, false),
        "a track another machine shared mints no token and binds no listener"
    );
}

/// Contract: spec `cast-media-dispatch` *Filesystem tracks use their share
/// URL*, "The share fails" — a track of a folder this Owner no longer serves is
/// uncastable: nothing loads, its path never reaches the receiver, and the
/// selecting client is told the track and the rule (design D10).
#[test]
fn a_filesystem_slot_of_a_removed_folder_is_uncastable() {
    let root = scratch("cast_filesystem_removed_folder");
    let library = library(&root);
    let item = local_track(&library);
    let mut t = test_loop_with_queue(crate::DaemonRole::Local, vec![item], 0);
    // The registry's folders are what an applied setup left: this track's is
    // not among them, as after a folder was removed.
    let elsewhere = root.join("elsewhere");
    fs::create_dir_all(&elsewhere).expect("create the other folder");
    t.event_loop.filesystem_share = Some(ShareRegistry::new(vec![elsewhere], true));
    let (client_id, rx, calls) = select_loopback_receiver(&mut t);

    let slot = first_slot(&t);
    play_slot(&mut t, client_id, slot);

    assert!(
        load_calls(&calls).is_empty(),
        "an uncastable track is never loaded: {:?}",
        load_calls(&calls)
    );
    assert!(
        t.event_loop.owner.pending_cast_resolve.is_none(),
        "the failed resolve is handled, not left pending"
    );
    let rejected = drained_events(&rx)
        .into_iter()
        .find_map(|event| match event {
            CtrlEvent::CommandRejected(reason) => Some(reason),
            _ => None,
        })
        .expect("the failed resolve is reported to the selecting client");
    assert!(
        rejected.contains(TITLE),
        "the report names the track: {rejected}"
    );
    assert!(
        rejected.contains("in a folder this Owner serves"),
        "the report names the rule the track breaks: {rejected}"
    );
}

/// Contract: spec `cast-media-dispatch` *Filesystem tracks use their share URL*
/// — a slot handed off to a receiver is shared on the loop before its resolve
/// thread starts, the same way a dispatched one is (design D10, *the share runs
/// on the loop at both sites that build the context*).
#[test]
fn a_handed_off_filesystem_slot_is_loaded_from_a_new_share() {
    let root = scratch("cast_filesystem_handoff");
    let library = library(&root);
    let mut t = test_loop_with_queue(crate::DaemonRole::Local, vec![local_track(&library)], 0);
    t.event_loop.filesystem_share = Some(ShareRegistry::new(vec![library], true));
    let slot = first_slot(&t);
    local_playing(&mut t, slot, 0, false);

    let (_client_id, _rx, _calls) = select_loopback_receiver(&mut t);
    pump(&mut t);
    wait_for_worker_jobs(&t.event_loop.owner.output);

    assert_share_url(&loaded_url(&t), "127.0.0.1");
}
