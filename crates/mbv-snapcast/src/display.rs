//! The display rules for Snapserver objects: the label a Snapclient and a group
//! show, the play controls a stream allows, and the metadata text a stream
//! paints. Every Client reads these rules from here, so no rule exists twice.

use serde_json::Value;

use crate::dto::{SnapGroup, Snapclient, StreamProperties};
use crate::rpc::StreamControlCommand;

/// The display label of one Snapclient: its configured name, its host name,
/// or its id. The projection and the change toasts name a Snapclient the same
/// way.
#[must_use]
pub fn client_label(client: &Snapclient) -> String {
    if let Some(config) = &client.config
        && !config.name.is_empty()
    {
        return config.name.clone();
    }
    if let Some(host) = &client.host
        && let Some(name) = &host.name
        && !name.is_empty()
    {
        return name.clone();
    }
    client.id.clone()
}

/// The display label of one group: its configured name, else the display
/// label of its first connected Snapclient, else its id.
#[must_use]
pub fn group_label(group: &SnapGroup) -> String {
    if let Some(name) = &group.name
        && !name.is_empty()
    {
        return name.clone();
    }
    if let Some(client) = group
        .clients
        .iter()
        .find(|client| client.connected.unwrap_or(false))
    {
        return client_label(client);
    }
    group.id.clone()
}

/// The play controls a stream's properties allow, in paint order: none unless
/// the stream allows control, then each of play, pause, next, and previous
/// whose own flag allows it.
#[must_use]
pub fn stream_controls(properties: Option<&StreamProperties>) -> Vec<StreamControlCommand> {
    let Some(properties) = properties else {
        return Vec::new();
    };
    if !properties.can_control.unwrap_or(false) {
        return Vec::new();
    }
    [
        (properties.can_play, StreamControlCommand::Play),
        (properties.can_pause, StreamControlCommand::Pause),
        (properties.can_go_next, StreamControlCommand::Next),
        (properties.can_go_previous, StreamControlCommand::Previous),
    ]
    .into_iter()
    .filter(|(allowed, _)| allowed.unwrap_or(false))
    .map(|(_, command)| command)
    .collect()
}

/// One display string a stream's metadata carries under `key`: a string
/// value, or the first string of an array (the server reports `artist` as an
/// array). An empty value is no value.
#[must_use]
pub fn stream_text(metadata: &Value, key: &str) -> Option<String> {
    match metadata.get(key)? {
        Value::String(text) if !text.is_empty() => Some(text.clone()),
        Value::Array(items) => items
            .iter()
            .find_map(Value::as_str)
            .filter(|text| !text.is_empty())
            .map(str::to_owned),
        _ => None,
    }
}
