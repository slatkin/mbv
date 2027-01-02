//! Plain folder view for Filesystem Music destinations (change
//! `add-filesystem-service`, tasks 8.9–8.11): a list-header toggle between
//! **Folders** (default) and **Grouped**, lazy off-frame folder reads,
//! arbitrary-depth tree rows, Hero cover/tracks on folder select, recursive
//! folder Play/Enqueue/Shuffle, Refresh, and Find in Library.

mod listing;

use std::path::Path;
use std::sync::Arc;

use mbv_music_model::{MusicAlbum, MusicLibraryRef, MusicTrack};

use crate::bridge::frame::hero::{
    GuiHeroActionFrame, GuiHeroBodyFrame, GuiHeroFrame, GuiHeroMenuEntryFrame, GuiHeroMetaFrame,
    GuiSectionRowsFrame,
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
use crate::gui_core::gui_library::list_layout::{GuiLayoutList, offered_layout};
use crate::gui_core::gui_library::neutral_common::hero_actions as actions_of;
use crate::gui_core::{GuiCore, MusicDestination};

use super::GuiLibraryCommand;

pub(in crate::gui_core::gui_library) use self::listing::{is_refreshing, refresh, settle_find};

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

/// The labels the Hero's own action buttons already send (change
/// `filesystem-item-rename-delete`, task 4.1, design D4 item 2): the
/// More-actions entries whose labels match drop at mint time, so the menu
/// names only what no button offers — a sub-folder shows Rename and Delete,
/// while a library root shows none.
const HERO_BUTTON_LABELS: [&str; 4] = ["Play", "Play All", "Shuffle", "Enqueue"];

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

/// The row-menu command a right press on a tree row opens (change
/// `filesystem-item-rename-delete`, task 4.1, design D4 item 2): the row's
/// own identity as a `FilesystemFolder` menu row, for a folder row and a
/// track row alike.
fn menu_command(dest: MusicDestination, key: &str) -> Option<GuiLibraryCommand> {
    let (member_idx, dir, track_id) = match parse_row_key(key)? {
        ParsedRowKey::Folder { member_idx, dir } => (member_idx, dir, None),
        ParsedRowKey::Track {
            member_idx,
            dir,
            track_id,
        } => (member_idx, dir, Some(track_id)),
    };
    Some(GuiLibraryCommand::row_menu(
        crate::gui_core::gui_library::GuiLibraryMenuRow::FilesystemFolder {
            dest,
            member_idx,
            dir: dir.to_owned(),
            track_id: track_id.map(str::to_owned),
        },
    ))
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
    let duration = listing::format_duration(track.duration_secs);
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

    let menu = hero_menu(core, &pick);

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
        menu,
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

/// The Hero's More-actions menu (change `filesystem-item-rename-delete`, task
/// 4.1, design D4 item 2): the selected folder's own menu entries minus the
/// ones the Hero's action buttons already send, so a sub-folder shows Rename
/// and Delete while a library root shows none.
fn hero_menu(core: &mut GuiCore, pick: &FilesystemFolderPick) -> Vec<GuiHeroMenuEntryFrame> {
    core.gui_filesystem_folder_menu(pick.library_idx, &pick.dir)
        .iter()
        .filter(|entry| !HERO_BUTTON_LABELS.contains(&entry.label.as_str()))
        .map(|entry| GuiHeroMenuEntryFrame {
            label: entry.label.clone(),
            key_hint: entry.key_hint.clone(),
            index: entry.index,
            destructive: entry.destructive,
        })
        .collect()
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
        // A right press on a tree folder or track row opens its context menu
        // (change `filesystem-item-rename-delete`, task 4.1, design D4 item 2).
        GuiListAct::Menu(key) => menu_command(dest, key.as_str()),
        GuiListAct::Header(GuiListHeaderAct::Sort(_))
        | GuiListAct::Toggle(..)
        | GuiListAct::OpenCollection(..)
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
            // A right press on a Hero tracklist row opens its context menu
            // (change `filesystem-item-rename-delete`, task 4.1, design D4
            // item 2).
            GuiListAct::Menu(key) => {
                let ParsedRowKey::Track {
                    member_idx,
                    dir,
                    track_id,
                } = parse_row_key(key.as_str())?
                else {
                    return None;
                };
                Some(GuiLibraryCommand::row_menu(
                    crate::gui_core::gui_library::GuiLibraryMenuRow::FilesystemFolder {
                        dest,
                        member_idx,
                        dir: dir.to_owned(),
                        track_id: Some(track_id.to_owned()),
                    },
                ))
            }
            _ => None,
        },
        // The Hero's More-actions entry press (change
        // `filesystem-item-rename-delete`, task 4.1, design D4 item 2): the
        // index is the entry's own shared-builder index, which the core
        // rebuilds for the picked folder's row. The Hero menu is the
        // folder's own entries, never a track's, so the row names no track.
        GuiHeroAct::MenuEntry(index) => Some(GuiLibraryCommand::HeroMenuEntry {
            row: crate::gui_core::gui_library::GuiLibraryMenuRow::FilesystemFolder {
                dest,
                member_idx: pick.library_idx,
                dir: pick.dir.clone(),
                track_id: None,
            },
            index: *index,
        }),
        GuiHeroAct::Title | GuiHeroAct::SetFavourite(_) => None,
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
