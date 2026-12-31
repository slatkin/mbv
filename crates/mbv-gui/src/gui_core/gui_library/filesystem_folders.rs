//! Plain folder view for Filesystem Music destinations (change
//! `add-filesystem-service`, tasks 8.9–8.11): a list-header toggle between
//! **Folders** (default) and **Grouped**, lazy off-frame folder reads,
//! arbitrary-depth tree rows, Hero cover/tracks on folder select, recursive
//! folder Play/Enqueue/Shuffle, Refresh, and Find in Library.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use mbv_music_model::{MusicAlbum, MusicLibraryRef, MusicTrack};

use crate::bridge::frame::hero::{
    GuiHeroActionFrame, GuiHeroBodyFrame, GuiHeroFrame, GuiHeroMetaFrame, GuiSectionRowsFrame,
};
use crate::bridge::frame::library::{GuiArtShapeFrame, GuiLibrarySection};
use crate::bridge::frame::list::{
    GuiChoiceEntryFrame, GuiChoiceFrame, GuiChoiceId, GuiChoiceKey, GuiChoiceMarkFrame,
    GuiListFilterFrame, GuiListFrame, GuiListHeaderFrame, GuiListHeadingFrame, GuiListId,
    GuiListNoticeFrame, GuiListNoticeKind, GuiListRefreshFrame, GuiListRowFrame, GuiListShape,
    GuiMetaKindFrame, GuiMetaSegmentFrame, GuiRowActionId, GuiRowActionsFrame, GuiRowCellsFrame,
    GuiRowKey, GuiRowRole,
};
use crate::bridge::intent::{GuiHeroAct, GuiListAct, GuiListHeaderAct};
use crate::gui_core::gui_library::aggregate::{filesystem_folder_label, music_members};
use crate::gui_core::gui_library::find::FindStep;
use crate::gui_core::gui_library::list_layout::{GuiLayoutList, offered_layout};
use crate::gui_core::gui_library::neutral_common::hero_actions as actions_of;
use crate::gui_core::{GuiCore, MusicDestination};

use super::GuiLibraryCommand;

/// The view-mode choice dropdown id on a Filesystem destination's list header.
pub(crate) const VIEW_CHOICE_ID: &str = "view";
/// Choice key for plain folder view (default).
pub(crate) const VIEW_FOLDERS_KEY: &str = "folders";
/// Choice key for grouped Music view (`[filesystem.music] levels`).
pub(crate) const VIEW_GROUPED_KEY: &str = "grouped";

const HERO_PLAY: &str = "play";
const HERO_SHUFFLE: &str = "shuffle";
const HERO_ENQUEUE: &str = "enqueue";
const HERO_ACTIONS: [(&str, &str); 3] = [
    (HERO_PLAY, "Play"),
    (HERO_SHUFFLE, "Shuffle"),
    (HERO_ENQUEUE, "Enqueue"),
];

const FOLDER_PREFIX: &str = "fsfolder:";
const TRACK_PREFIX: &str = "fstrack:";

/// View mode of a Filesystem Music destination (spec `filesystem-music-library`,
/// *A Filesystem destination toggles between plain folder view and grouped
/// view*).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum FilesystemViewMode {
    #[default]
    Folders,
    Grouped,
}

/// The selected folder (and optional track inside it) in plain folder view.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FilesystemFolderPick {
    pub(crate) library_idx: usize,
    pub(crate) dir: String,
    pub(crate) track_id: Option<String>,
}

/// Build the list-header radio choice toggling between **Folders** and
/// **Grouped**.
#[must_use]
pub(crate) fn view_choice(mode: FilesystemViewMode) -> GuiChoiceFrame {
    GuiChoiceFrame {
        id: GuiChoiceId::new(VIEW_CHOICE_ID),
        label: match mode {
            FilesystemViewMode::Folders => "Folders".to_owned(),
            FilesystemViewMode::Grouped => "Grouped".to_owned(),
        },
        mark: GuiChoiceMarkFrame::Radio,
        filter: None,
        entries: vec![
            GuiChoiceEntryFrame {
                key: GuiChoiceKey::new(VIEW_FOLDERS_KEY),
                label: "Folders".to_owned(),
                checked: mode == FilesystemViewMode::Folders,
            },
            GuiChoiceEntryFrame {
                key: GuiChoiceKey::new(VIEW_GROUPED_KEY),
                label: "Grouped".to_owned(),
                checked: mode == FilesystemViewMode::Grouped,
            },
        ],
    }
}

/// Parse a `GuiListAct::Choose` key for [`VIEW_CHOICE_ID`].
#[must_use]
pub(crate) fn parse_view_choice(key: &str) -> Option<FilesystemViewMode> {
    match key {
        VIEW_FOLDERS_KEY => Some(FilesystemViewMode::Folders),
        VIEW_GROUPED_KEY => Some(FilesystemViewMode::Grouped),
        _ => None,
    }
}

/// Stable tree row key for a folder branch under `member_idx`.
#[must_use]
pub(crate) fn folder_row_key(member_idx: usize, dir: &str) -> GuiRowKey {
    GuiRowKey::new(format!("{FOLDER_PREFIX}{member_idx}:{dir}"))
}

/// Stable tree row key for an audio track inside `dir` under `member_idx`.
#[must_use]
pub(crate) fn track_row_key(member_idx: usize, dir: &str, track_id: &str) -> GuiRowKey {
    GuiRowKey::new(format!("{TRACK_PREFIX}{member_idx}:{dir}|{track_id}"))
}

enum ParsedRowKey<'a> {
    Folder {
        member_idx: usize,
        dir: &'a str,
    },
    Track {
        member_idx: usize,
        dir: &'a str,
        track_id: &'a str,
    },
}

fn parse_row_key(key: &str) -> Option<ParsedRowKey<'_>> {
    if let Some(rest) = key.strip_prefix(FOLDER_PREFIX) {
        let (idx_str, dir) = rest.split_once(':')?;
        let member_idx = idx_str.parse().ok()?;
        return Some(ParsedRowKey::Folder { member_idx, dir });
    }
    if let Some(rest) = key.strip_prefix(TRACK_PREFIX) {
        let (idx_str, tail) = rest.split_once(':')?;
        let member_idx = idx_str.parse().ok()?;
        let (dir, track_id) = tail.split_once('|')?;
        return Some(ParsedRowKey::Track {
            member_idx,
            dir,
            track_id,
        });
    }
    None
}

/// Build the plain-folder `GuiLibrarySection` for a Filesystem destination.
pub(in crate::gui_core::gui_library) fn section(
    core: &mut GuiCore,
    dest: MusicDestination,
    label: Option<&str>,
) -> GuiLibrarySection {
    let members = music_members(&core.app, dest);
    let aggregated = members.len() >= 2;
    let playing = crate::gui_core::playing_track_id_for_shell(core.app());

    let mut rows = Vec::new();
    let mut any_root_loading = false;
    let mut any_root_failed = false;

    if aggregated {
        for member in &members {
            let Some(library) = member.library_ref(&core.app) else {
                continue;
            };
            let root = library.library_id.clone();
            let title = filesystem_folder_label(&core.app, member.lib_idx);
            rows.push(folder_row(member.lib_idx, &root, title, 0));
            append_children(
                &core.app,
                member.lib_idx,
                &root,
                1,
                playing.as_deref(),
                &mut rows,
            );
        }
    } else if let Some(member) = members.first()
        && let Some(library) = member.library_ref(&core.app)
    {
        let root = library.library_id.clone();
        core.app.ensure_filesystem_folder_entries(&library, &root);
        any_root_loading = core.app.filesystem_folder_loading(&root);
        any_root_failed = core.app.filesystem_folder_failed(&root);
        if let Some(listing) = core.app.filesystem_folder_listing(&root).cloned() {
            for branch in &listing.folders {
                rows.push(folder_row(
                    member.lib_idx,
                    &branch.id,
                    branch.name.clone(),
                    0,
                ));
                append_children(
                    &core.app,
                    member.lib_idx,
                    &branch.id,
                    1,
                    playing.as_deref(),
                    &mut rows,
                );
            }
            for track in &listing.tracks {
                rows.push(track_row(
                    member.lib_idx,
                    &root,
                    track,
                    0,
                    playing.as_deref(),
                ));
            }
        }
    }

    let selected_key =
        core.gui
            .filesystem_folder_selected
            .get(&dest)
            .map(|pick| match pick.track_id.as_deref() {
                Some(track_id) => track_row_key(pick.library_idx, &pick.dir, track_id),
                None => folder_row_key(pick.library_idx, &pick.dir),
            });

    let notice = if rows.is_empty() {
        if any_root_failed {
            Some(GuiListNoticeFrame {
                kind: GuiListNoticeKind::Failed,
                text: "Could not read folder".to_owned(),
            })
        } else if any_root_loading {
            Some(GuiListNoticeFrame {
                kind: GuiListNoticeKind::Loading,
                text: "Loading folders...".to_owned(),
            })
        } else {
            Some(GuiListNoticeFrame {
                kind: GuiListNoticeKind::Empty,
                text: "No folders or audio files".to_owned(),
            })
        }
    } else {
        None
    };

    let list = GuiListFrame {
        id: GuiListId::new(format!("{}:folders", dest.list_id())),
        shape: GuiListShape::Tree,
        selected: selected_key,
        header: Box::new(list_header(label)),
        rows: Arc::from(rows),
        letters: None,
        notice,
        open_seed: None,
        reveal: None,
    };
    let hero = hero_frame(core, dest, playing.as_deref());
    GuiLibrarySection::without_chrome(list, hero, None)
}

fn append_children(
    app: &mbv_client_core::App,
    member_idx: usize,
    dir: &str,
    depth: usize,
    playing: Option<&str>,
    rows: &mut Vec<GuiListRowFrame>,
) {
    let Some(listing) = app.filesystem_folder_listing(dir) else {
        return;
    };
    for branch in &listing.folders {
        rows.push(folder_row(
            member_idx,
            &branch.id,
            branch.name.clone(),
            depth,
        ));
        append_children(app, member_idx, &branch.id, depth + 1, playing, rows);
    }
    for track in &listing.tracks {
        rows.push(track_row(member_idx, dir, track, depth, playing));
    }
}

fn folder_row(member_idx: usize, dir: &str, title: String, depth: usize) -> GuiListRowFrame {
    GuiListRowFrame {
        key: folder_row_key(member_idx, dir),
        role: if depth == 0 {
            GuiRowRole::Root
        } else {
            GuiRowRole::Branch
        },
        depth,
        cells: GuiRowCellsFrame {
            number: None,
            title,
            subtitle: None,
            facts: Vec::new(),
            trailing: None,
        },
        columns: Vec::new(),
        description: None,
        play: None,
        playing: false,
        span: None,
        art: None,
        expandable: true,
        date_added: None,
        hover_actions: GuiRowActionsFrame {
            actions: vec![
                GuiRowActionId::Play,
                GuiRowActionId::Enqueue,
                GuiRowActionId::Shuffle,
            ],
            toggle: true,
        },
    }
}

fn track_row(
    member_idx: usize,
    dir: &str,
    track: &MusicTrack,
    depth: usize,
    playing: Option<&str>,
) -> GuiListRowFrame {
    let duration = format_duration(track.duration_secs);
    GuiListRowFrame {
        key: track_row_key(member_idx, dir, &track.id),
        role: GuiRowRole::Leaf,
        depth,
        cells: GuiRowCellsFrame {
            number: (track.number > 0).then(|| track.number.to_string()),
            title: track.title.clone(),
            subtitle: None,
            facts: Vec::new(),
            trailing: (!duration.is_empty()).then_some(GuiMetaSegmentFrame {
                text: duration,
                kind: GuiMetaKindFrame::Time,
            }),
        },
        columns: Vec::new(),
        description: None,
        play: None,
        playing: playing == Some(track.id.as_str()),
        span: None,
        art: None,
        expandable: false,
        date_added: None,
        hover_actions: GuiRowActionsFrame {
            actions: vec![GuiRowActionId::Play, GuiRowActionId::Enqueue],
            toggle: false,
        },
    }
}

fn list_header(label: Option<&str>) -> GuiListHeaderFrame {
    let title = label.unwrap_or("Files");
    GuiListHeaderFrame {
        heading: GuiListHeadingFrame::Title(title.to_owned()),
        sort: None,
        layout: offered_layout(GuiLayoutList::MusicTree),
        columns: Vec::new(),
        choices: vec![view_choice(FilesystemViewMode::Folders)],
        filter: Some(GuiListFilterFrame {
            placeholder: format!("Filter {title}"),
            label: "Filter folders".to_owned(),
        }),
        refresh: GuiListRefreshFrame::Idle,
    }
}

fn hero_frame(
    core: &mut GuiCore,
    dest: MusicDestination,
    playing: Option<&str>,
) -> Option<GuiHeroFrame> {
    let pick = core.gui.filesystem_folder_selected.get(&dest)?.clone();
    let title = Path::new(&pick.dir)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(&pick.dir)
        .to_owned();
    let listing = core.app.filesystem_folder_listing(&pick.dir).cloned();
    let tracks_landed = listing.is_some();
    let tracks = listing.map_or_else(Vec::new, |listing| listing.tracks);

    let stub_album = MusicAlbum {
        id: pick.dir.clone(),
        name: title.clone(),
        artist: String::new(),
        artist_refs: Vec::new(),
        year: 0,
        child_count: None,
        cover_id: None,
    };
    let member_dest = MusicDestination::filesystem(pick.library_idx);
    let art = Some(crate::art::GuiArtRef::from(
        &core.gui_library_artwork(member_dest, &stub_album),
    ));

    let body_rows: Vec<GuiListRowFrame> = tracks
        .iter()
        .map(|track| track_row(pick.library_idx, &pick.dir, track, 0, playing))
        .collect();
    let selected_track = pick
        .track_id
        .as_deref()
        .map(|id| track_row_key(pick.library_idx, &pick.dir, id));

    let meta = if tracks.is_empty() {
        Vec::new()
    } else {
        vec![GuiHeroMetaFrame {
            segments: vec![
                GuiMetaSegmentFrame {
                    text: tracks.len().to_string(),
                    kind: GuiMetaKindFrame::Count,
                },
                GuiMetaSegmentFrame {
                    text: if tracks.len() == 1 {
                        " track".to_owned()
                    } else {
                        " tracks".to_owned()
                    },
                    kind: GuiMetaKindFrame::Plain,
                },
            ],
            link: None,
            place: false,
        }]
    };

    Some(GuiHeroFrame {
        title,
        title_link: false,
        title_caps: false,
        meta,
        rows: Vec::new(),
        art_shape: GuiArtShapeFrame::Square,
        art,
        overview: None,
        cast: Vec::new(),
        actions: hero_actions(),
        menu: Vec::new(),
        favourite: None,
        body: GuiHeroBodyFrame::Tracklist {
            list: GuiListFrame {
                id: GuiListId::new(format!("hero-fsfolder:{}:{}", pick.library_idx, pick.dir)),
                shape: GuiListShape::Flat,
                selected: selected_track,
                header: Box::new(GuiListHeaderFrame {
                    heading: GuiListHeadingFrame::Title(String::new()),
                    sort: None,
                    layout: None,
                    columns: Vec::new(),
                    choices: Vec::new(),
                    filter: None,
                    refresh: GuiListRefreshFrame::None,
                }),
                rows: Arc::from(body_rows),
                letters: None,
                notice: None,
                open_seed: None,
                reveal: None,
            },
            sections_landed: tracks_landed,
            section_seed: None,
            section_rows: GuiSectionRowsFrame::Plain,
            section_art: Vec::new(),
        },
    })
}

fn hero_actions() -> Vec<GuiHeroActionFrame> {
    actions_of(&HERO_ACTIONS)
}

/// Resolve a list act while a Filesystem destination is in plain folder view.
pub(in crate::gui_core::gui_library) fn resolve(
    core: &mut GuiCore,
    dest: MusicDestination,
    act: &GuiListAct,
) -> Option<GuiLibraryCommand> {
    match act {
        GuiListAct::Toggle(key, open) if *open => {
            if let Some(ParsedRowKey::Folder { member_idx, dir }) = parse_row_key(key.as_str())
                && let Some(library) = member_library(core, member_idx)
            {
                core.app.ensure_filesystem_folder_entries(&library, dir);
            }
            None
        }
        GuiListAct::Press(key) => {
            match parse_row_key(key.as_str())? {
                ParsedRowKey::Folder { member_idx, dir } => {
                    if let Some(library) = member_library(core, member_idx) {
                        core.app.ensure_filesystem_folder_entries(&library, dir);
                    }
                    core.gui.filesystem_folder_selected.insert(
                        dest,
                        FilesystemFolderPick {
                            library_idx: member_idx,
                            dir: dir.to_owned(),
                            track_id: None,
                        },
                    );
                }
                ParsedRowKey::Track {
                    member_idx,
                    dir,
                    track_id,
                } => {
                    core.gui.filesystem_folder_selected.insert(
                        dest,
                        FilesystemFolderPick {
                            library_idx: member_idx,
                            dir: dir.to_owned(),
                            track_id: Some(track_id.to_owned()),
                        },
                    );
                }
            }
            None
        }
        GuiListAct::Activate(key) => {
            if let Some(ParsedRowKey::Track {
                member_idx,
                dir,
                track_id,
            }) = parse_row_key(key.as_str())
                && let Some(library) = member_library(core, member_idx)
            {
                core.app
                    .play_filesystem_folder(&library, dir, Some(track_id), false);
            }
            None
        }
        GuiListAct::RowAction(key, action) => {
            match parse_row_key(key.as_str())? {
                ParsedRowKey::Folder { member_idx, dir } => {
                    let library = member_library(core, member_idx)?;
                    run_folder_action(core, &library, dir, None, *action);
                }
                ParsedRowKey::Track {
                    member_idx,
                    dir,
                    track_id,
                } => {
                    let library = member_library(core, member_idx)?;
                    run_folder_action(core, &library, dir, Some(track_id), *action);
                }
            }
            None
        }
        GuiListAct::Header(GuiListHeaderAct::Refresh) => Some(GuiLibraryCommand::Refresh {
            album_ids: Vec::new(),
        }),
        GuiListAct::Header(GuiListHeaderAct::Sort(_))
        | GuiListAct::Toggle(..)
        | GuiListAct::OpenCollection(..)
        | GuiListAct::Menu(..)
        | GuiListAct::RowsInView(..)
        | GuiListAct::OpenRowsInView(..)
        | GuiListAct::SetMarks(..)
        | GuiListAct::Choose(..)
        | GuiListAct::Layout(_)
        | GuiListAct::Rename(..)
        | GuiListAct::Reorder(..)
        | GuiListAct::Drop(..) => None,
    }
}

/// Resolve a Hero act while a Filesystem destination is in plain folder view.
pub(in crate::gui_core::gui_library) fn resolve_hero(
    core: &mut GuiCore,
    dest: MusicDestination,
    act: &GuiHeroAct,
) -> Option<GuiLibraryCommand> {
    let pick = core.gui.filesystem_folder_selected.get(&dest)?.clone();
    let library = member_library(core, pick.library_idx)?;
    match act {
        GuiHeroAct::Action(id) => {
            match id.as_str() {
                HERO_PLAY => core
                    .app
                    .play_filesystem_folder(&library, &pick.dir, None, false),
                HERO_SHUFFLE => core
                    .app
                    .play_filesystem_folder(&library, &pick.dir, None, true),
                HERO_ENQUEUE => {
                    core.app
                        .enqueue_filesystem_folder(&library, &pick.dir, None, false, None);
                }
                _ => {}
            }
            None
        }
        GuiHeroAct::Body(body_act, ..) => match body_act {
            GuiListAct::Press(key) => {
                if let Some(ParsedRowKey::Track { track_id, .. }) = parse_row_key(key.as_str()) {
                    core.gui.filesystem_folder_selected.insert(
                        dest,
                        FilesystemFolderPick {
                            track_id: Some(track_id.to_owned()),
                            ..pick
                        },
                    );
                }
                None
            }
            GuiListAct::Activate(key) => {
                if let Some(ParsedRowKey::Track {
                    member_idx,
                    dir,
                    track_id,
                }) = parse_row_key(key.as_str())
                    && let Some(member_lib) = member_library(core, member_idx)
                {
                    core.app
                        .play_filesystem_folder(&member_lib, dir, Some(track_id), false);
                }
                None
            }
            GuiListAct::RowAction(key, action) => {
                if let Some(ParsedRowKey::Track {
                    member_idx,
                    dir,
                    track_id,
                }) = parse_row_key(key.as_str())
                    && let Some(member_lib) = member_library(core, member_idx)
                {
                    run_folder_action(core, &member_lib, dir, Some(track_id), *action);
                }
                None
            }
            _ => None,
        },
        GuiHeroAct::Title | GuiHeroAct::SetFavourite(_) | GuiHeroAct::MenuEntry(_) => None,
    }
}

fn run_folder_action(
    core: &mut GuiCore,
    library: &MusicLibraryRef,
    dir: &str,
    start_track: Option<&str>,
    action: GuiRowActionId,
) {
    match action {
        GuiRowActionId::Play => {
            core.app
                .play_filesystem_folder(library, dir, start_track, false);
        }
        GuiRowActionId::Enqueue => {
            core.app
                .enqueue_filesystem_folder(library, dir, start_track, false, None);
        }
        GuiRowActionId::Shuffle => {
            core.app
                .play_filesystem_folder(library, dir, start_track, true);
        }
        GuiRowActionId::Delete => {}
    }
}

fn member_library(core: &GuiCore, member_idx: usize) -> Option<MusicLibraryRef> {
    core.app.filesystem_music_library_ref(member_idx)
}

/// Settle "Find in Library" for a Filesystem track while `dest` is in plain
/// folder view (change `add-filesystem-service`, task 8.11): load every
/// ancestor directory from the library root down to the track's parent folder,
/// select the folder and track, and reveal the track row in the tree.
pub(in crate::gui_core::gui_library) fn settle_find(
    core: &mut GuiCore,
    dest: MusicDestination,
    member: MusicDestination,
    track_id: Option<&str>,
) -> FindStep {
    let Some(library) = member.library_ref(&core.app) else {
        return FindStep::Failed("Could not find a matching library for this item".into());
    };
    let Some(track_id) = track_id else {
        return FindStep::Failed("Track is no longer in this library".into());
    };
    let root = Path::new(&library.library_id);
    let track_path = Path::new(track_id);
    let Some(parent_dir) = track_path.parent() else {
        return FindStep::Failed("Track is no longer in this library".into());
    };
    let Ok(rel_parent) = parent_dir.strip_prefix(root) else {
        return FindStep::Failed("Track is no longer in this library".into());
    };

    // Build the chain of directories from `root` down to `parent_dir`.
    let mut chain = vec![library.library_id.clone()];
    let mut current = PathBuf::from(root);
    for component in rel_parent.components() {
        current.push(component);
        if let Some(text) = current.to_str() {
            chain.push(text.to_owned());
        }
    }

    for dir in &chain {
        core.app.ensure_filesystem_folder_entries(&library, dir);
        if core.app.filesystem_folder_failed(dir) {
            return FindStep::Failed("Could not load this folder".into());
        }
        if core.app.filesystem_folder_listing(dir).is_none() {
            return FindStep::Waiting;
        }
    }

    let parent_str = parent_dir.to_str().unwrap_or(&library.library_id);
    let has_track = core
        .app
        .filesystem_folder_listing(parent_str)
        .is_some_and(|listing| listing.tracks.iter().any(|track| track.id == track_id));
    if !has_track {
        return FindStep::Failed("Track is no longer in this library".into());
    }

    core.gui.filesystem_folder_selected.insert(
        dest,
        FilesystemFolderPick {
            library_idx: member.lib_idx,
            dir: parent_str.to_owned(),
            track_id: Some(track_id.to_owned()),
        },
    );
    FindStep::Ready {
        key: track_row_key(member.lib_idx, parent_str, track_id),
        expand: false,
    }
}

/// Refresh plain folder view for `dest`: reread each member's root folder and
/// every already-loaded sub-folder under it, keeping held listings painted
/// until the rereads land.
pub(in crate::gui_core::gui_library) fn refresh(
    app: &mut mbv_client_core::App,
    dest: MusicDestination,
) {
    for member in music_members(app, dest) {
        let Some(library) = member.library_ref(app) else {
            continue;
        };
        let mut dirs = app.filesystem_loaded_folder_dirs_under(&library.library_id);
        if !dirs.iter().any(|dir| dir == &library.library_id) {
            dirs.push(library.library_id.clone());
        }
        for dir in dirs {
            app.refetch_filesystem_folder_entries(&library, &dir);
        }
    }
}

/// Whether any folder read for `dest` is currently in flight in plain folder
/// view.
#[must_use]
pub(in crate::gui_core::gui_library) fn is_refreshing(
    app: &mbv_client_core::App,
    dest: MusicDestination,
) -> bool {
    music_members(app, dest).into_iter().any(|member| {
        let Some(library) = member.library_ref(app) else {
            return false;
        };
        app.filesystem_folder_loading(&library.library_id)
            || app
                .filesystem_loaded_folder_dirs_under(&library.library_id)
                .iter()
                .any(|dir| app.filesystem_folder_loading(dir))
    })
}

fn format_duration(secs: u64) -> String {
    if secs == 0 {
        return String::new();
    }
    let hours = secs / 3600;
    let minutes = (secs % 3600) / 60;
    let seconds = secs % 60;
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}
