//! `Snapcast` Service protocol: mbv's view of the Snapserver JSON-RPC wire.
//!
//! Everything that knows the Snapserver protocol lives here and nowhere else:
//! the serde DTOs for the Snapserver objects, the outbound request builders,
//! the inbound frame parser, and the transport error type. The crate has no dependency on `mbv-client-core`,
//! a Client, or a UI crate. Shared HTTP and socket primitives live in
//! `mbv-net`.

mod dto;
mod error;
mod inbound;
mod rpc;
mod state;

#[doc(inline)]
pub use dto::{
    SnapGroup, SnapHost, SnapLastSeen, SnapServer, SnapStream, SnapVolume, Snapclient,
    SnapclientConfig, StreamProperties,
};
pub use error::SnapcastError;
#[doc(inline)]
pub use inbound::{Inbound, Notification, RpcId, parse_frame};
pub use rpc::{RpcRequest, RpcRequests, StreamControlCommand, batch};
pub use state::{PendingRequest, SnapState};
