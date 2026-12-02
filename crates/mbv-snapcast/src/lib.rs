//! `Snapcast` Service protocol: mbv's view of the Snapserver JSON-RPC wire.
//!
//! Everything that knows the Snapserver protocol lives here and nowhere else:
//! the serde DTOs for the Snapserver objects, the outbound request builders,
//! the inbound frame parser, and the transport error type. The crate has no dependency on `mbv-client-core`,
//! a Client, or a UI crate. Shared HTTP and socket primitives live in
//! `mbv-net`.

mod coalesce;
mod dto;
mod error;
mod group;
mod inbound;
mod rpc;
mod snapclient;
mod state;
mod worker;

pub use coalesce::Coalesced;
#[doc(inline)]
pub use dto::{
    SnapGroup, SnapHost, SnapLastSeen, SnapServer, SnapStream, SnapVolume, Snapclient,
    SnapclientConfig, StreamProperties,
};
pub use error::SnapcastError;
pub use group::{
    GroupVolumeTarget, group_volume, move_clients_into_group, move_clients_to_own_groups,
    move_into_group, move_to_own_group, scaled_group_volume, set_group_volume,
};
#[doc(inline)]
pub use inbound::{Inbound, Notification, RpcId, parse_frame};
pub use rpc::{RpcRequest, RpcRequests, StreamControlCommand, batch};
pub use snapclient::{
    ChildStatus, CommandLine, Decision, Launcher, PlayHereSetting, ProcessHandle, Supervisor,
    Trigger, command_line, decide, host_id, host_id_from,
};
pub use state::{PendingRequest, SnapState};
#[cfg(any(test, feature = "test"))]
#[doc(hidden)]
pub use worker::Outbound;
pub use worker::{SnapcastEvent, SnapcastSender, start, validate, ws_url};
