//! `Subsonic` Service protocol: mbv's view of the Subsonic REST wire.
//!
//! Everything that knows the Subsonic protocol lives here and nowhere else:
//! the token authentication, the URL builders, the serde DTOs for the
//! `subsonic-response` envelope and the folder view, the bounded client, the
//! mapping to the Service-neutral Music rows, and the transport error type.
//! The crate has no dependency on `mbv-client-core`, a Client, or a UI crate.
//! Shared HTTP primitives live in `mbv-net`.

mod error;

pub use error::SubsonicError;
