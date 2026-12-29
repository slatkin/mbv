//! Local disk reads for mbv's Filesystem Service.
//!
//! This crate is the one seam that touches a library folder, so the daemon and
//! every Client share a single read contract. `folder` lists one directory,
//! `audio` classifies a path by its extension alone, and `machine` names this
//! machine. It carries no Client, ctrl, or daemon dependency.

mod audio;
mod error;
mod folder;
mod machine;

#[doc(inline)]
pub use audio::{audio_content_type, is_audio};
#[doc(inline)]
pub use error::FilesystemError;
#[doc(inline)]
pub use folder::{Entry, list_folder};
#[doc(inline)]
pub use machine::{MachineId, machine_id_from, this_machine};
