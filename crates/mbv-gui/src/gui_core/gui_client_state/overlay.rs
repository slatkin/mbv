//! The GUI Client's held overlay state (design D4a) and its key and
//! execution rules: which overlay is open, how its keys consume or drop
//! chords, and how a chosen entry executes.

use mbv_client_core::LocalPlaybackTarget;
use mbv_queue::{NamedQueueId, QueueSlotId};
use mbv_ui_model::confirm::ConfirmAction;
use mbv_ui_model::confirm::ConfirmModal;
use mbv_ui_model::context_menu::ContextMenuEntry;
use mbv_ui_model::daemon_lost::DaemonLostModal;
use mbv_ui_model::filesystem::FilesystemItemTarget;
use mbv_ui_msg::{Key, KeyEvent, KeyModifiers, TrackChipKind};

use super::confirm::confirm_button_key;
use super::daemon_lost::daemon_lost_entry_index;
use super::popover::track_popover_choices;
use super::projection::QueueChooserEntryProjection;
use super::speaker::{SpeakerRow, device_part_enabled, speaker_rows};
use crate::gui_core::GuiCore;

/// The open queue row's menu, held by the Client core while it is up. The
/// entries carry the resolved queue index (split-queue-cursor-ownership D2),
/// so a follow update to the queue cursor cannot redirect an execution, and
/// each entry's key hint.
#[derive(Clone, Debug)]
pub(crate) struct GuiRowMenu {
    /// The row the menu opened on: the pointer's actions button, or the row
    /// the context-menu chord resolved.
    pub(crate) anchor_slot: QueueSlotId,
    pub(crate) cursor: usize,
    /// The first stroke of the canvas's two-stroke `dd` remove hint: the
    /// second stroke within the menu selects the remove entry.
    pub(crate) pending_delete: bool,
    pub(crate) entries: Vec<ContextMenuEntry>,
}

/// The open track chip's popover: which chip and the cursor over its
/// choices. The choice list is the chip's live projection — the state
/// carries no copy, so a track-list change is visible on the next frame and
/// the cursor clamps at use time.
#[derive(Clone, Debug)]
pub(crate) struct TrackPopoverState {
    pub(crate) chip: TrackChipKind,
    pub(crate) cursor: usize,
}

/// The open playback-target chooser (add-tauri-gui-client row 6.4): the
/// cursor over its choices. The choice list is the projection's live
/// `target_choices` — the state carries no copy, so a target arriving or
/// leaving is visible on the next frame and the cursor clamps at use time.
#[derive(Clone, Debug)]
pub(crate) struct TargetChooserState {
    pub(crate) cursor: usize,
}

/// The open Speaker dropdown (design D8 of `local-audio-output`): the cursor
/// over its logical rows. The rows are computed at use time from the live
/// output snapshot and the availability — the state carries no copy, so a sink
/// that appears or leaves the list is visible on the next frame and the
/// cursor clamps at use time.
#[derive(Clone, Debug)]
pub(crate) struct GuiSpeakerDropdown {
    pub(crate) cursor: usize,
}

/// The open Queue chooser (gui-named-queues design D8): the cursor over its
/// entries, and the name open for edit while one is. The entry list is the
/// live projection — the local Owner's Named queues in queue order, then the
/// connected peer — so the state carries no copy, and the cursor clamps
/// against the list it reads.
#[derive(Clone, Debug)]
pub(crate) struct QueueChooserState {
    pub(crate) cursor: usize,
    /// The rename draft the chooser holds while a name is open for edit.
    pub(crate) renaming: Option<QueueRenameDraft>,
}

/// The player panel's context menu (`gui-player-overlay-menu`): the cursor
/// over its one auto-hide entry and the pointer anchor the right-click
/// carried, in window CSS pixels. The menu's single entry toggles the
/// core-owned auto-hide preference, so the state carries no entry list —
/// the frame's playback section carries the checked fact the entry paints.
#[derive(Clone, Debug)]
pub(crate) struct GuiPlayerMenu {
    pub(crate) cursor: usize,
    /// The right-click's window anchor, in CSS pixels.
    pub(crate) x: f32,
    pub(crate) y: f32,
}

/// One open rename draft: the local Named queue it renames and the text the
/// user typed. The queue is held, not the cursor's row, so a list change
/// while the name is open cannot redirect the rename. A draft opens with its
/// whole text selected, so the first typed character replaces the name and
/// Enter keeps it.
#[derive(Clone, Debug)]
pub(crate) struct QueueRenameDraft {
    pub(crate) queue: NamedQueueId,
    pub(crate) text: String,
    /// Whether the whole text is selected: the next character or Backspace
    /// replaces or clears it.
    pub(crate) selected: bool,
}

impl QueueRenameDraft {
    /// A draft over `text` with all of it selected.
    pub(crate) fn selecting(queue: NamedQueueId, text: String) -> Self {
        Self {
            queue,
            text,
            selected: true,
        }
    }
}

/// The GUI Client's open overlay (design D4a): the row menu, a track chip's
/// popover, the playback-target chooser, the Queue chooser, the shared
/// confirmation modal, or the daemon-lost recovery dialog. `App::overlay`
/// holds the open one.
#[derive(Clone, Debug)]
pub(crate) enum GuiOverlay {
    RowMenu(GuiRowMenu),
    /// The player panel's context menu (the panel's right-click): the
    /// auto-hide entry the panel's bottom overlay paints as a checkbox
    /// no longer.
    PlayerMenu(GuiPlayerMenu),
    TrackPopover(TrackPopoverState),
    TargetChooser(TargetChooserState),
    /// The Speaker dropdown (design D8 of `local-audio-output`): the status
    /// row's icon opens it, and its rows carry the volume, the mute, and this
    /// machine's output devices.
    SpeakerDropdown(GuiSpeakerDropdown),
    /// The Queue chooser (gui-named-queues design D8): the dropdown that
    /// picks which queue the Queue panel shows.
    QueueChooser(QueueChooserState),
    /// The window-modal Filesystem rename dialog (change
    /// `filesystem-item-rename-delete`, task 3.1, design D5): the target it
    /// renames and the request id its commit and cancel answers name, so an
    /// answer a closed dialog sent late drops against a later dialog.
    RenameFilesystem {
        request_id: u64,
        target: FilesystemItemTarget,
    },
    /// The shared confirmation modal (`App::ask_confirm` raised it): the
    /// same `ConfirmModal` the TUI's mounted Confirm component holds. The
    /// overlay owns the keyboard while it is up, and its buttons report
    /// press regions the core resolves.
    Confirm(ConfirmModal),
    /// The daemon-lost recovery dialog (`App::raise_daemon_lost_modal`
    /// raised it, `daemon-disconnect-handling`: "An unannounced connection
    /// loss raises a recovery dialog"): the same `DaemonLostModal` the
    /// TUI's mounted `DaemonLost` component holds. The dialog blocks every
    /// other input until one of its choices runs, and its buttons report
    /// press regions the core resolves.
    DaemonLost(DaemonLostModal),
}

/// One key's outcome over the open overlay: consumed with nothing to run,
/// dismissed, executing the entry at an index, answering the confirmation
/// modal, confirming the rename the Queue chooser held, or — from the Speaker
/// dropdown — a volume step, a mute toggle, or a device choice.
pub(super) enum OverlayKeyOutcome {
    Consumed,
    Dismiss,
    Execute(usize),
    /// The confirmation modal's answer: the action it guards and the chord
    /// that answered it, sent through the shared confirm dispatcher. The
    /// modal is not restored, because its answer replaces it.
    AnswerConfirm {
        action: ConfirmAction,
        key: KeyEvent,
    },
    /// The Queue chooser's confirmed name: the queue it renames and the text
    /// the user typed, sent as one `NamedQueueRename`.
    RenameQueue {
        queue: NamedQueueId,
        name: String,
    },
    /// The Speaker dropdown's volume step: the absolute volume to send the
    /// shown Player owner, clamped by its own intent.
    SetVolume(i64),
    /// The Speaker dropdown's mute toggle.
    ToggleMute,
    /// The Speaker dropdown's Enter on a device row: the sink's stable
    /// `node.name`, or `None` for the system default. The dropdown closes on
    /// the choice, as a device row's press does.
    ChooseDevice(Option<String>),
}

/// What the open overlay's key rules read from the `App` and the GUI state
/// before the overlay borrow: the live choice count the cursor clamps
/// against, the Queue chooser's live entry list, the daemon-lost dialog's
/// chord entry, and the Speaker dropdown's live rows, its device part's
/// reach, and its volume.
struct OverlayKeyFacts {
    choices: usize,
    queue_entries: Vec<QueueChooserEntryProjection>,
    daemon_lost_entry: Option<usize>,
    speaker_rows: Vec<SpeakerRow>,
    speaker_device_part: bool,
    volume: i64,
}

impl GuiRowMenu {
    /// The row menu's key rules: unmodified Up/Down move the wrapping cursor,
    /// Enter selects the cursor entry, a hint chord selects its entry
    /// directly, the two-stroke `dd` selects the remove entry, and every
    /// other chord is dropped — the overlay owns the keyboard while it is
    /// open, exactly as the TUI's mounted blocking overlay does. Returns the
    /// entry index to execute.
    fn apply_key(&mut self, key: KeyEvent) -> OverlayKeyOutcome {
        match key.code {
            Key::Up if key.modifiers.is_empty() => {
                self.move_cursor(false);
                OverlayKeyOutcome::Consumed
            }
            Key::Down if key.modifiers.is_empty() => {
                self.move_cursor(true);
                OverlayKeyOutcome::Consumed
            }
            Key::Enter if key.modifiers.is_empty() => OverlayKeyOutcome::Execute(self.cursor),
            Key::Esc if key.modifiers.is_empty() => OverlayKeyOutcome::Dismiss,
            Key::Char('d') if key.modifiers.is_empty() => {
                if self.pending_delete {
                    self.pending_delete = false;
                    self.direct_select("dd")
                } else {
                    self.pending_delete = true;
                    OverlayKeyOutcome::Consumed
                }
            }
            Key::Char(c) if key.modifiers.is_empty() => {
                self.pending_delete = false;
                self.direct_select(&c.to_string())
            }
            _ => {
                self.pending_delete = false;
                OverlayKeyOutcome::Consumed
            }
        }
    }

    /// The entry whose key hint names this chord, if one does: the direct
    /// select of the canvas's hinted menu.
    fn direct_select(&mut self, chord: &str) -> OverlayKeyOutcome {
        match self
            .entries
            .iter()
            .position(|entry| entry.key_hint == Some(chord))
        {
            Some(index) => OverlayKeyOutcome::Execute(index),
            None => OverlayKeyOutcome::Consumed,
        }
    }

    /// Move the wrapping cursor one entry, as the TUI menu's cursor moves.
    fn move_cursor(&mut self, down: bool) {
        move_overlay_cursor(&mut self.cursor, down, self.entries.len());
    }
}

/// One chooser-style overlay list's key rules: unmodified Up/Down move the
/// wrapping cursor over `choices`, Enter chooses the cursor choice, Esc
/// dismisses, and every other chord is dropped — the overlay owns the
/// keyboard while it is open, exactly as the TUI's mounted blocking overlay
/// does. Returns the choice index to execute.
fn apply_overlay_list_key(cursor: &mut usize, key: KeyEvent, choices: usize) -> OverlayKeyOutcome {
    match key.code {
        Key::Up if key.modifiers.is_empty() => {
            move_overlay_cursor(cursor, false, choices);
            OverlayKeyOutcome::Consumed
        }
        Key::Down if key.modifiers.is_empty() => {
            move_overlay_cursor(cursor, true, choices);
            OverlayKeyOutcome::Consumed
        }
        Key::Enter if key.modifiers.is_empty() => OverlayKeyOutcome::Execute(*cursor),
        Key::Esc if key.modifiers.is_empty() => OverlayKeyOutcome::Dismiss,
        _ => OverlayKeyOutcome::Consumed,
    }
}

/// Move the wrapping cursor one choice within a list of `choices`.
pub(super) fn move_overlay_cursor(cursor: &mut usize, down: bool, choices: usize) {
    if choices == 0 {
        return;
    }
    let last = choices - 1;
    *cursor = if down {
        if *cursor >= last { 0 } else { *cursor + 1 }
    } else if *cursor == 0 {
        last
    } else {
        *cursor - 1
    };
}

impl QueueChooserState {
    /// The Queue chooser's key rules (design D8, spec `gui-queue-chooser`
    /// "The open chooser takes its keys"): unmodified Up/Down move the
    /// wrapping cursor over `entries`, Enter shows the entry under the
    /// cursor, `r` opens the name of the local queue under the cursor for
    /// edit, `t` and Esc close the chooser, and every other chord is dropped —
    /// the overlay owns the keyboard while it is open. While a name is open
    /// for edit, Enter confirms it, Esc cancels the edit and keeps the
    /// chooser open, and the typed text appends and pops as the Queue
    /// filter's draft does.
    fn apply_key(
        &mut self,
        key: KeyEvent,
        entries: &[QueueChooserEntryProjection],
    ) -> OverlayKeyOutcome {
        if let Some(draft) = &mut self.renaming {
            return match apply_rename_key(draft, key) {
                RenameKeyOutcome::Keep => OverlayKeyOutcome::Consumed,
                RenameKeyOutcome::Cancel => {
                    self.renaming = None;
                    OverlayKeyOutcome::Consumed
                }
                RenameKeyOutcome::Confirm { queue, name } => {
                    OverlayKeyOutcome::RenameQueue { queue, name }
                }
            };
        }
        // The list is live, so a queue that closed since the last frame can
        // leave the cursor past its end: it clamps before it is read.
        self.cursor = self.cursor.min(entries.len().saturating_sub(1));
        match key.code {
            Key::Char('r') if key.modifiers.is_empty() => {
                self.open_rename_draft(entries);
                OverlayKeyOutcome::Consumed
            }
            // The spec binds `t` to open and close the chooser, and the
            // toggle it opened with is that same chord.
            Key::Char('t') if key.modifiers.is_empty() => OverlayKeyOutcome::Dismiss,
            _ => apply_overlay_list_key(&mut self.cursor, key, entries.len()),
        }
    }

    /// Open the queue under the cursor for edit, keeping its current name as
    /// the draft's text, so Enter accepts it and Backspace trims it. A peer
    /// entry is not a queue of any owner with a name to change, so it opens
    /// no draft.
    fn open_rename_draft(&mut self, entries: &[QueueChooserEntryProjection]) {
        let Some(entry) = entries.get(self.cursor) else {
            return;
        };
        let Some(queue) = entry.queue else {
            return;
        };
        self.renaming = Some(QueueRenameDraft::selecting(queue, entry.label.clone()));
    }
}

/// One rename draft's key outcome: keep editing, cancel the edit, or confirm
/// the name.
enum RenameKeyOutcome {
    Keep,
    Cancel,
    Confirm { queue: NamedQueueId, name: String },
}

/// One rename draft's key rules: Enter confirms a name that holds more than
/// whitespace, Esc cancels the edit, Backspace pops, and unmodified and
/// Shift-folded characters append — the Queue filter's draft pattern. While
/// the whole text is selected (a draft opens so), the first character
/// replaces it and Backspace clears it. Every other chord is consumed and
/// dropped, and keeps the selection.
fn apply_rename_key(draft: &mut QueueRenameDraft, key: KeyEvent) -> RenameKeyOutcome {
    match key.code {
        Key::Enter if key.modifiers.is_empty() => {
            if draft.text.trim().is_empty() {
                return RenameKeyOutcome::Keep;
            }
            RenameKeyOutcome::Confirm {
                queue: draft.queue,
                name: draft.text.clone(),
            }
        }
        Key::Esc if key.modifiers.is_empty() => RenameKeyOutcome::Cancel,
        Key::Backspace if key.modifiers.is_empty() => {
            if draft.selected {
                draft.text.clear();
                draft.selected = false;
            } else {
                draft.text.pop();
            }
            RenameKeyOutcome::Keep
        }
        Key::Char(c)
            if !key.modifiers.contains(KeyModifiers::CONTROL)
                && !key.modifiers.contains(KeyModifiers::ALT) =>
        {
            if draft.selected {
                draft.text.clear();
                draft.selected = false;
            }
            draft.text.push(c);
            RenameKeyOutcome::Keep
        }
        _ => RenameKeyOutcome::Keep,
    }
}

impl GuiCore {
    /// Whether an overlay holds the GUI Client's keyboard (the row menu, a
    /// track popover, the playback-target chooser, or the Queue chooser). The
    /// GUI Client's core reads it to dismiss the overlay on an outside press.
    #[must_use]
    pub fn gui_overlay_is_open(&self) -> bool {
        self.gui.overlay_is_open()
    }

    /// The open overlay's key rules: the overlay owns the keyboard while it
    /// is open — a key it binds runs its action, any other key is dropped,
    /// and no surface sees a chord. Returns whether the Client's run should
    /// end, which only the daemon-lost dialog's quit choice asks for.
    pub(crate) fn apply_gui_overlay_key(&mut self, key: KeyEvent) -> bool {
        // The overlay is taken out of the state, so every arm below reads the
        // `App` and the GUI state freely and the facts it needs are read once,
        // exhaustively, before the key rules run.
        let Some(mut overlay) = self.gui.overlay.take() else {
            return false;
        };
        let facts = self.gui_overlay_key_facts(&overlay, key);
        let outcome = match &mut overlay {
            GuiOverlay::RowMenu(menu) => menu.apply_key(key),
            GuiOverlay::PlayerMenu(menu) => apply_overlay_list_key(&mut menu.cursor, key, 1),
            GuiOverlay::TrackPopover(popover) => {
                apply_overlay_list_key(&mut popover.cursor, key, facts.choices)
            }
            GuiOverlay::TargetChooser(chooser) => {
                apply_overlay_list_key(&mut chooser.cursor, key, facts.choices)
            }
            GuiOverlay::SpeakerDropdown(dropdown) => dropdown.apply_key(
                key,
                &facts.speaker_rows,
                facts.speaker_device_part,
                facts.volume,
            ),
            GuiOverlay::QueueChooser(chooser) => chooser.apply_key(key, &facts.queue_entries),
            // The rename dialog dismisses on Esc and swallows every other
            // chord: its text editing belongs to the window's field, and a
            // chord that ever reaches the core runs no shortcut beneath it
            // (design D5).
            GuiOverlay::RenameFilesystem { .. } => match key.code {
                Key::Esc if key.modifiers.is_empty() => OverlayKeyOutcome::Dismiss,
                _ => OverlayKeyOutcome::Consumed,
            },
            // The shared confirmation modal's key rules: Enter accepts and
            // Esc cancels — the TUI's Confirm component (`confirm_intent_for_key`)
            // rule for rule. Every other chord is consumed and the modal
            // stays up.
            GuiOverlay::Confirm(modal) => match key.code {
                Key::Enter => OverlayKeyOutcome::AnswerConfirm {
                    action: modal.on_confirm.clone(),
                    key: KeyEvent::new(Key::Enter, KeyModifiers::NONE),
                },
                Key::Esc => OverlayKeyOutcome::AnswerConfirm {
                    action: modal.on_confirm.clone(),
                    key: KeyEvent::new(Key::Esc, KeyModifiers::NONE),
                },
                _ => OverlayKeyOutcome::Consumed,
            },
            // The daemon-lost dialog binds its three recovery choices and
            // nothing else: the TUI's component binds no default answer, and
            // the dialog blocks every other key until a choice runs
            // (`daemon-disconnect-handling`: "SHALL NOT act on other key
            // presses while the dialog is open"). Esc included — there is no
            // dismissing it back to a dead Owner.
            GuiOverlay::DaemonLost(_) => match facts.daemon_lost_entry {
                Some(index) => OverlayKeyOutcome::Execute(index),
                None => OverlayKeyOutcome::Consumed,
            },
        };
        match outcome {
            OverlayKeyOutcome::Consumed => {
                self.gui.overlay = Some(overlay);
                false
            }
            OverlayKeyOutcome::Dismiss => false,
            // The execution takes the overlay back out of the state itself, as
            // it did when the key rules borrowed it in place.
            OverlayKeyOutcome::Execute(index) => {
                self.gui.overlay = Some(overlay);
                self.execute_gui_overlay_entry(index)
            }
            OverlayKeyOutcome::AnswerConfirm { action, key } => {
                self.app.apply_confirm_action(action, key);
                false
            }
            OverlayKeyOutcome::RenameQueue { queue, name } => {
                self.gui.overlay = Some(overlay);
                self.rename_named_queue(queue, &name);
                false
            }
            // The Speaker dropdown's volume step and mute toggle leave it
            // open: they act on the shown Player owner, not on a row.
            OverlayKeyOutcome::SetVolume(percent) => {
                self.gui.overlay = Some(overlay);
                self.app.set_player_volume(percent);
                false
            }
            OverlayKeyOutcome::ToggleMute => {
                self.gui.overlay = Some(overlay);
                self.app.toggle_player_mute();
                false
            }
            // A device choice closes the dropdown, as the device row's press
            // does; the intent itself resolves the name against the live
            // snapshot, so a sink that just left sends nothing.
            OverlayKeyOutcome::ChooseDevice(sink_name) => {
                self.app.choose_audio_output(sink_name);
                false
            }
        }
    }

    /// The facts the open overlay's key rules read from the `App` and the GUI
    /// state: the live choice count its cursor clamps against (the same list
    /// the frame projects), the Queue chooser's live entry list, the
    /// daemon-lost dialog's chord entry, and the Speaker dropdown's live rows
    /// and volume. One exhaustive match, so a new overlay variant states what
    /// it needs instead of inheriting a fallback.
    fn gui_overlay_key_facts(&self, overlay: &GuiOverlay, key: KeyEvent) -> OverlayKeyFacts {
        let mut facts = OverlayKeyFacts {
            choices: 0,
            queue_entries: Vec::new(),
            daemon_lost_entry: None,
            speaker_rows: Vec::new(),
            speaker_device_part: false,
            volume: 0,
        };
        match overlay {
            // The row menu clamps against its own entries, the player menu has
            // one, and the modals bind only their own answer chords, so none
            // of them reads a choice list here.
            GuiOverlay::RowMenu(_)
            | GuiOverlay::PlayerMenu(_)
            | GuiOverlay::Confirm(_)
            | GuiOverlay::RenameFilesystem { .. } => {}
            GuiOverlay::TrackPopover(popover) => {
                facts.choices = self
                    .track_chip_popover_choices(popover.chip)
                    .map_or(0, |choices| choices.len());
            }
            GuiOverlay::TargetChooser(_) => {
                facts.choices = self.app.playback_target_choices().len();
            }
            GuiOverlay::SpeakerDropdown(_) => {
                let availability = self.app.audio_output_availability();
                facts.speaker_device_part = device_part_enabled(&availability);
                facts.speaker_rows = speaker_rows(self.app.audio_output_snapshot());
                // The same level the frame paints (the owner's reported volume
                // while it is active, `ui_volume` while it is not), so the
                // Left/Right key steps agree with the slider and with the
                // volume keys. The mute never zeroes it: the mute row carries
                // that fact.
                facts.volume = LocalPlaybackTarget::volume_level(&self.app);
            }
            GuiOverlay::QueueChooser(_) => {
                facts.queue_entries = self.queue_chooser_entries();
                facts.choices = facts.queue_entries.len();
            }
            GuiOverlay::DaemonLost(_) => {
                facts.daemon_lost_entry = daemon_lost_entry_index(key.code);
            }
        }
        facts
    }

    /// Execute the open overlay's entry at `index`, then close the overlay —
    /// the TUI menu's Select flow (dismiss, then dispatch), with the row
    /// menu's action carrying its own resolved queue index (D2). Returns
    /// whether the Client's run should end, which only the daemon-lost
    /// dialog's quit choice asks for.
    pub(super) fn execute_gui_overlay_entry(&mut self, index: usize) -> bool {
        // The daemon-lost dialog answers through the shared `App` action and
        // keeps its own held state while the answer runs: a failed restart
        // writes its diagnostic into that same state, so the overlay is not
        // taken here.
        if matches!(self.gui.overlay, Some(GuiOverlay::DaemonLost(_))) {
            return self.apply_gui_daemon_lost_choice(index);
        }
        let Some(overlay) = self.gui.overlay.take() else {
            return false;
        };
        match overlay {
            GuiOverlay::RowMenu(menu) => {
                let Some(entry) = menu.entries.into_iter().nth(index) else {
                    return false;
                };
                let Some(action) = entry.action else {
                    return false;
                };
                // The shared GUI step of design D4 item 7 runs before the
                // shared executor: the Filesystem rename and delete actions
                // name no overlay the core knows, so the GUI opens the rename
                // dialog and calls the delete request itself (change
                // `filesystem-item-rename-delete`, task 4.3).
                if crate::gui_core::gui_library::run_filesystem_context_action(
                    &mut self.app,
                    &mut self.gui,
                    &action,
                ) {
                    return false;
                }
                // The GUI row menu carries no bulk action (the canvas's menu
                // is a per-row menu), so no selection cleanup joins the
                // dispatch.
                self.app.execute_context_action(Some(action), None);
            }
            // The player menu's single entry toggles the auto-hide
            // preference, the same effect the entry's press applies through
            // its select request.
            GuiOverlay::PlayerMenu(_) => self.toggle_gui_player_auto_hide(),
            GuiOverlay::TrackPopover(popover) => {
                let Some(chips) = self.app.track_chips() else {
                    return false;
                };
                let choices = track_popover_choices(popover.chip, &chips);
                let Some(choice) = choices.get(index) else {
                    return false;
                };
                self.apply_track_choice(popover.chip, choice.id);
            }
            // A chooser Enter selects the cursor choice's output: the same
            // dispatch the TUI's Sessions sidebar applies on its selected
            // row — resolve the choice's stable key against the current
            // target snapshot, and do nothing when the target is gone
            // (design D6's shell-side resolution, applied Client-side).
            GuiOverlay::TargetChooser(_) => {
                let Some(choice) = self.app.playback_target_choices().get(index).cloned() else {
                    return false;
                };
                self.select_chooser_target(&choice.key);
            }
            // A Queue chooser Enter shows the entry under the cursor: the same
            // show its press runs, and no playback starts, stops, or moves
            // (spec `gui-queue-chooser` "The chooser lists local queues and
            // connected peers").
            GuiOverlay::QueueChooser(_) => {
                let Some(entry) = self.queue_chooser_entries().into_iter().nth(index) else {
                    return false;
                };
                match entry.queue {
                    Some(queue) => self.app.show_named_queue(queue),
                    None => self.app.show_peer_entry(),
                }
            }
            // The Speaker dropdown's Enter executes no row index: its key
            // rules choose a device directly (`ChooseDevice`), and Enter on
            // the volume or mute row does nothing. The rename dialog executes
            // no entry index either: its commit and cancel arrive as their
            // own core inputs, and its key rules dismiss or consume every
            // chord, so no path reaches this arm.
            GuiOverlay::SpeakerDropdown(_) | GuiOverlay::RenameFilesystem { .. } => {}
            // A confirm button's press runs the same execution the button's
            // key hint applies: resolve the hint to its chord and answer
            // through the shared confirm dispatcher, then close the modal.
            GuiOverlay::Confirm(modal) => {
                let Some(button) = modal.buttons.get(index) else {
                    return false;
                };
                let Some(key) = confirm_button_key(&button.keys) else {
                    return false;
                };
                let action = modal.on_confirm.clone();
                self.gui.overlay = None;
                self.app
                    .apply_confirm_action(action, KeyEvent::new(key, KeyModifiers::NONE));
            }
            GuiOverlay::DaemonLost(_) => return false,
        }
        false
    }
}
