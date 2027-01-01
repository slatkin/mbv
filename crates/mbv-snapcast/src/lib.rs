//! `Snapcast` Service protocol: mbv's view of the Snapserver JSON-RPC wire.
//!
//! Everything that knows the Snapserver protocol lives here and nowhere else:
//! the serde DTOs for the Snapserver objects, the outbound request builders,
//! the inbound frame parser, and the transport error type. The crate has no dependency on `mbv-client-core`,
//! a Client, or a UI crate. Shared HTTP and socket primitives live in
//! `mbv-net`.

mod coalesce;
mod display;
mod dto;
mod endpoint;
mod error;
mod group;
mod inbound;
mod rpc;
mod snapclient;
mod state;
mod worker;

pub use coalesce::Coalesced;
pub use display::{client_label, group_label, stream_controls, stream_text};
#[doc(inline)]
pub use dto::{
    SnapGroup, SnapHost, SnapServer, SnapStream, SnapVolume, Snapclient, SnapclientConfig,
    StreamProperties,
};
pub use endpoint::{ClientCert, Endpoint, TlsOptions};
pub use error::SnapcastError;
pub use group::{
    GroupVolumeTarget, group_volume, move_clients_into_group, move_clients_to_own_groups,
    scaled_group_volume,
};
#[doc(inline)]
pub use inbound::{Inbound, Notification, RpcId, parse_frame};
pub use rpc::{RpcRequest, RpcRequests, StreamControlCommand, batch};
pub use snapclient::{
    ChildStatus, CommandLine, Decision, Launcher, Mixer, PlayHereSetting, Player, ProcessHandle,
    SnapclientOptions, Supervisor, Trigger, command_line, decide, host_id, host_id_from,
};
pub use state::{PendingRequest, SnapState};
#[cfg(any(test, feature = "test"))]
#[doc(hidden)]
pub use worker::Outbound;
pub use worker::{SnapcastEvent, SnapcastSender, start, validate};
