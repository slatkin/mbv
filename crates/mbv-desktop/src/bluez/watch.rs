//! The `BlueZ` watcher (design D4): the paired audio devices `org.bluez`
//! reports on the system bus.
//!
//! One thread runs a current-thread tokio runtime, as the MPRIS publisher does,
//! because `zbus` is asynchronous. The watcher reads
//! `org.freedesktop.DBus.ObjectManager.GetManagedObjects` once, follows
//! `InterfacesAdded`, `InterfacesRemoved`, and `PropertiesChanged`, and
//! publishes the filtered list through [`BluezWatcher`]. A watch that cannot
//! open, and one that ends or errors, publishes an empty list and opens again
//! after a bounded backoff: `org.bluez` may start after this process, restart, or
//! leave the bus, and the thread lives for the whole run.
//!
//! Non-test builds only, as the MPRIS publisher is: no test may touch the real
//! system bus. The filter and the property merge this module feeds are plain
//! values in the parent module and stay unit-tested.

use std::collections::HashMap;
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use zbus::export::futures_core::Stream;
use zbus::message::Message;
use zbus::zvariant::{OwnedObjectPath, OwnedValue};
use zbus::{MatchRule, MessageStream};

use super::{DeviceDelta, DeviceState, PairedAudioDevice, paired_audio_device};

/// The service the system bus exports `BlueZ` under.
const BLUEZ: &str = "org.bluez";

/// The interface `BlueZ` exports for one device.
const DEVICE: &str = "org.bluez.Device1";

/// The interface that lists every managed object and announces its changes.
const OBJECT_MANAGER: &str = "org.freedesktop.DBus.ObjectManager";

/// The interface that announces one object's changed properties.
const PROPERTIES: &str = "org.freedesktop.DBus.Properties";

/// The bus driver, which announces the owners of the names on the bus.
const BUS_DAEMON: &str = "org.freedesktop.DBus";

/// The path of the bus driver's own object.
const BUS_PATH: &str = "/org/freedesktop/DBus";

/// How long the watcher waits before it opens the watch again, and the longest
/// wait the doubling backoff reaches.
const RECONNECT_DELAY: Duration = Duration::from_secs(1);
const MAX_RECONNECT_DELAY: Duration = Duration::from_secs(60);

/// One object's property values, as the bus delivers them.
type PropertyMap = HashMap<String, OwnedValue>;

/// The interfaces one object holds, each with its property values.
type Interfaces = HashMap<String, PropertyMap>;

/// Every object the object manager reported, keyed by object path.
type ManagedObjects = HashMap<OwnedObjectPath, Interfaces>;

/// The newest state of each device, keyed by its object path.
type Devices = HashMap<String, DeviceState>;

/// One open watch: the bus signals, the `org.bluez` owner changes, and the
/// device states the signals have built.
struct Watch {
    signals: MessageStream,
    owner: MessageStream,
    devices: Devices,
}

/// A live handle to the watcher's published device list.
///
/// The watcher thread detaches, so dropping the handle stops no thread: it
/// runs for the process lifetime.
#[derive(Clone, Debug)]
pub struct BluezWatcher {
    devices: Arc<Mutex<Vec<PairedAudioDevice>>>,
}

impl BluezWatcher {
    /// The paired audio devices `BlueZ` reports now.
    #[must_use]
    pub fn devices(&self) -> Vec<PairedAudioDevice> {
        lock(&self.devices).clone()
    }
}

/// Starts the watcher thread and returns its handle.
///
/// The thread detaches and runs for the process lifetime. `on_change` runs on
/// that thread after each change of the published list, with the cell already
/// released, so it may read the handle.
#[must_use]
pub fn spawn_watcher(on_change: impl Fn() + Send + 'static) -> BluezWatcher {
    let devices = Arc::new(Mutex::new(Vec::new()));
    let cell = Arc::clone(&devices);
    thread::spawn(move || {
        let runtime = match tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        {
            Ok(runtime) => runtime,
            Err(error) => {
                tracing::error!(
                    name: "bluez.watch.runtime.failed",
                    target: "bluez",
                    error = %error,
                    "BlueZ watcher runtime failed to start"
                );
                return;
            }
        };
        runtime.block_on(run(cell, on_change));
    });
    BluezWatcher { devices }
}

/// Follows `org.bluez` for the life of the process.
///
/// A watch that cannot open, and one that ends or errors, publishes an empty
/// list and opens again after a doubling backoff of up to
/// [`MAX_RECONNECT_DELAY`]: the system bus may come up after this process, and
/// `org.bluez` may start, restart, or leave with the devices it described.
async fn run(cell: Arc<Mutex<Vec<PairedAudioDevice>>>, on_change: impl Fn()) {
    let mut wait = RECONNECT_DELAY;
    loop {
        match open().await {
            Ok(mut watch) => {
                // A watch that opened reached the bus: the next one starts over.
                wait = RECONNECT_DELAY;
                follow(&mut watch, &cell, &on_change).await;
                tracing::warn!(
                    name: "bluez.watch.ended",
                    target: "bluez",
                    "the BlueZ watch ended; opening it again"
                );
            }
            Err(error) => {
                tracing::warn!(
                    name: "bluez.watch.unavailable",
                    target: "bluez",
                    error = %error,
                    "no BlueZ on the system bus; publishing no Bluetooth devices"
                );
            }
        }
        // No watch: the list describes a service that is gone, so it is empty
        // until the watch opens again.
        publish(&cell, Vec::new(), &on_change);
        tokio::time::sleep(wait).await;
        wait = (wait * 2).min(MAX_RECONNECT_DELAY);
    }
}

/// Opens the watch: the streams first, then the objects they describe.
///
/// The streams are created before the initial call, so a change made while the
/// two run is queued rather than missed.
async fn open() -> zbus::Result<Watch> {
    let connection = zbus::Connection::system().await?;
    let signals = MessageStream::for_match_rule(bluez_signals()?, &connection, None).await?;
    let owner = MessageStream::for_match_rule(owner_changes()?, &connection, None).await?;
    let reply = connection
        .call_method(
            Some(BLUEZ),
            "/",
            Some(OBJECT_MANAGER),
            "GetManagedObjects",
            &(),
        )
        .await?;
    let objects: ManagedObjects = reply.body().deserialize()?;
    let devices = objects
        .into_iter()
        .filter_map(|(path, interfaces)| {
            let state = device_state(&interfaces)?;
            Some((path.as_str().to_owned(), state))
        })
        .collect();
    Ok(Watch {
        signals,
        owner,
        devices,
    })
}

/// The one match rule that selects every signal `org.bluez` emits.
fn bluez_signals() -> zbus::Result<zbus::OwnedMatchRule> {
    Ok(MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .sender(BLUEZ)?
        .build()
        .into())
}

/// The one match rule that selects `org.bluez` taking or losing its name: with no
/// owner, the devices the watch holds describe a service that is gone.
fn owner_changes() -> zbus::Result<zbus::OwnedMatchRule> {
    Ok(MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .sender(BUS_DAEMON)?
        .interface(BUS_DAEMON)?
        .member("NameOwnerChanged")?
        .path(BUS_PATH)?
        .arg(0, BLUEZ)?
        .build()
        .into())
}

/// Applies every message to the watch's devices and publishes the filtered list,
/// until the bus closes or `org.bluez` changes owner.
async fn follow(
    watch: &mut Watch,
    cell: &Arc<Mutex<Vec<PairedAudioDevice>>>,
    on_change: &impl Fn(),
) {
    publish(cell, audio_devices(&watch.devices), on_change);
    loop {
        let next = tokio::select! {
            message = next_message(&mut watch.signals) => message,
            // Either `org.bluez` left the bus or it took the name again: its
            // devices are re-read, so this watch is done.
            _ = next_message(&mut watch.owner) => return,
        };
        let Some(Ok(message)) = next else {
            return;
        };
        apply_message(&mut watch.devices, &message);
        publish(cell, audio_devices(&watch.devices), on_change);
    }
}

/// Waits for the next bus message, or `None` when the bus closed.
async fn next_message(stream: &mut MessageStream) -> Option<zbus::Result<Message>> {
    std::future::poll_fn(|context| Pin::new(&mut *stream).poll_next(context)).await
}

/// Stores `devices`, and calls `on_change` when the stored list changed.
fn publish(
    cell: &Arc<Mutex<Vec<PairedAudioDevice>>>,
    devices: Vec<PairedAudioDevice>,
    on_change: &impl Fn(),
) {
    let mut published = lock(cell);
    if *published == devices {
        return;
    }
    *published = devices;
    // Release the cell before the callback, which may read the handle.
    drop(published);
    on_change();
}

/// The published list, even when a panicking writer poisoned the cell.
fn lock(cell: &Arc<Mutex<Vec<PairedAudioDevice>>>) -> MutexGuard<'_, Vec<PairedAudioDevice>> {
    cell.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The paired audio devices among `devices`, sorted by address.
///
/// The sort keeps the published list independent of the map's iteration order,
/// so a device added or removed elsewhere does not reorder it.
fn audio_devices(devices: &Devices) -> Vec<PairedAudioDevice> {
    let mut audio: Vec<PairedAudioDevice> = devices
        .values()
        .filter_map(|state| paired_audio_device(&state.props()?))
        .collect();
    audio.sort_by(|left, right| left.address.cmp(&right.address));
    audio
}

/// Applies one bus message to the stored device states.
fn apply_message(devices: &mut Devices, message: &Message) {
    let header = message.header();
    let (Some(interface), Some(member)) = (header.interface(), header.member()) else {
        return;
    };
    match (interface.as_str(), member.as_str()) {
        (OBJECT_MANAGER, "InterfacesAdded") => add(devices, message),
        (OBJECT_MANAGER, "InterfacesRemoved") => remove(devices, message),
        (PROPERTIES, "PropertiesChanged") => change(devices, message),
        _ => {}
    }
}

/// Stores a device the bus announced with `InterfacesAdded`.
fn add(devices: &mut Devices, message: &Message) {
    let Ok((path, interfaces)) = message
        .body()
        .deserialize::<(OwnedObjectPath, Interfaces)>()
    else {
        return;
    };
    let Some(state) = device_state(&interfaces) else {
        return;
    };
    devices.insert(path.as_str().to_owned(), state);
}

/// Drops a device the bus announced with `InterfacesRemoved`.
fn remove(devices: &mut Devices, message: &Message) {
    let Ok((path, _)) = message
        .body()
        .deserialize::<(OwnedObjectPath, Vec<String>)>()
    else {
        return;
    };
    devices.remove(path.as_str());
}

/// Merges a `PropertiesChanged` delta onto the stored state for its object.
fn change(devices: &mut Devices, message: &Message) {
    let Ok((interface, properties, _)) = message
        .body()
        .deserialize::<(String, PropertyMap, Vec<String>)>()
    else {
        return;
    };
    let header = message.header();
    let Some(path) = header.path() else {
        return;
    };
    if interface != DEVICE {
        return;
    }
    devices
        .entry(path.as_str().to_owned())
        .or_default()
        .merge(delta(&properties));
}

/// The state the `Device1` properties in `interfaces` describe, if present.
fn device_state(interfaces: &Interfaces) -> Option<DeviceState> {
    let properties = interfaces.get(DEVICE)?;
    let mut state = DeviceState::default();
    state.merge(delta(properties));
    Some(state)
}

/// The watched properties `properties` carries; the rest is ignored.
fn delta(properties: &PropertyMap) -> DeviceDelta {
    DeviceDelta {
        address: text(properties.get("Address")),
        alias: text(properties.get("Alias")),
        paired: properties
            .get("Paired")
            .and_then(|value| bool::try_from(value).ok()),
        uuids: properties
            .get("UUIDs")
            .and_then(|value| Vec::<String>::try_from(value.clone()).ok()),
    }
}

/// The text of one property value.
fn text(value: Option<&OwnedValue>) -> Option<String> {
    value
        .and_then(|value| <&str>::try_from(value).ok())
        .map(ToOwned::to_owned)
}
