//! The `BlueZ` watcher (design D4): the paired audio devices `org.bluez`
//! reports on the system bus.
//!
//! One thread runs a current-thread tokio runtime, as the MPRIS publisher does,
//! because `zbus` is asynchronous. The watcher reads
//! `org.freedesktop.DBus.ObjectManager.GetManagedObjects` once, follows
//! `InterfacesAdded`, `InterfacesRemoved`, and `PropertiesChanged`, and
//! publishes the filtered list through [`BluezWatcher`]. A missing system bus
//! or a bus without `org.bluez` publishes an empty list and logs one warning.
//!
//! Non-test builds only, as the MPRIS publisher is: no test may touch the real
//! system bus. The filter and the property merge this module feeds are plain
//! values in the parent module and stay unit-tested.

use std::collections::HashMap;
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;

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

/// One object's property values, as the bus delivers them.
type PropertyMap = HashMap<String, OwnedValue>;

/// The interfaces one object holds, each with its property values.
type Interfaces = HashMap<String, PropertyMap>;

/// Every object the object manager reported, keyed by object path.
type ManagedObjects = HashMap<OwnedObjectPath, Interfaces>;

/// The newest state of each device, keyed by its object path.
type Devices = HashMap<String, DeviceState>;

/// The signal stream and the device states it describes, once the watch opens.
type Opened = (MessageStream, Devices);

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

/// Follows `org.bluez` until the bus drops, publishing after each message.
async fn run(cell: Arc<Mutex<Vec<PairedAudioDevice>>>, on_change: impl Fn()) {
    match open().await {
        Ok((mut stream, devices)) => follow(&mut stream, devices, &cell, &on_change).await,
        Err(error) => {
            publish(&cell, Vec::new(), &on_change);
            tracing::warn!(
                name: "bluez.watch.unavailable",
                target: "bluez",
                error = %error,
                "no BlueZ on the system bus; publishing no Bluetooth devices"
            );
        }
    }
}

/// Opens the watch: the signal stream first, then the objects it describes.
///
/// The stream is created before the initial call, so a change made while the
/// two run is queued rather than missed.
async fn open() -> zbus::Result<Opened> {
    let connection = zbus::Connection::system().await?;
    let stream = MessageStream::for_match_rule(bluez_signals()?, &connection, None).await?;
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
    Ok((stream, devices))
}

/// The one match rule that selects every signal `org.bluez` emits.
fn bluez_signals() -> zbus::Result<zbus::OwnedMatchRule> {
    Ok(MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .sender(BLUEZ)?
        .build()
        .into())
}

/// Applies every message to `devices` and publishes the filtered list.
async fn follow(
    stream: &mut MessageStream,
    mut devices: Devices,
    cell: &Arc<Mutex<Vec<PairedAudioDevice>>>,
    on_change: &impl Fn(),
) {
    publish(cell, audio_devices(&devices), on_change);
    while let Some(message) = next_message(stream).await {
        let Ok(message) = message else {
            break;
        };
        apply_message(&mut devices, &message);
        publish(cell, audio_devices(&devices), on_change);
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
