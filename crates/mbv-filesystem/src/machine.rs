//! This machine's stable label, for the Service's per-machine state.

use std::fmt::{self, Display, Formatter};
use std::fs;
use std::path::Path;
use std::sync::OnceLock;

use md5::{Digest, Md5};

/// The machine-id file systemd writes at first boot.
const MACHINE_ID_PATH: &str = "/etc/machine-id";

/// The kernel's hostname file, read when there is no machine-id.
const HOSTNAME_PATH: &str = "/proc/sys/kernel/hostname";

/// The constant appended to the text, so the digest is not a bare machine-id hash.
const SALT: &str = "mbv-filesystem";

/// A hex `MD5` label for this machine.
///
/// The digest names a machine's Filesystem Service state. It is a stable label,
/// not a secret and not an identifier of a person.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MachineId(String);

impl MachineId {
    /// The digest as lowercase hex.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Display for MachineId {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// This machine's id, from `/etc/machine-id`, or the hostname when that is missing.
///
/// Cached once per process so repeated admission and playback checks do not
/// reread `/etc/machine-id` or rehash it.
#[must_use]
pub fn this_machine() -> MachineId {
    this_machine_cached().clone()
}

/// This machine's id as a static `&str`, sharing the same per-process cache as
/// [`this_machine`].
#[must_use]
pub fn this_machine_str() -> &'static str {
    this_machine_cached().as_str()
}

fn this_machine_cached() -> &'static MachineId {
    static MACHINE_ID: OnceLock<MachineId> = OnceLock::new();
    MACHINE_ID.get_or_init(|| machine_id_from(Path::new(MACHINE_ID_PATH)))
}

/// The id for the machine-id text at `machine_id_path`, or the hostname's when absent.
#[must_use]
pub fn machine_id_from(machine_id_path: &Path) -> MachineId {
    let text = read_text(machine_id_path)
        .or_else(|| read_text(Path::new(HOSTNAME_PATH)))
        .unwrap_or_default();
    let mut hasher = Md5::new();
    hasher.update(text.as_bytes());
    hasher.update(SALT.as_bytes());
    let digest: [u8; 16] = hasher.finalize().into();
    MachineId(format!("{:032x}", u128::from_be_bytes(digest)))
}

fn read_text(path: &Path) -> Option<String> {
    fs::read_to_string(path).ok()
}
