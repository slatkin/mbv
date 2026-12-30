//! The Filesystem share a Cast load needs (change `add-filesystem-service`,
//! design D10). A receiver fetches media itself, so a track whose file this
//! machine holds is served from the Owner's share listener on the local address
//! that routes to that receiver, and a track another machine shared is handed
//! over as it is.
//!
//! The registry is the only way a file reaches a receiver. It checks a track
//! against the folders this Owner serves, and a queue item can arrive from a
//! peer naming any `library` and `path` with this machine's origin, so a track
//! the registry refuses stays uncastable: its path never reaches the receiver.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, UdpSocket};

use mbv_filesystem::{PlayTarget, play_target};
use mbv_queue::{FilesystemQueueItem, QueueItem};

use super::PlaybackOutput;
use crate::ShareRegistry;
use crate::cast_resolve::FilesystemCastShare;
use crate::filesystem_share::{ShareError, ShareRefusalReason, ShareTrack};

/// The Filesystem share `item`'s Cast load hands the receiver (design D10), or
/// `None` for an item of another kind.
///
/// Runs on the event-loop thread, before the resolve thread starts: the
/// registry is the loop's, and minting a share reads the file system, mints a
/// token, and binds the receiver's address's listener when it has none.
pub(super) fn cast_share(
    registry: Option<&mut ShareRegistry>,
    output: &PlaybackOutput,
    item: &QueueItem,
) -> Option<FilesystemCastShare> {
    let QueueItem::Filesystem(track) = item else {
        return None;
    };
    let folders = registry
        .as_deref()
        .map_or(&[][..], ShareRegistry::local_folders);
    Some(
        match play_target(track, &mbv_filesystem::this_machine(), folders) {
            // Another machine holds the file the item names, so the item's own
            // share is the only source: this Owner serves none of that machine's
            // folders, and a share minted here would be refused (design D10).
            Some(PlayTarget::Url(share)) => FilesystemCastShare::Shared(share),
            // A file on this machine reaches the receiver only through the
            // registry's share (design D7).
            Some(PlayTarget::File(_file)) => shared_file(registry, track, output),
            // Neither a readable file here nor a share: the receiver has nowhere
            // to fetch it from.
            None => FilesystemCastShare::Refused(format!(
                "\"{}\" has no share, and its file is not a readable audio file in a folder this Owner serves",
                track.title
            )),
        },
    )
}

/// The share the Owner mints for `track` on the address that routes to the
/// output's receiver (design D10), or why it has none.
fn shared_file(
    registry: Option<&mut ShareRegistry>,
    track: &FilesystemQueueItem,
    output: &PlaybackOutput,
) -> FilesystemCastShare {
    let PlaybackOutput::Cast(cast) = output else {
        return FilesystemCastShare::Refused(format!(
            "\"{}\" has no Cast receiver to be shared with",
            track.title
        ));
    };
    let Some(registry) = registry else {
        return FilesystemCastShare::Refused(format!(
            "\"{}\" is on this machine, and this Owner serves no Filesystem folders",
            track.title
        ));
    };
    let Some(addr) = local_ip(&cast.receiver.host, cast.receiver.port) else {
        return FilesystemCastShare::Refused(format!(
            "\"{}\" is on this machine, and this Owner found no local address that reaches the receiver",
            track.title
        ));
    };
    // The item's own `library` and `path`, exactly as the queue holds them:
    // the registry is what decides whether they name a file of a folder this
    // Owner serves, so a peer's path is checked rather than trusted.
    let requested = [ShareTrack {
        library: track.library.clone(),
        path: track.path.clone(),
    }];
    match registry.share(&requested, addr) {
        Ok(mut shares) => match shares.pop() {
            Some(share) => FilesystemCastShare::Shared(share),
            // The registry answers one share for each track it was given.
            None => FilesystemCastShare::Refused(format!(
                "\"{}\" has no share a receiver can fetch",
                track.title
            )),
        },
        Err(ShareError::Refused(refusal)) => FilesystemCastShare::Refused(format!(
            "\"{}\" can't be shared here: {}",
            track.title,
            refusal_rule(refusal.reason)
        )),
        Err(ShareError::ListenerUnavailable(_error)) => FilesystemCastShare::Refused(format!(
            "\"{}\" can't be shared here: no share listener could bind on the receiver's address",
            track.title
        )),
    }
}

/// The rule a [`ShareRefusalReason`] names, as a reader of the uncastable
/// report reads it.
fn refusal_rule(reason: ShareRefusalReason) -> &'static str {
    match reason {
        ShareRefusalReason::ServiceDisabled => "the Filesystem Service is disabled",
        ShareRefusalReason::LibraryNotAdded => "its folder is not one this Owner serves",
        ShareRefusalReason::OutsideLibrary => "its path is outside that folder",
        ShareRefusalReason::NotAudioFile => "it is not an audio file",
        ShareRefusalReason::Unreadable => "it cannot be read",
    }
}

/// The local address that routes to the receiver at `host:port` (design D10):
/// an OS route lookup. The probe socket is bound to the receiver's own address
/// family and connected to it, so the kernel picks the interface it would send
/// on, and `local_addr` names this machine's address there. Nothing is sent.
///
/// `host` is a receiver address as discovery found it, an IP literal, so no
/// name resolution runs on the event-loop thread.
fn local_ip(host: &str, port: u16) -> Option<IpAddr> {
    let receiver: IpAddr = host.parse().ok()?;
    let probe = UdpSocket::bind(wildcard(receiver)).ok()?;
    probe.connect(SocketAddr::new(receiver, port)).ok()?;
    let local = probe.local_addr().ok()?.ip();
    // An unspecified answer names no address a receiver could reach.
    (!local.is_unspecified()).then_some(local)
}

/// The wildcard bind address of `receiver`'s family: a probe socket connects
/// only to an address of the family it is bound to.
fn wildcard(receiver: IpAddr) -> SocketAddr {
    match receiver {
        IpAddr::V4(_) => SocketAddr::from((Ipv4Addr::UNSPECIFIED, 0)),
        IpAddr::V6(_) => SocketAddr::from((Ipv6Addr::UNSPECIFIED, 0)),
    }
}
