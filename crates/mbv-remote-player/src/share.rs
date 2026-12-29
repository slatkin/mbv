//! What a Client asks its per-user Owner to serve for a peer, and the local
//! address it names (change `add-filesystem-service`, design D8, D10).
//!
//! Only the per-user Owner advertises `filesystem-share`, and only on its Unix
//! socket, so a Client never asks a packaged `mbvd` or another machine's Owner
//! to share a file it does not hold. A share URL carries a token, so this
//! module logs and prints none of them.

use std::net::{IpAddr, Ipv4Addr};

use mbv_ctrl::{CtrlCmd, FilesystemTrackRef};

use crate::error::RemotePlayerError;
use crate::{RemotePlayer, SocketStream};

#[cfg(test)]
mod tests;

impl RemotePlayer {
    /// Whether the Owner takes `CtrlCmd::ShareFilesystemTracks`: the
    /// `filesystem-share` capability of the handshake (design D8 of
    /// `add-filesystem-service`).
    #[must_use]
    pub fn supports_filesystem_share(&self) -> bool {
        self.supports(mbv_ctrl::CTRL_CAP_FILESYSTEM_SHARE)
    }

    /// The address of this machine that this link's control connection leaves
    /// from: the socket's own local address for a TCP endpoint, and the
    /// loopback address for a Unix endpoint, whose owner is on this machine but
    /// may run as another user (design D10 of `add-filesystem-service`). A link
    /// that holds no control socket — a stand-in, or one already disconnected —
    /// answers the loopback address.
    ///
    /// # Panics
    ///
    /// Panics if the control-socket handle is poisoned: an earlier holder
    /// panicked while it held it.
    #[must_use]
    pub fn local_ip(&self) -> IpAddr {
        let loopback = IpAddr::V4(Ipv4Addr::LOCALHOST);
        let stream = self.control_stream.lock().unwrap();
        match stream.as_ref() {
            Some(SocketStream::Tcp(stream)) => match stream.local_addr() {
                Ok(addr) => addr.ip(),
                Err(error) => {
                    tracing::warn!(name: "remote.control.local_address.failed", target: "remote", error = %error, "the control socket reported no local address; the share names the loopback address");
                    loopback
                }
            },
            Some(SocketStream::Unix(_)) | None => loopback,
        }
    }

    /// Send a Filesystem share request for `tracks` on `addr`, and return the
    /// id its answer carries: the Owner answers `FilesystemTracksShared` with
    /// one share per track in request order, or `FilesystemShareRejected` for
    /// the first track it refuses (design D8 of `add-filesystem-service`). The
    /// request that carries the id pumps that answer off this link.
    ///
    /// # Errors
    ///
    /// Returns [`RemotePlayerError::queue_operation`] when the command could
    /// not reach the Owner.
    pub fn share_filesystem_tracks(
        &self,
        addr: IpAddr,
        tracks: Vec<FilesystemTrackRef>,
    ) -> Result<u64, RemotePlayerError> {
        let op = self.mint_queue_op_id().0;
        if !self.send_ctrl_cmd(CtrlCmd::ShareFilesystemTracks { op, addr, tracks }) {
            return Err(RemotePlayerError::queue_operation(
                "the Filesystem share request did not reach the local Owner",
            ));
        }
        Ok(op)
    }
}
