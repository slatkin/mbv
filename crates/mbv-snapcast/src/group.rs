//! The pure planners over the held Snapserver state: the group volume
//! function and its proportional change, and the two regroup forms. Each
//! planner reads `SnapState` or one `SnapGroup` and answers with the requests to
//! send; nothing here touches the wire.

use crate::dto::{SnapGroup, Snapclient};
use crate::rpc::{RpcRequest, RpcRequests};
use crate::state::SnapState;

/// One group's volume: the mean of its connected Snapclients' percents,
/// rounded. A connected Snapclient that reports no volume does not take part
/// in the mean. `None` when no connected Snapclient reports a volume.
#[must_use]
pub fn group_volume(group: &SnapGroup) -> Option<i64> {
    let (sum, count) = group
        .clients
        .iter()
        .filter(|client| client.connected == Some(true))
        .filter_map(volume_percent)
        .fold((0_i64, 0_i64), |(sum, count), percent| {
            (sum + percent, count + 1)
        });
    if count == 0 {
        return None;
    }
    Some(round_div(sum, count))
}

/// One Snapclient's proportional target in a group volume change: its id,
/// its current `muted` carried unchanged, and its scaled percent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupVolumeTarget {
    pub client_id: String,
    pub muted: bool,
    pub percent: i64,
}

/// The pure form of the proportional group volume change: each connected
/// Snapclient's scaled target percent. The caller builds the requests itself —
/// the Client core's slider coalescing decides per Snapclient whether its
/// target goes out now or waits pending. Empty when the group has no current
/// volume or no scalable Snapclient, or when old and new are equal.
#[must_use]
pub fn scaled_group_volume(group: &SnapGroup, new_percent: i64) -> Vec<GroupVolumeTarget> {
    let Some(old) = group_volume(group) else {
        return Vec::new();
    };
    if old == new_percent {
        return Vec::new();
    }
    group
        .clients
        .iter()
        .filter(|client| client.connected == Some(true))
        .filter_map(|client| {
            let volume = client.config.as_ref()?.volume.as_ref()?;
            let v = volume.percent;
            let scaled = if new_percent > old {
                v + round_div((100 - v) * (new_percent - old), 100 - old)
            } else {
                v - round_div(v * (old - new_percent), old)
            };
            Some(GroupVolumeTarget {
                client_id: client.id.clone(),
                muted: volume.muted,
                percent: scaled.clamp(0, 100),
            })
        })
        .collect()
}

/// Move several Snapclients into one group: one `Group.SetClients` for the
/// target group with its current members plus every named Snapclient not
/// already in it. One request covers them all, because several sequential
/// per-Snapclient requests would each plan from the same member list and
/// drop the others. `None` when the state holds no group with that id or
/// every named Snapclient already is a member.
#[must_use]
pub fn move_clients_into_group(
    rpc: &mut RpcRequests,
    state: &SnapState,
    client_ids: &[String],
    group_id: &str,
) -> Option<RpcRequest> {
    let group = state
        .server
        .groups
        .iter()
        .find(|group| group.id == group_id)?;
    let mut members: Vec<String> = group
        .clients
        .iter()
        .map(|client| client.id.clone())
        .collect();
    let before = members.len();
    for client_id in client_ids {
        if !members.iter().any(|member| member == client_id) {
            members.push(client_id.clone());
        }
    }
    if members.len() == before {
        return None;
    }
    Some(rpc.group_set_clients(&group.id, &members))
}

/// A group of its own for each of several Snapclients: one
/// `Group.SetClients` per source group with that group's members minus the
/// named Snapclients it holds. One request per group, because the removal
/// is a member-list rewrite and a group shared by two moved Snapclients
/// loses both in one edit. A group whose every member leaves gets the empty
/// member list: the Snapserver reads that as one new group per removed
/// Snapclient and deletes the emptied group. Unknown Snapclients are
/// skipped.
#[must_use]
pub fn move_clients_to_own_groups(
    rpc: &mut RpcRequests,
    state: &SnapState,
    client_ids: &[String],
) -> Vec<RpcRequest> {
    state
        .server
        .groups
        .iter()
        .filter_map(|group| {
            if !group
                .clients
                .iter()
                .any(|client| client_ids.contains(&client.id))
            {
                return None;
            }
            let members: Vec<String> = group
                .clients
                .iter()
                .filter(|client| !client_ids.contains(&client.id))
                .map(|client| client.id.clone())
                .collect();
            Some(rpc.group_set_clients(&group.id, &members))
        })
        .collect()
}

// Numerator over denominator, rounded to the nearest integer. Both sides
// are positive volumes, so half-up rounding is exact enough for a percent. A
// zero denominator — the mean at 100 on a rise, at 0 on a fall — leaves no
// room to scale, so the delta is zero.
fn round_div(numerator: i64, denominator: i64) -> i64 {
    if denominator == 0 {
        return 0;
    }
    (numerator + denominator / 2) / denominator
}

fn volume_percent(client: &Snapclient) -> Option<i64> {
    client
        .config
        .as_ref()?
        .volume
        .as_ref()
        .map(|volume| volume.percent)
}
