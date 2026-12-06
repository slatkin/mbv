//! Registry enumeration for the `PipeWire` output worker.
//!
//! The listener binds `Node` globals whose `media.class` is `Audio/Sink` (output devices) or
//! `Stream/Output/Audio` with a D3 application match (mbv's own streams). It also binds the
//! `default` `Metadata` global and reads `default.audio.sink` from it. `global_remove` drops a
//! node again.
//!
//! The matching and the snapshot fold are plain functions over property maps, so a test
//! exercises them without a `PipeWire` daemon.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ptr;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use pipewire as pw;

use crate::{AudioOutputError, AudioOutputSnapshot, OutputDevice};

/// The `media.class` of a `PipeWire` output device.
const SINK_CLASS: &str = "Audio/Sink";
/// The `media.class` of a `PipeWire` output stream.
const STREAM_CLASS: &str = "Stream/Output/Audio";
/// The `application.name` that mpv sets from `--audio-client-name=mbv`.
const MBV_APPLICATION_NAME: &str = "mbv";
/// The `application.process.binary` of the `Snapcast` client.
const SNAPCLIENT_BINARY: &str = "snapclient";
/// The name of the global `Metadata` object that holds the session defaults.
const DEFAULT_METADATA_NAME: &str = "default";
/// The metadata key of the system default sink.
const DEFAULT_SINK_KEY: &str = "default.audio.sink";

const MEDIA_CLASS_KEY: &str = "media.class";
const NAME_KEY: &str = "node.name";
const DESCRIPTION_KEY: &str = "node.description";
const APPLICATION_NAME_KEY: &str = "application.name";
const APPLICATION_BINARY_KEY: &str = "application.process.binary";
const METADATA_NAME_KEY: &str = "metadata.name";

/// A global's properties, copied out of the registry or metadata event.
pub(crate) type PropertyMap<'a> = BTreeMap<&'a str, &'a str>;

/// What the listener must bind for one registry global.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Bind {
    /// An `Audio/Sink` node: an output device in the snapshot.
    Sink,
    /// One of mbv's output streams.
    LocalStream,
    /// The `default` `Metadata` global that holds the session defaults.
    DefaultMetadata,
    /// Not the worker's business.
    None,
}

/// The state the registry listener folds its events into.
///
/// Serials stay inside the worker: the snapshot carries device names only.
#[derive(Debug, Default)]
pub(crate) struct RegistryState {
    sinks: Vec<DeviceRecord>,
    streams: Vec<u32>,
    metadata_id: Option<u32>,
    default_sink: Option<String>,
    snapclient_match: bool,
}

#[derive(Debug)]
struct DeviceRecord {
    id: u32,
    device: OutputDevice,
}

impl RegistryState {
    /// The bind decision for one global under the current `Snapcast` match.
    pub(crate) fn classify(
        &self,
        object_type: &pw::types::ObjectType,
        props: &PropertyMap<'_>,
    ) -> Bind {
        bind_decision(object_type, props, self.snapclient_match)
    }

    /// Fold one `Audio/Sink` global into the device list.
    ///
    /// Returns `false` for a sink that has no `node.name`: nothing can address it.
    pub(crate) fn add_sink(&mut self, id: u32, props: &PropertyMap<'_>) -> bool {
        let Some(device) = output_device(props) else {
            return false;
        };
        if self.sinks.iter().all(|sink| sink.id != id) {
            self.sinks.push(DeviceRecord { id, device });
        }
        true
    }

    /// Fold one matching output stream global into the local stream list.
    pub(crate) fn add_stream(&mut self, id: u32) {
        if !self.streams.contains(&id) {
            self.streams.push(id);
        }
    }

    /// Fold the `default` `Metadata` global, so its removal clears the default mark.
    pub(crate) fn add_metadata(&mut self, id: u32) {
        self.metadata_id = Some(id);
    }

    /// Fold one `global_remove`: drop the node, whether it is a device or a stream.
    ///
    /// Returns `true` when the removed global was the `default` metadata: the worker then
    /// releases its proxy, and the default mark is gone with it.
    pub(crate) fn remove_global(&mut self, id: u32) -> bool {
        self.sinks.retain(|sink| sink.id != id);
        self.streams.retain(|stream| *stream != id);
        if self.metadata_id == Some(id) {
            self.metadata_id = None;
            self.default_sink = None;
            return true;
        }
        false
    }

    /// Fold one `default` metadata property event.
    ///
    /// `None` for the key means every property was removed.
    pub(crate) fn apply_metadata(&mut self, key: Option<&str>, value: Option<&str>) {
        match key {
            None => self.default_sink = None,
            Some(DEFAULT_SINK_KEY) => self.default_sink = value.and_then(default_sink_name),
            Some(_) => {}
        }
    }

    /// The snapshot to publish.
    pub(crate) fn snapshot(&self) -> AudioOutputSnapshot {
        AudioOutputSnapshot {
            sinks: self.sinks.iter().map(|sink| sink.device.clone()).collect(),
            default_sink: self.default_sink.clone(),
            chosen: None,
            local_streams: self.streams.len(),
        }
    }
}

/// The bind decision for one global under `snapclient_match`.
///
/// A stream matches mpv by `application.name`, and the `Snapcast` client by
/// `application.process.binary` while the `Snapcast` match is on. Another application's stream
/// never matches.
pub(crate) fn bind_decision(
    object_type: &pw::types::ObjectType,
    props: &PropertyMap<'_>,
    snapclient_match: bool,
) -> Bind {
    match object_type {
        pw::types::ObjectType::Node => {
            if is_sink(props) {
                Bind::Sink
            } else if is_output_stream(props) && stream_matches(props, snapclient_match) {
                Bind::LocalStream
            } else {
                Bind::None
            }
        }
        pw::types::ObjectType::Metadata => {
            if props.get(METADATA_NAME_KEY).copied() == Some(DEFAULT_METADATA_NAME) {
                Bind::DefaultMetadata
            } else {
                Bind::None
            }
        }
        _ => Bind::None,
    }
}

fn is_sink(props: &PropertyMap<'_>) -> bool {
    props.get(MEDIA_CLASS_KEY).copied() == Some(SINK_CLASS)
}

fn is_output_stream(props: &PropertyMap<'_>) -> bool {
    props.get(MEDIA_CLASS_KEY).copied() == Some(STREAM_CLASS)
}

fn stream_matches(props: &PropertyMap<'_>, snapclient_match: bool) -> bool {
    if props.get(APPLICATION_NAME_KEY).copied() == Some(MBV_APPLICATION_NAME) {
        return true;
    }
    snapclient_match && props.get(APPLICATION_BINARY_KEY).copied() == Some(SNAPCLIENT_BINARY)
}

/// The device a sink global describes.
///
/// `node.name` is the only key that the placement writes use, so a sink without it is not a
/// device the worker can list. A sink without `node.description` is described by its name.
pub(crate) fn output_device(props: &PropertyMap<'_>) -> Option<OutputDevice> {
    let name = props
        .get(NAME_KEY)
        .copied()
        .filter(|name| !name.is_empty())?;
    let description = props
        .get(DESCRIPTION_KEY)
        .copied()
        .filter(|description| !description.is_empty())
        .unwrap_or(name);
    Some(OutputDevice {
        name: name.to_string(),
        description: description.to_string(),
    })
}

/// The sink name inside a `default.audio.sink` value.
///
/// The value is a small JSON object: `{"name":"<node.name>"}`.
pub(crate) fn default_sink_name(value: &str) -> Option<String> {
    let (_, rest) = value.split_once("\"name\"")?;
    let rest = rest.trim_start().strip_prefix(':')?.trim_start();
    let rest = rest.strip_prefix('"')?;

    let mut name = String::new();
    let mut escaped = false;
    for character in rest.chars() {
        if escaped {
            name.push(character);
            escaped = false;
            continue;
        }
        match character {
            '\\' => escaped = true,
            '"' => return (!name.is_empty()).then_some(name),
            other => name.push(other),
        }
    }
    None
}

/// The installed registry listener, kept alive with the worker thread.
pub(crate) struct RegistryWatch {
    _listener: pw::registry::Listener,
}

/// The bound `default` `Metadata` proxy and its property listener.
struct DefaultMetadata {
    _metadata: pw::metadata::Metadata,
    _listener: pw::metadata::MetadataListener,
}

/// Install the registry listener over `core` and publish one snapshot for the Client to drain.
pub(crate) fn install(
    core: &pw::core::CoreRc,
    snapshot: &Arc<Mutex<Option<AudioOutputSnapshot>>>,
) -> Result<RegistryWatch, AudioOutputError> {
    let registry = shared_registry(core)?;
    let state = Rc::new(RefCell::new(RegistryState::default()));
    let default_metadata = Rc::new(RefCell::new(None));

    let global_state = Rc::clone(&state);
    let global_snapshot = Arc::clone(snapshot);
    let global_metadata = Rc::clone(&default_metadata);
    let global_registry = registry.clone();
    let remove_state = Rc::clone(&state);
    let remove_snapshot = Arc::clone(snapshot);
    let remove_metadata = Rc::clone(&default_metadata);

    let listener = registry
        .add_listener_local()
        .global(move |global| {
            let props = property_map(global.props);
            let bind = global_state.borrow().classify(&global.type_, &props);
            match bind {
                Bind::Sink => {
                    if !global_state.borrow_mut().add_sink(global.id, &props) {
                        return;
                    }
                }
                Bind::LocalStream => global_state.borrow_mut().add_stream(global.id),
                Bind::DefaultMetadata => {
                    global_state.borrow_mut().add_metadata(global.id);
                    bind_default_metadata(
                        &global_registry,
                        &global_metadata,
                        global,
                        &global_state,
                        &global_snapshot,
                    );
                    return;
                }
                Bind::None => return,
            }
            publish(&global_snapshot, &global_state.borrow());
        })
        .global_remove(move |id| {
            let default_metadata_removed = remove_state.borrow_mut().remove_global(id);
            if default_metadata_removed {
                remove_metadata.borrow_mut().take();
            }
            publish(&remove_snapshot, &remove_state.borrow());
        })
        .register();

    // Publish the empty state now, so the Client drains a snapshot before the first event.
    publish(snapshot, &state.borrow());

    Ok(RegistryWatch {
        _listener: listener,
    })
}

/// Bind the `default` `Metadata` global and fold its property events into `state`.
fn bind_default_metadata(
    registry: &pw::registry::RegistryRc,
    slot: &Rc<RefCell<Option<DefaultMetadata>>>,
    global: &pw::registry::GlobalObject<&pw::spa::utils::dict::DictRef>,
    state: &Rc<RefCell<RegistryState>>,
    snapshot: &Arc<Mutex<Option<AudioOutputSnapshot>>>,
) {
    if slot.borrow().is_some() {
        return;
    }

    let Ok(metadata) = registry.bind::<pw::metadata::Metadata, _>(global) else {
        tracing::warn!(
            name: "audio_output.registry.bind_metadata",
            target: "audio_output",
            "failed to bind the default PipeWire metadata"
        );
        return;
    };

    let property_state = Rc::clone(state);
    let property_snapshot = Arc::clone(snapshot);
    let property_listener = metadata
        .add_listener_local()
        .property(move |_subject, key, _type, value| {
            property_state.borrow_mut().apply_metadata(key, value);
            publish(&property_snapshot, &property_state.borrow());
            0
        })
        .register();

    *slot.borrow_mut() = Some(DefaultMetadata {
        _metadata: metadata,
        _listener: property_listener,
    });
}

/// The registry as a shared handle, so the listener closures can bind a global.
fn shared_registry(core: &pw::core::CoreRc) -> Result<pw::registry::RegistryRc, AudioOutputError> {
    let registry = core.get_registry().map_err(|source| {
        AudioOutputError::operation(
            "audio_output.registry",
            "failed to get the PipeWire registry",
            Box::new(source),
        )
    })?;
    let pointer = ptr::NonNull::new(registry.as_raw_ptr())
        .ok_or(pw::Error::NoMemory)
        .map_err(|source| {
            AudioOutputError::operation(
                "audio_output.registry",
                "failed to get the PipeWire registry",
                Box::new(source),
            )
        })?;

    // SAFETY: `pointer` is the live `pw_registry` of the connected core. `std::mem::forget`
    // gives up the box's ownership, so `RegistryRc` is the only owner and destroys it once.
    let shared = unsafe { pw::registry::RegistryRc::from_raw(pointer, core.clone()) };
    std::mem::forget(registry);
    Ok(shared)
}

/// Copy a registry global's properties into a plain map.
fn property_map(props: Option<&pw::spa::utils::dict::DictRef>) -> PropertyMap<'_> {
    props.map(|dict| dict.iter().collect()).unwrap_or_default()
}

/// Publish `state` for the Client to drain.
fn publish(snapshot: &Mutex<Option<AudioOutputSnapshot>>, state: &RegistryState) {
    match snapshot.lock() {
        Ok(mut slot) => *slot = Some(state.snapshot()),
        Err(_) => {
            tracing::warn!(
                name: "audio_output.registry.snapshot_poisoned",
                target: "audio_output",
                "PipeWire output snapshot lock was poisoned; snapshot not published"
            );
        }
    }
}

#[cfg(test)]
mod tests;
