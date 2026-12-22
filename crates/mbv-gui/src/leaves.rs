//! The GUI Client's [`GuiSurfaceLeaf`] adapters (design D8 of
//! `gui-component-architecture`): the first slice's Surface state seen from
//! the shared router's leaf side. Each adapter takes the semantic target the
//! window painted and the gesture that landed on it, and emits the same
//! semantic `Msg`s the matching TUI component's pointer path emits — the
//! interaction rules stay in the Client core and the Surface state, never
//! here.
//!
//! The adapters are constructed per routing call over the core thread's own
//! fields; they hold no state of their own. The chooser and popover presses
//! resolve their painted row indexes against [`PaintedChoices`], the lists the
//! last window painted, so a change between paint and press selects the
//! painted choice or nothing.

use crate::gui_core::GuiSurfaceLeaf;
use mbv_queue::NamedQueueId;
use mbv_surfaces::queue::QueueSurface;
use mbv_ui_msg::{
    ComponentId, KeyEvent, LeafKeyResult, Msg, PlaybackRequest, QueueMove, ShellRequest,
    TrackChipKind,
};

use crate::bridge::intent::GuiPointerGesture;
use crate::bridge::layout::{QueuePlaybackTargetId, QueueTargetId, RegionTarget, SpeakerTargetId};
use crate::painted_choices::PaintedChoices;

/// The Queue panel's leaf: the Queue Surface state.
///
/// The QUEUE list sends a row's press, activation, menu, and reorder as a
/// `GuiListIntent` (`core_thread/intents.rs`), so the pointer path here covers
/// only the painted queue targets that name no row: the header's controls, the
/// open row menu's entries, and the Queue chooser's entries. The per-target
/// handling otherwise mirrors the TUI Queue component's pointer path
/// (`mbv-components` `queue/pointer.rs`).
pub(crate) struct QueueLeaf<'a> {
    surface: &'a mut QueueSurface,
}

impl<'a> QueueLeaf<'a> {
    pub(crate) fn new(surface: &'a mut QueueSurface) -> Self {
        Self { surface }
    }

    /// The act the window reports for one painted target (design D8): the
    /// per-target handling below, keyed by the target the component painted
    /// instead of a resolved point. The QUEUE list sends a row's press,
    /// activation, menu, and reorder as a `GuiListIntent`
    /// (`core_thread/intents.rs`), so no painted queue target names a row and
    /// the Surface state takes no part in a pointer act.
    pub(crate) fn act(target: &RegionTarget, gesture: GuiPointerGesture) -> Option<Msg> {
        match gesture {
            GuiPointerGesture::Press => Self::press(target),
            GuiPointerGesture::DoubleClick => Self::double_click(target),
            // No painted queue target opens a menu, and the Queue paints no
            // scrubber: the QUEUE list sends a row's menu as a `GuiListIntent`,
            // and a seek names no queue region. A slider's slide names the
            // Speaker dropdown's volume row, never a queue target.
            GuiPointerGesture::Context
            | GuiPointerGesture::Seek(_)
            | GuiPointerGesture::Slide(_) => None,
        }
    }

    /// The double-click a queue target takes (spec `gui-queue-chooser` "A
    /// double click on a local entry opens its name"): a local chooser entry
    /// opens that queue's name for edit, whichever queue the panel shows.
    /// Every other target answers nothing — the peer entry owns no Named
    /// queue, so it has no name to edit, and no header control, row menu
    /// entry, or row carries a double-click of its own.
    fn double_click(target: &RegionTarget) -> Option<Msg> {
        match target {
            RegionTarget::Queue(QueueTargetId::QueueChooserEntry(raw)) => Some(Msg::Playback(
                PlaybackRequest::RenameQueue(NamedQueueId::from_raw(*raw)),
            )),
            RegionTarget::Queue(
                QueueTargetId::QueueChooserPeer
                | QueueTargetId::QueueChooser
                | QueueTargetId::Filter
                | QueueTargetId::NewQueue
                | QueueTargetId::CloseQueue
                | QueueTargetId::ToggleVideoInWindow
                | QueueTargetId::RowMenuEntry(_)
                | QueueTargetId::Slot(_)
                | QueueTargetId::RowPlay(_)
                | QueueTargetId::PlaylistPill,
            )
            // The transport band's and the Speaker control's regions resolve
            // in their own leaf, which reads a double-click as the press it
            // pairs with, and the overlay buttons resolve in the core's own
            // arm.
            | RegionTarget::QueuePlayback(_)
            | RegionTarget::Speaker(_)
            | RegionTarget::Confirm(_)
            | RegionTarget::DaemonLost(_) => None,
        }
    }

    /// The press a queue target takes: a header control's request or the open
    /// row menu's entry. The QUEUE list sends a row's press as a
    /// `GuiListIntent`, and the GUI paints no queue row region, so the row
    /// targets resolve to nothing here.
    fn press(target: &RegionTarget) -> Option<Msg> {
        match target {
            // The open row menu's entry: the Client core executes the entry
            // the index names in the menu it opened. The menu carries its
            // entries' resolved queue targets, so the press addresses the
            // row painted for them.
            RegionTarget::Queue(QueueTargetId::RowMenuEntry(index)) => Some(Msg::Shell(Box::new(
                ShellRequest::ContextMenuSelect(*index),
            ))),
            // The queue header's filter control (row 6.5): the press emits the
            // request whose App-side effect the `/` chord dispatches, so the
            // control and the chord run one path.
            RegionTarget::Queue(QueueTargetId::Filter) => {
                Some(Msg::Playback(PlaybackRequest::ActivateQueueFilter))
            }
            // The queue header's Queue chooser button (gui-named-queues design
            // D9): the press emits the request the GUI-only `t` chord
            // dispatches, so the control and the chord run one path.
            RegionTarget::Queue(QueueTargetId::QueueChooser) => {
                Some(Msg::Playback(PlaybackRequest::QueueChooserToggle))
            }
            // The queue header's new-queue control (design D9): the same
            // request `Ctrl+T` dispatches.
            RegionTarget::Queue(QueueTargetId::NewQueue) => {
                Some(Msg::Playback(PlaybackRequest::NewQueue))
            }
            // The queue header's close control (design D9): the same request
            // `Ctrl+W` dispatches. A disabled control reports no region, so a
            // press never reaches this arm.
            RegionTarget::Queue(QueueTargetId::CloseQueue) => {
                Some(Msg::Playback(PlaybackRequest::CloseQueue))
            }
            // The queue header's video-in-window control (design D5 of
            // `toggle-video-in-window`): the press emits the request whose
            // App-side effect flips the flag, saves it, and states the route.
            // The control has no chord, so this press is the toggle's only
            // entry.
            RegionTarget::Queue(QueueTargetId::ToggleVideoInWindow) => {
                Some(Msg::Playback(PlaybackRequest::ToggleVideoInWindow))
            }
            // One entry of the open Queue chooser (task 8.3): the press shows
            // the queue the painted entry named, through the same request the
            // chooser's Enter resolves to, so the press and the key run one
            // path. The region carries the entry's own queue identity, so a
            // list change between the paint and the press shows the painted
            // queue or nothing, never its neighbour.
            RegionTarget::Queue(QueueTargetId::QueueChooserEntry(raw)) => Some(Msg::Playback(
                PlaybackRequest::QueueChooserEntry(Some(NamedQueueId::from_raw(*raw))),
            )),
            // The open Queue chooser's peer entry (task 8.3): the peer owns no
            // Named queue, so the entry's identity is the peer itself.
            RegionTarget::Queue(QueueTargetId::QueueChooserPeer) => {
                Some(Msg::Playback(PlaybackRequest::QueueChooserEntry(None)))
            }
            // The QUEUE list sends a row's press, activation, and menu as a
            // `GuiListIntent`, and the GUI paints no such region: the row's own
            // target and its hover Play control resolve to nothing here. The
            // footer's playlist pill is informational in the GUI too (its
            // layout report carries no `playlistPill` region — the GUI presents
            // no playlists surface), while the TUI's pill opens the Playlists
            // overlay.
            RegionTarget::Queue(
                QueueTargetId::Slot(_) | QueueTargetId::RowPlay(_) | QueueTargetId::PlaylistPill,
            )
            | RegionTarget::QueuePlayback(_)
            // The Speaker control's regions resolve in the transport band's
            // leaf below: its rows are the shown Player owner's volume, mute,
            // and output choice, not a queue row.
            | RegionTarget::Speaker(_)
            // A confirm button and a daemon-lost dialog's button resolve in
            // the core's own route_pointer arm, never through a surface
            // leaf.
            | RegionTarget::Confirm(_)
            | RegionTarget::DaemonLost(_) => None,
        }
    }
}

impl GuiSurfaceLeaf for QueueLeaf<'_> {
    fn id(&self) -> ComponentId {
        ComponentId::Queue
    }

    fn visual_selection_active(&self) -> bool {
        // The TUI's Visual-selection fact is the focused list's non-empty
        // mark set (`SelectionSummary::count`).
        !self.surface.multi_selection().is_empty()
    }

    fn key(&mut self, key: KeyEvent) -> LeafKeyResult {
        self.surface.key(key)
    }

    fn move_selected_row(&mut self, direction: QueueMove) -> Option<Msg> {
        self.surface.selected_move_request(direction)
    }
}

/// Which transport controls are actionable: the Queue playback projection's
/// availability, read at routing time. The window paints an unavailable
/// control dimmed and still reports its region, so the leaf carries the gate
/// the TUI component resolves against its transport projection.
#[derive(Debug, Clone, Copy)]
pub(crate) struct TransportAvailability {
    pub(crate) stop: bool,
    pub(crate) previous: bool,
    pub(crate) next: bool,
}

/// The Queue playback panel's leaf: the Queue playback Surface state, the
/// transport availability, and the choice lists the last window paint.
///
/// The arms mirror the TUI Queue playback panel's pointer path: the transport
/// glyphs act on a left press — the second press of a double-click pair
/// included, so a double-click on a glyph toggles twice and nets out — and
/// the seekbar seeks on a press (the `gui-client` spec's single-press seek)
/// to the fraction the window's scrubber derived. The footer band's target
/// control opens the chooser the Sessions sidebar is in the TUI, a
/// chooser row selects its painted output through the same `SelectSession`
/// request, and the footer's collapse control and the folded line's expand
/// control run the `z`/`q` toggles' dispatches. The audio and subtitle chips toggle their track
/// popover through the `OpenTrackPopover` request's open path, and a
/// popover row selects the track its painted row named (row 6.5's review of
/// row 6.4: the index addresses the list the window painted).
/// The visual slot's chrome menu is a surface the
/// first slice does not present, so a right press resolves to nothing here.
pub(crate) struct PlaybackLeaf<'a> {
    availability: TransportAvailability,
    /// The choice lists the window last painted: a chooser or popover
    /// row's index resolves against what the window shows, not a fresh
    /// projection that may have shifted under it.
    painted: &'a PaintedChoices,
}

impl<'a> PlaybackLeaf<'a> {
    pub(crate) fn new(availability: TransportAvailability, painted: &'a PaintedChoices) -> Self {
        Self {
            availability,
            painted,
        }
    }

    /// The act the window reports for one painted target (design D8): the
    /// per-target handling below, keyed by the target the component painted. A
    /// seek carries the fraction the window's scrubber derived from its bar,
    /// and a right press opens the player menu.
    pub(crate) fn act(&mut self, target: &RegionTarget, gesture: GuiPointerGesture) -> Option<Msg> {
        match gesture {
            GuiPointerGesture::Press | GuiPointerGesture::DoubleClick => self.press(target, None),
            // The act carries the fraction as an `f32`; the Surface state's
            // seek takes an `f64`, and the widening is exact.
            GuiPointerGesture::Seek(fraction) => self.press(target, Some(f64::from(fraction))),
            // A slider's value is a percentage of the shown Player owner's own
            // range, so it names the Speaker dropdown's volume row and nothing
            // else.
            GuiPointerGesture::Slide(value) => match target {
                RegionTarget::Speaker(SpeakerTargetId::Volume) => {
                    Some(Msg::Playback(PlaybackRequest::SetPlayerVolume(value)))
                }
                _ => None,
            },
            // A right press anywhere on the transport band opens the player
            // menu at the pointer (gui-player-overlay-menu). The act carries no
            // point: the window keeps the press point in its menu anchor
            // (`MenuAnchor`) and paints the card there, so the request's
            // coordinates are the zero point.
            GuiPointerGesture::Context => Some(Msg::Playback(PlaybackRequest::OpenPlayerMenu {
                x: 0.0,
                y: 0.0,
            })),
        }
    }

    /// The action a press over the transport band takes. The glyph arms run
    /// on every left press, exactly as the TUI's `Down` arms do, and the
    /// seekbar seeks to the fraction the press or the seek names (the
    /// `gui-client` spec's "a press on the bar SHALL seek"), through the same
    /// fraction rule the double-click seek used.
    fn press(&self, target: &RegionTarget, seek: Option<f64>) -> Option<Msg> {
        match target {
            RegionTarget::QueuePlayback(QueuePlaybackTargetId::PlayPause) => {
                Some(Msg::Playback(PlaybackRequest::TogglePlayPause))
            }
            RegionTarget::QueuePlayback(QueuePlaybackTargetId::Stop) if self.availability.stop => {
                Some(Msg::Playback(PlaybackRequest::Stop))
            }
            RegionTarget::QueuePlayback(QueuePlaybackTargetId::Previous)
                if self.availability.previous =>
            {
                Some(Msg::Playback(PlaybackRequest::Previous))
            }
            RegionTarget::QueuePlayback(QueuePlaybackTargetId::Next) if self.availability.next => {
                Some(Msg::Playback(PlaybackRequest::Next))
            }
            // The back and forward controls press the canvas transport's
            // deeper steps (add-tauri-gui-client row 6.4, the "back 10 s,
            // forward 30 s" spec): the same commands the `seek_back_10` and
            // `seek_forward_30` chords dispatch, never the TUI's ±5 s
            // `seek_back`/`seek_forward`.
            RegionTarget::QueuePlayback(QueuePlaybackTargetId::SeekBack) => {
                Some(Msg::Playback(PlaybackRequest::SeekRelative(-10.0)))
            }
            RegionTarget::QueuePlayback(QueuePlaybackTargetId::SeekForward) => {
                Some(Msg::Playback(PlaybackRequest::SeekRelative(30.0)))
            }
            // The footer's playback-target control emits the same opener the
            // TUI's indicator sends the Sessions sidebar; the GUI's
            // counterpart is the Client-core chooser overlay.
            RegionTarget::QueuePlayback(QueuePlaybackTargetId::PlaybackTarget) => {
                Some(Msg::Shell(Box::new(ShellRequest::OpenSessions)))
            }
            // A chooser row resolves its painted index to the choice's stable
            // key and selects that output: the local output, or a remote target.
            RegionTarget::QueuePlayback(QueuePlaybackTargetId::TargetChoice(index)) => self
                .painted
                .target_key(*index)
                .map(|key| Msg::Shell(Box::new(ShellRequest::SelectChooserTarget(key.clone())))),
            // The chooser's Refresh row starts the discovery the TUI's F3
            // refresh starts. The Client core keeps the chooser open.
            RegionTarget::QueuePlayback(QueuePlaybackTargetId::RefreshTargets) => {
                Some(Msg::Shell(Box::new(ShellRequest::RefreshSessions)))
            }
            // The audio and subtitle chips emit the popover's opener: the
            // press toggles the open popover as the target press toggles
            // the chooser. The video chip is label-only (design D4a's
            // ruling), so it reports no region.
            RegionTarget::QueuePlayback(QueuePlaybackTargetId::AudioChip) => Some(Msg::Playback(
                PlaybackRequest::OpenTrackPopover(TrackChipKind::Audio),
            )),
            RegionTarget::QueuePlayback(QueuePlaybackTargetId::SubtitleChip) => Some(
                Msg::Playback(PlaybackRequest::OpenTrackPopover(TrackChipKind::Subtitles)),
            ),
            // A track popover row resolves its painted index to the track id
            // the window painted, so a list change between paint and press
            // switches that track or none, never the neighbour; the App runs
            // the same execution the popover's Enter applies.
            RegionTarget::QueuePlayback(QueuePlaybackTargetId::TrackPopoverChoice(index)) => self
                .painted
                .popover_track_id(*index)
                .map(|track_id| Msg::Playback(PlaybackRequest::TrackPopoverSelect(track_id))),
            // The footer's collapse control and the folded queue line's
            // queue-fold control run the `z`/`q` toggles' own dispatch.
            RegionTarget::QueuePlayback(QueuePlaybackTargetId::Collapse) => {
                Some(Msg::Playback(PlaybackRequest::TogglePanelCollapse))
            }
            RegionTarget::QueuePlayback(QueuePlaybackTargetId::QueueFold) => {
                Some(Msg::Playback(PlaybackRequest::ToggleQueueFold))
            }
            // The player menu's auto-hide entry runs the entry through the
            // same execution the menu's Enter applies, and the menu closes
            // with it (gui-player-overlay-menu).
            RegionTarget::QueuePlayback(QueuePlaybackTargetId::PlayerMenuEntry) => {
                Some(Msg::Playback(PlaybackRequest::PlayerMenuSelect))
            }
            // The Queue header bar's Speaker control and its dropdown (design D8 of
            // `local-audio-output`): the icon toggles the dropdown, the mute
            // row runs the mute toggle the plain mute key dispatches, and a
            // device row names the sink it painted by its stable `node.name` —
            // never its position — so the App resolves it against its live
            // snapshot. "System default" sends the absence of a choice. The
            // volume row's value arrives as a slide, not a press.
            RegionTarget::Speaker(target) => speaker_act(target),
            // The seekbar seeks to the fraction the press or the seek names: a
            // press that resolved to the bar carries the fraction its column
            // spans, and a target that is no bar carries none.
            RegionTarget::QueuePlayback(QueuePlaybackTargetId::Seekbar) => {
                seek.map(|fraction| Msg::Playback(PlaybackRequest::SeekTo(fraction)))
            }
            _ => None,
        }
    }
}

impl GuiSurfaceLeaf for PlaybackLeaf<'_> {
    fn id(&self) -> ComponentId {
        ComponentId::QueuePlaybackPanel
    }

    fn visual_selection_active(&self) -> bool {
        // The transport band holds no list selection.
        false
    }

    fn key(&mut self, _key: KeyEvent) -> LeafKeyResult {
        // The transport band has no key rules of its own: every transport
        // chord routes through the central router as an App command.
        LeafKeyResult::Unhandled
    }

    fn move_selected_row(&mut self, _direction: QueueMove) -> Option<Msg> {
        // The transport band paints no queue rows, so it holds no selection
        // for the GUI-only row move to address.
        None
    }
}

/// The message one Speaker control region sends (design D8 of
/// `local-audio-output`): the icon toggles the dropdown, the mute row toggles
/// the shown Player owner's mute, a device row names the sink it painted, and
/// "System default" removes mbv's choice. The volume row takes no press — its
/// value arrives as a slide — so it sends nothing.
fn speaker_act(target: &SpeakerTargetId) -> Option<Msg> {
    match target {
        SpeakerTargetId::Control => Some(Msg::Playback(PlaybackRequest::ToggleSpeakerDropdown)),
        SpeakerTargetId::Mute => Some(Msg::Playback(PlaybackRequest::ToggleMute)),
        SpeakerTargetId::SystemDefault => {
            Some(Msg::Playback(PlaybackRequest::ChooseAudioOutput(None)))
        }
        SpeakerTargetId::Device(name) => Some(Msg::Playback(PlaybackRequest::ChooseAudioOutput(
            Some(name.clone()),
        ))),
        SpeakerTargetId::Volume => None,
    }
}

#[cfg(test)]
mod tests;
