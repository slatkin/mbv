//! Registry enumeration for the `PipeWire` output worker.
//!
//! The listener binds `Node` globals whose `media.class` is `Audio/Sink` (output devices) or
//! `Stream/Output/Audio` (stream candidates). It also binds the `default` `Metadata` global and
//! reads `default.audio.sink` from it. `global_remove` drops a node again.
//!
//! The Output priority rule (design D2) answers four of these events: `rule` decides, and this
//! module holds the state it reads and writes it out.
//!
//! Every output stream stays a candidate, matched or not: the `Snapcast` match can turn on after
//! the stream appears, and `SetSnapclientMatch(true)` must then reach it. The match decides
//! which candidates the placement writes address.
//!
//! The matching and the snapshot fold are plain functions over property maps, so a test
//! exercises them without a `PipeWire` daemon.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ptr;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use mbv_config::PriorityDevice;
use pipewire as pw;

use crate::placement::{
    MetadataWrite, Placement, Resolved, clear_writes, join_writes, place_writes,
    write_target_object,
};
use crate::rule;
use crate::{
    AudioOutputError, AudioOutputSnapshot, ChangeHook, ChoiceSource, OutputChoice, OutputDevice,
};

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
const OBJECT_SERIAL_KEY: &str = "object.serial";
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
    /// A `Stream/Output/Audio` node: a candidate for mbv's stream set.
    OutputStream,
    /// The `default` `Metadata` global that holds the session defaults.
    DefaultMetadata,
    /// Not the worker's business.
    None,
}

/// The state the registry listener folds its events into.
///
/// Serials stay inside the worker: the snapshot carries device names only, and a placement write
/// resolves the held `node.name` to the sink's current `object.serial` at that moment.
#[derive(Debug, Default)]
pub(crate) struct RegistryState {
    sinks: Vec<DeviceRecord>,
    streams: Vec<StreamRecord>,
    metadata_id: Option<u32>,
    default_sink: Option<String>,
    snapclient_match: bool,
    placement: Placement,
    /// The Output priority ranking, first preferred; empty by default (design D2).
    priority: Vec<PriorityDevice>,
    /// Whether the first registry roundtrip completed. The rule applies nothing before it
    /// (design D2).
    applied: bool,
}

#[derive(Debug)]
struct DeviceRecord {
    id: u32,
    device: OutputDevice,
    serial: Option<String>,
}

impl std::borrow::Borrow<OutputDevice> for DeviceRecord {
    fn borrow(&self) -> &OutputDevice {
        &self.device
    }
}

#[derive(Debug)]
struct StreamRecord {
    id: u32,
    applications: Applications,
}

/// The application properties that make a stream mbv's to move.
#[derive(Clone, Copy, Debug)]
struct Applications {
    mbv: bool,
    snapclient: bool,
}

impl Applications {
    fn read(props: &PropertyMap<'_>) -> Self {
        Self {
            mbv: props.get(APPLICATION_NAME_KEY).copied() == Some(MBV_APPLICATION_NAME),
            snapclient: props.get(APPLICATION_BINARY_KEY).copied() == Some(SNAPCLIENT_BINARY),
        }
    }

    fn matches(self, snapclient_match: bool) -> bool {
        self.mbv || (snapclient_match && self.snapclient)
    }
}

/// What one `global_remove` fold produced.
#[derive(Debug, Default)]
pub(crate) struct Removal {
    /// The removed global was the `default` Metadata object: its proxy is gone with it.
    pub(crate) metadata_removed: bool,
    /// The writes the removal asks for: the rule's new choice after the chosen sink left, or,
    /// before the first roundtrip, the clears for the keys that choice wrote.
    pub(crate) writes: Vec<MetadataWrite>,
}

impl RegistryState {
    /// Fold one `Audio/Sink` global into the device list.
    ///
    /// A sink that has no `node.name` is not a device: nothing can address it. A sink the ranking
    /// names runs the rule, which may move the streams and hold a `ChoiceSource::Priority` choice;
    /// any other sink writes nothing.
    pub(crate) fn add_sink(&mut self, id: u32, props: &PropertyMap<'_>) -> Vec<MetadataWrite> {
        let Some(device) = output_device(props) else {
            return Vec::new();
        };
        if self.sinks.iter().any(|sink| sink.id == id) {
            return Vec::new();
        }
        let ranked = rule::is_ranked(&self.priority, &device);
        let serial = props
            .get(OBJECT_SERIAL_KEY)
            .map(|serial| (*serial).to_string());
        self.sinks.push(DeviceRecord { id, device, serial });
        if ranked {
            self.apply_rule()
        } else {
            Vec::new()
        }
    }

    /// Fold one output stream candidate.
    ///
    /// A stream that matches the current set gets the held choice, so a stream that appears
    /// later plays where the earlier ones do. The writes are planned only: the session marks
    /// them written once the metadata proxy has actually applied them.
    pub(crate) fn add_stream(&mut self, id: u32, props: &PropertyMap<'_>) -> Vec<MetadataWrite> {
        if self.streams.iter().any(|stream| stream.id == id) {
            return Vec::new();
        }
        let matches = stream_matches(props, self.snapclient_match);
        self.streams.push(StreamRecord {
            id,
            applications: Applications::read(props),
        });
        if !matches {
            return Vec::new();
        }
        join_writes(self.resolved(), &[id])
    }

    /// Fold the `default` `Metadata` global, so its removal clears the default mark.
    pub(crate) fn add_metadata(&mut self, id: u32) {
        self.metadata_id = Some(id);
    }

    /// Fold one `global_remove`: drop the node, whether it is a device or a stream.
    ///
    /// The removal of the chosen sink runs the rule, which moves the streams to the next ranked
    /// sink that is present, or to the system default (design D2). With no choice, the removal of
    /// the system default sink runs the rule too. The rule writes nothing before the first
    /// roundtrip, which still clears the keys of the choice that left.
    pub(crate) fn remove_global(&mut self, id: u32) -> Removal {
        let removed_name = self
            .sinks
            .iter()
            .find(|sink| sink.id == id)
            .map(|sink| sink.device.name.as_str());
        let chosen_removed = removed_name.is_some_and(|name| self.placement.chosen() == Some(name));
        let default_removed =
            removed_name.is_some_and(|name| self.default_sink.as_deref() == Some(name));

        self.sinks.retain(|sink| sink.id != id);
        self.streams.retain(|stream| stream.id != id);
        self.placement.forget_stream(id);

        let metadata_removed = if self.metadata_id == Some(id) {
            self.metadata_id = None;
            self.default_sink = None;
            true
        } else {
            false
        };

        let writes = if chosen_removed && self.applied {
            self.apply_rule()
        } else if chosen_removed {
            clear_writes(&self.placement.release())
        } else if default_removed && self.placement.chosen().is_none() {
            self.apply_rule()
        } else {
            Vec::new()
        };

        Removal {
            metadata_removed,
            writes,
        }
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

    /// Fold a `Choose` command: hold the choice with its source, and write it to every matching
    /// stream.
    ///
    /// A command from a person is `ChoiceSource::User`. The writes resolve the sink to its
    /// `object.serial` now, so a sink that moves to another serial gets the new one on the next
    /// choice.
    pub(crate) fn choose(&mut self, sink_name: Option<String>) -> Vec<MetadataWrite> {
        self.set_choice(sink_name.map(|sink_name| OutputChoice {
            sink_name,
            source: ChoiceSource::User,
        }))
    }

    /// Fold a `SetPriority` command: keep the ranking, and apply it once the rule may apply.
    pub(crate) fn set_priority(&mut self, priority: Vec<PriorityDevice>) -> Vec<MetadataWrite> {
        self.priority = priority;
        self.apply_rule()
    }

    /// Note that the first registry roundtrip completed, and apply the rule once on the full
    /// device list.
    ///
    /// The rule applies nothing before this point, so the start moves the streams once instead of
    /// through each ranked sink in turn (design D2).
    pub(crate) fn mark_applied_roundtrip(&mut self) -> Vec<MetadataWrite> {
        self.applied = true;
        self.apply_rule()
    }

    /// Fold `SetSnapclientMatch`: match the streams again, and write the held choice to the ones
    /// the new flag adds.
    ///
    /// A `Snapcast` client that played before the flag turned on is already a candidate, so the
    /// held choice reaches it here even though it appeared earlier. A stream the new flag drops
    /// keeps no key from the placement: its clear goes out here.
    pub(crate) fn set_snapclient_match(&mut self, on: bool) -> Vec<MetadataWrite> {
        self.snapclient_match = on;
        let streams = self.matching_streams();
        let mut writes = clear_writes(&self.placement.take_unmatched(&streams));
        let unplaced: Vec<u32> = streams
            .iter()
            .copied()
            .filter(|stream| !self.placement.is_written(*stream))
            .collect();
        writes.extend(join_writes(self.resolved(), &unplaced));
        writes
    }

    /// Note the writes that actually landed on the metadata proxy: the ledger
    /// tracks keys that were written, never keys that were only planned, so a
    /// choice made while the proxy was unbound can still be re-applied on bind.
    pub(crate) fn mark_applied(&mut self, writes: &[MetadataWrite]) {
        self.placement.mark_written(&placed_subjects(writes));
    }

    /// The writes that carry the held choice to the matching streams that carry
    /// no key yet: run when the `default` Metadata proxy binds, so a choice made
    /// before the bind still reaches the streams that were already there.
    pub(crate) fn reapply_choice(&self) -> Vec<MetadataWrite> {
        let unplaced: Vec<u32> = self
            .matching_streams()
            .into_iter()
            .filter(|stream| !self.placement.is_written(*stream))
            .collect();
        join_writes(self.resolved(), &unplaced)
    }

    /// The snapshot to publish.
    pub(crate) fn snapshot(&self) -> AudioOutputSnapshot {
        AudioOutputSnapshot {
            sinks: self.sinks.iter().map(|sink| sink.device.clone()).collect(),
            default_sink: self.default_sink.clone(),
            chosen: self.placement.choice().cloned(),
        }
    }

    /// Run the Output priority rule over the current device list (design D2).
    ///
    /// The rule applies nothing before the first roundtrip. A verdict for the current choice
    /// writes nothing; a verdict for a sink holds it with `ChoiceSource::Priority` and writes the
    /// placement for every matching stream, as `choose` does; a verdict for the system default
    /// clears the keys and holds no source.
    fn apply_rule(&mut self) -> Vec<MetadataWrite> {
        if !self.applied {
            return Vec::new();
        }
        let choice = match rule::verdict(&self.priority, &self.sinks, self.placement.chosen()) {
            rule::Verdict::Unchanged => return Vec::new(),
            rule::Verdict::Ranked(sink_name) => Some(OutputChoice {
                sink_name,
                source: ChoiceSource::Priority,
            }),
            rule::Verdict::Default => None,
        };
        self.set_choice(choice)
    }

    /// Hold `choice` and write it to every matching stream; `None` is the system default, which
    /// clears the keys and sets no source.
    ///
    /// A choice the worker cannot place on now (a sink that is not listed, or that has no serial)
    /// is no choice: the streams follow the system default, so no key of the previous choice
    /// stays behind, and no source either.
    fn set_choice(&mut self, choice: Option<OutputChoice>) -> Vec<MetadataWrite> {
        self.placement.hold(choice);
        if self.resolved() == Resolved::Unlisted {
            self.placement.hold(None);
        }
        place_writes(self.resolved(), &self.matching_streams())
    }

    /// The ids of the streams the placement writes address.
    fn matching_streams(&self) -> Vec<u32> {
        self.streams
            .iter()
            .filter(|stream| stream.applications.matches(self.snapclient_match))
            .map(|stream| stream.id)
            .collect()
    }

    /// What the held choice resolves to: the chosen sink's serial, or the system default.
    fn resolved(&self) -> Resolved<'_> {
        let Some(chosen) = self.placement.chosen() else {
            return Resolved::Default;
        };
        self.sinks
            .iter()
            .find(|sink| sink.device.name == chosen)
            .and_then(|sink| sink.serial.as_deref())
            .map_or(Resolved::Unlisted, Resolved::Sink)
    }
}

/// The stream ids a set of writes puts a key on.
fn placed_subjects(writes: &[MetadataWrite]) -> Vec<u32> {
    writes
        .iter()
        .filter_map(|write| match write {
            MetadataWrite::Place { subject, .. } => Some(*subject),
            MetadataWrite::Clear { .. } => None,
        })
        .collect()
}

/// The bind decision for one global.
///
/// A sink is a device, any output stream is a placement candidate, and the named `default`
/// metadata is the session default object. Another application's stream is a candidate too: the
/// match decides the writes, not the bind.
pub(crate) fn bind_decision(object_type: &pw::types::ObjectType, props: &PropertyMap<'_>) -> Bind {
    match object_type {
        pw::types::ObjectType::Node => {
            if is_sink(props) {
                Bind::Sink
            } else if is_output_stream(props) {
                Bind::OutputStream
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

/// Whether a stream is one mbv moves, under the current `Snapcast` match.
fn stream_matches(props: &PropertyMap<'_>, snapclient_match: bool) -> bool {
    Applications::read(props).matches(snapclient_match)
}

fn is_sink(props: &PropertyMap<'_>) -> bool {
    props.get(MEDIA_CLASS_KEY).copied() == Some(SINK_CLASS)
}

fn is_output_stream(props: &PropertyMap<'_>) -> bool {
    props.get(MEDIA_CLASS_KEY).copied() == Some(STREAM_CLASS)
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
        bluetooth_address: crate::priority::bluetooth_address(name),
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

/// The worker's shared state: the registry facts, the held choice, and the metadata proxy.
///
/// The registry listener and the control listener both fold into this one session, so a command
/// and a registry event reach the same choice and the same writer.
pub(crate) struct Session {
    registry: Rc<RefCell<RegistryState>>,
    snapshot: Arc<Mutex<Option<AudioOutputSnapshot>>>,
    on_change: ChangeHook,
    metadata: Option<DefaultMetadata>,
}

impl Session {
    pub(crate) fn new(
        snapshot: Arc<Mutex<Option<AudioOutputSnapshot>>>,
        on_change: ChangeHook,
    ) -> Self {
        Self {
            registry: Rc::new(RefCell::new(RegistryState::default())),
            snapshot,
            on_change,
            metadata: None,
        }
    }

    /// Fold one classified global, then apply the placement writes it produced,
    /// marking only the writes that landed.
    pub(crate) fn fold_global(&mut self, bind: Bind, id: u32, props: &PropertyMap<'_>) {
        let writes = {
            let mut registry = self.registry.borrow_mut();
            match bind {
                Bind::Sink => registry.add_sink(id, props),
                Bind::OutputStream => registry.add_stream(id, props),
                Bind::DefaultMetadata => {
                    registry.add_metadata(id);
                    Vec::new()
                }
                Bind::None => Vec::new(),
            }
        };
        self.apply_and_mark(&writes);
    }

    /// Fold one `global_remove`.
    pub(crate) fn remove_global(&mut self, id: u32) {
        let removal = self.registry.borrow_mut().remove_global(id);
        if removal.metadata_removed {
            self.metadata = None;
        }
        self.apply_and_mark(&removal.writes);
    }

    /// Fold a `Choose` command.
    pub(crate) fn choose(&mut self, sink_name: Option<String>) {
        let writes = self.registry.borrow_mut().choose(sink_name);
        self.apply_and_mark(&writes);
    }

    /// Fold a `SetSnapclientMatch` command.
    pub(crate) fn set_snapclient_match(&mut self, on: bool) {
        let writes = self.registry.borrow_mut().set_snapclient_match(on);
        self.apply_and_mark(&writes);
    }

    /// Fold a `SetPriority` command: keep the ranking, and apply the rule if it may apply.
    pub(crate) fn set_priority(&mut self, priority: Vec<PriorityDevice>) {
        let writes = self.registry.borrow_mut().set_priority(priority);
        self.apply_and_mark(&writes);
    }

    /// Note the first registry roundtrip: the rule applies from now on.
    pub(crate) fn mark_applied_roundtrip(&mut self) {
        let writes = self.registry.borrow_mut().mark_applied_roundtrip();
        self.apply_and_mark(&writes);
    }

    /// Apply `writes` through the metadata proxy and mark what landed, so the
    /// placement ledger never names a key that was not written.
    fn apply_and_mark(&mut self, writes: &[MetadataWrite]) {
        let applied = self.apply(writes);
        self.registry.borrow_mut().mark_applied(&applied);
    }

    /// Bind the `default` `Metadata` global, once.
    pub(crate) fn bind_metadata(
        &mut self,
        registry: &pw::registry::RegistryRc,
        global: &pw::registry::GlobalObject<&pw::spa::utils::dict::DictRef>,
    ) {
        if self.metadata.is_some() {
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

        let property_state = Rc::clone(&self.registry);
        let property_snapshot = Arc::clone(&self.snapshot);
        let property_change = Rc::clone(&self.on_change);
        let property_listener = metadata
            .add_listener_local()
            .property(move |_subject, key, _type, value| {
                property_state.borrow_mut().apply_metadata(key, value);
                publish(&property_snapshot, &property_state, &property_change);
                0
            })
            .register();

        self.metadata = Some(DefaultMetadata {
            _listener: property_listener,
            proxy: metadata,
        });

        // A choice made before the proxy bound was held but never written:
        // re-run it over the matching streams that are already there, and mark
        // only what lands.
        let writes = self.registry.borrow().reapply_choice();
        self.apply_and_mark(&writes);
    }

    /// Apply placement writes through the bound `default` Metadata object,
    /// returning the writes that landed. With no proxy bound nothing lands and
    /// the caller marks nothing.
    fn apply(&self, writes: &[MetadataWrite]) -> Vec<MetadataWrite> {
        if writes.is_empty() {
            return Vec::new();
        }
        let Some(metadata) = self.metadata.as_ref() else {
            tracing::warn!(
                name: "audio_output.metadata.unbound",
                target: "audio_output",
                "no default PipeWire metadata bound; output placement writes skipped"
            );
            return Vec::new();
        };
        for write in writes {
            write_target_object(&metadata.proxy, write);
        }
        writes.to_vec()
    }
}

/// The installed registry listener, kept alive with the worker thread.
pub(crate) struct RegistryWatch {
    _listener: pw::registry::Listener,
}

/// The bound `default` `Metadata` proxy and its property listener.
///
/// The listener is declared before the proxy: Rust drops fields in declaration order, and the
/// listener unregisters its hook from the proxy's object. The proxy must therefore outlive its
/// listener, or the unregister touches a destroyed object.
struct DefaultMetadata {
    _listener: pw::metadata::MetadataListener,
    proxy: pw::metadata::Metadata,
}

/// Install the registry listener over `core` and publish one snapshot for the Client to drain.
pub(crate) fn install(
    core: &pw::core::CoreRc,
    session: &Rc<RefCell<Session>>,
) -> Result<RegistryWatch, AudioOutputError> {
    let registry = shared_registry(core)?;

    let global_session = Rc::clone(session);
    let global_registry = registry.clone();
    let remove_session = Rc::clone(session);

    let listener = registry
        .add_listener_local()
        .global(move |global| {
            let props = property_map(global.props);
            let bind = bind_decision(&global.type_, &props);
            if bind == Bind::DefaultMetadata {
                global_session
                    .borrow_mut()
                    .bind_metadata(&global_registry, global);
            }
            global_session
                .borrow_mut()
                .fold_global(bind, global.id, &props);
            publish_session(&global_session);
        })
        .global_remove(move |id| {
            remove_session.borrow_mut().remove_global(id);
            publish_session(&remove_session);
        })
        .register();

    // Publish the empty state now, so the Client drains a snapshot before the first event.
    publish_session(session);

    Ok(RegistryWatch {
        _listener: listener,
    })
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

/// Publish the session's state for the Client to drain, then call the change hook.
///
/// The hook runs once the session borrow is dropped, so it may read the worker again
/// (design D7).
pub(crate) fn publish_session(session: &RefCell<Session>) {
    let (registry, snapshot, on_change) = {
        let session = session.borrow();
        (
            Rc::clone(&session.registry),
            Arc::clone(&session.snapshot),
            Rc::clone(&session.on_change),
        )
    };
    publish(&snapshot, &registry, &on_change);
}

/// Publish `state` for the Client to drain, then call `on_change`.
///
/// Every publish site goes through here, so no snapshot leaves the worker without the hook
/// hearing about it. The lock is released before the hook runs. A poisoned lock publishes
/// nothing, so it calls nothing.
fn publish(
    snapshot: &Mutex<Option<AudioOutputSnapshot>>,
    state: &RefCell<RegistryState>,
    on_change: &ChangeHook,
) {
    let current = state.borrow().snapshot();
    if let Ok(mut slot) = snapshot.lock() {
        *slot = Some(current);
    } else {
        tracing::warn!(
            name: "audio_output.registry.snapshot_poisoned",
            target: "audio_output",
            "PipeWire output snapshot lock was poisoned; snapshot not published"
        );
        return;
    }
    on_change();
}

#[cfg(test)]
mod tests;
