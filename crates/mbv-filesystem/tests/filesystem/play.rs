//! `play_target` picks this machine's file, the item's share, or nothing.

use std::fs;
use std::path::{Path, PathBuf};

use mbv_filesystem::{MachineId, PlayTarget, machine_id_from, play_target};
use mbv_queue::{FilesystemQueueItem, FilesystemShare};
use rstest::rstest;

use crate::filesystem::scratch;

/// Another machine's id, which no case's library belongs to.
const OTHER_MACHINE: &str = "machine-b";

/// The share URL the sharing cases carry.
const SHARE_URL: &str = "http://192.168.1.5:41234/fs/0a1b2c3d-token";

/// The track path every case names, relative to its library.
const TRACK_PATH: &str = "Artist/Album/01 - Track.flac";

/// The cover image beside the track: a readable file that is no audio.
const COVER_PATH: &str = "Artist/Album/cover.jpg";

/// The file a climbing case aims at: one beside the library folder.
const OUTSIDE_FILE: &str = "outside.flac";

/// The machine a case's item says holds its file.
enum Origin {
    /// The machine the test calls its own.
    This,
    /// Another machine.
    Other,
}

/// The path a case's item names.
enum TrackPath {
    /// The track inside the item's library.
    Track,
    /// The cover image inside the item's library, which is no audio file.
    Cover,
    /// The file beside the library, climbed to with `..`.
    Climbing,
    /// The file beside the library, named absolutely.
    Absolute,
}

/// The folders the owner has added for local playback.
enum Folders {
    /// The item's own library folder.
    Library,
    /// A folder beside the library, which holds none of the case's files.
    Sibling,
}

/// One case: whose machine holds the file, whether the track is on disk, the
/// path its item names, the share it carries, and the folders the owner has
/// added.
struct Case {
    /// The scratch directory name, one per case.
    name: &'static str,
    /// The machine the item says holds its file.
    origin: Origin,
    /// Whether the track inside the library is on disk and readable.
    on_disk: bool,
    /// The path the item names.
    path: TrackPath,
    /// The share URL the item carries, when it carries one.
    share: Option<&'static str>,
    /// The folders the owner has added.
    folders: Folders,
}

impl Case {
    /// The item a case queues: one track of the case's library, on the machine
    /// its origin names.
    fn item(&self, root: &Path, this_machine: &MachineId) -> FilesystemQueueItem {
        let library = root.join("library");
        write_files(&library, self.on_disk);
        FilesystemQueueItem {
            origin: match self.origin {
                Origin::This => this_machine.as_str().to_string(),
                Origin::Other => String::from(OTHER_MACHINE),
            },
            library: library.to_string_lossy().into_owned(),
            path: self.path.text(&library),
            title: String::from("01 - Track"),
            artist: String::from("Artist"),
            album: String::from("Album"),
            duration_secs: Some(1),
            extension: String::from("flac"),
            share: self.share.map(|url| FilesystemShare {
                url: String::from(url),
            }),
        }
    }

    /// The folders the owner has added, as the case names them. The sibling
    /// folder is made on disk, so it is a real folder that holds no file.
    fn folders(&self, root: &Path) -> Vec<PathBuf> {
        match self.folders {
            Folders::Library => vec![root.join("library")],
            Folders::Sibling => {
                let folder = root.join("elsewhere");
                fs::create_dir_all(&folder).expect("create the sibling folder");
                vec![folder]
            }
        }
    }
}

impl TrackPath {
    /// The item's `path` text, resolved against the library folder `library`.
    fn text(&self, library: &Path) -> String {
        match self {
            Self::Track => String::from(TRACK_PATH),
            Self::Cover => String::from(COVER_PATH),
            Self::Climbing => format!("../{OUTSIDE_FILE}"),
            Self::Absolute => outside_path(library).to_string_lossy().into_owned(),
        }
    }
}

/// What one case expects `play_target` to answer.
enum Expected {
    /// The file at the item's path.
    File,
    /// The item's own share.
    Url,
    /// Nothing at all.
    None,
}

impl Expected {
    /// The target this expectation names, read off `item`.
    fn target(self, item: &FilesystemQueueItem) -> Option<PlayTarget> {
        match self {
            Self::File => Some(PlayTarget::File(
                PathBuf::from(&item.library).join(TRACK_PATH),
            )),
            Self::Url => item.share.clone().map(PlayTarget::Url),
            Self::None => None,
        }
    }
}

/// Write the case's files: the track and the cover inside `library` when the
/// case has them, and the file beside the folder that the climbing cases aim at.
fn write_files(library: &Path, on_disk: bool) {
    fs::create_dir_all(library).expect("create the library folder");
    fs::write(outside_path(library), b"").expect("write the file beside the library");
    if !on_disk {
        return;
    }
    for relative in [TRACK_PATH, COVER_PATH] {
        let file = library.join(relative);
        fs::create_dir_all(file.parent().expect("the file sits in a folder"))
            .expect("create the album folder");
        fs::write(&file, b"").expect("write the file");
    }
}

/// The file beside the library folder that the climbing cases aim at.
fn outside_path(library: &Path) -> PathBuf {
    library
        .parent()
        .expect("the library sits in the case's folder")
        .join(OUTSIDE_FILE)
}

/// This test's machine id, from a machine-id file the test writes.
fn this_machine(root: &Path) -> MachineId {
    let path = root.join("machine-id");
    fs::write(&path, "the test machine").expect("write the machine-id");
    machine_id_from(&path)
}

/// Contract: spec `filesystem-playback` *An owner plays the file on its machine
/// and the share elsewhere*, and design D6 — the machine that holds a readable
/// file plays it, every other owner plays the share the item carries, and a
/// path that an item from a peer could bend outside its library names no file.
/// PR 1174 review: a local file plays only inside a configured folder and only
/// when it is audio, so a readable file outside the folders plays its share.
#[rstest]
#[case(
    Case {
        name: "the_origin_plays_its_file",
        origin: Origin::This,
        on_disk: true,
        path: TrackPath::Track,
        share: None,
        folders: Folders::Library,
    },
    Expected::File
)]
#[case(
    Case {
        name: "an_unreadable_file_falls_back_to_the_share",
        origin: Origin::This,
        on_disk: false,
        path: TrackPath::Track,
        share: Some(SHARE_URL),
        folders: Folders::Library,
    },
    Expected::Url
)]
#[case(
    Case {
        name: "another_machine_plays_the_share",
        origin: Origin::Other,
        on_disk: true,
        path: TrackPath::Track,
        share: Some(SHARE_URL),
        folders: Folders::Library,
    },
    Expected::Url
)]
#[case(
    Case {
        name: "no_readable_file_and_no_share_is_unplayable",
        origin: Origin::Other,
        on_disk: true,
        path: TrackPath::Track,
        share: None,
        folders: Folders::Library,
    },
    Expected::None
)]
#[case(
    Case {
        name: "a_climbing_path_names_no_file_outside_the_library",
        origin: Origin::This,
        on_disk: true,
        path: TrackPath::Climbing,
        share: None,
        folders: Folders::Library,
    },
    Expected::None
)]
#[case(
    Case {
        name: "an_absolute_path_names_no_file_outside_the_library",
        origin: Origin::This,
        on_disk: true,
        path: TrackPath::Absolute,
        share: None,
        folders: Folders::Library,
    },
    Expected::None
)]
#[case(
    Case {
        name: "a_readable_audio_file_outside_the_folders_is_not_played",
        origin: Origin::This,
        on_disk: true,
        path: TrackPath::Track,
        share: Some(SHARE_URL),
        folders: Folders::Sibling,
    },
    Expected::Url
)]
#[case(
    Case {
        name: "a_readable_non_audio_file_in_the_folders_is_not_played",
        origin: Origin::This,
        on_disk: true,
        path: TrackPath::Cover,
        share: Some(SHARE_URL),
        folders: Folders::Library,
    },
    Expected::Url
)]
fn play_target_picks_the_file_the_share_or_nothing(#[case] case: Case, #[case] expected: Expected) {
    let root = scratch::dir(case.name);
    let this_machine = this_machine(&root);
    let item = case.item(&root, &this_machine);
    let folders = case.folders(&root);

    assert_eq!(
        play_target(&item, &this_machine, &folders),
        expected.target(&item)
    );
}
