//! Local disk reads for mbv's Filesystem Service.
//!
//! This crate is the one seam that touches a library folder, so the daemon and
//! every Client share a single read contract. `folder` lists one directory,
//! `audio` classifies a path by its extension alone, `track` reads a file's
//! facts, `cover` names an album's cover image, `music` maps a library's folders
//! to the neutral Music rows, `machine` names this machine, and `play` picks
//! where a Player owner plays one queued track from. It carries no Client, ctrl,
//! or daemon dependency.

mod audio;
mod cover;
mod error;
mod folder;
mod machine;
mod music;
mod play;
mod track;

#[doc(inline)]
pub use audio::{audio_content_type, is_audio};
#[doc(inline)]
pub use cover::{Cover, album_cover, embedded_picture};
#[doc(inline)]
pub use error::FilesystemError;
#[doc(inline)]
pub use folder::{Entry, list_folder};
#[doc(inline)]
pub use machine::{MachineId, machine_id_from, this_machine, this_machine_str};
#[doc(inline)]
pub use music::{
    FolderBranch, FolderListing, album_tracks, folder_entries, folder_tracks, music_albums,
    music_groups,
};
#[doc(inline)]
pub use play::{PlayTarget, canonical_folders, play_target, play_target_in_canonical};
#[doc(inline)]
pub use track::{TrackFacts, read_track};
