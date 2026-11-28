//! The GUI Client's [`GuiSurfaceLeaf`] adapters (design D4 of
//! `add-tauri-gui-client`): the first slice's Surface state seen from the
//! shared router's leaf side. Each adapter resolves one recognized gesture
//! against the combined hit map of the last `LayoutReport`, claims only the
//! regions its surface painted, and emits the same semantic `Msg`s the
//! matching TUI component's pointer path emits — the interaction rules stay
//! in the Client core and the Surface state, never here.
//!
//! The adapters are constructed per routing call over the core thread's own
//! fields; they hold no state of their own. The seekbar's scrub throttle
//! lives in the [`QueuePlaybackSurface`] (shared Surface state), and the
//! queue's row drag lives in the [`QueueSurface`]: motion after a press on a
//! row starts it, further motion previews the drop, and the release emits the
//! one move request (add-tauri-gui-client row 6.5). The chooser and popover presses resolve
//! their painted row indexes against [`PaintedChoices`], the lists the last
//! window painted, so a change between paint and press selects the
//! painted choice or nothing.

use crate::gui_core::GuiSurfaceLeaf;
use mbv_queue::{NamedQueueId, QueueSlotId};
use mbv_surfaces::gesture::{ClickSelection, PointerGesture};
use mbv_surfaces::media_list::{MediaListOperation, RowIntent};
use mbv_surfaces::queue::{QueueRowInsertionSide, QueueSurface};
use mbv_surfaces::queue_playback::QueuePlaybackSurface;
use mbv_surfaces::{HitMap, HitRegion};
use mbv_ui_model::context_menu::ContextMenuTargets;
use mbv_ui_model::playback::VOLUME_STEP;
use mbv_ui_msg::{
    ComponentId, KeyEvent, LeafKeyResult, Msg, PlaybackRequest, Position, QueueMove, QueueRequest,
    ShellRequest, TrackChipKind,
};

use crate::bridge::intent::GuiPointerGesture;
use crate::bridge::layout::{
    QueuePlaybackTargetId, QueueTargetId, RegionTarget, StatusBarTargetId,
};
use crate::painted_choices::PaintedChoices;

/// The point a gesture resolves against: its own position, or the leading
/// edge of a drag (the row the pointer reached). A `DragEnd` carries no
/// point — it only closes the drag — and resolves to nothing.
pub(crate) fn gesture_point(gesture: &PointerGesture<Position>) -> Option<Position> {
    match *gesture {
        PointerGesture::Click { at, .. }
        | PointerGesture::DoubleClick(at)
        | PointerGesture::RightClick(at)
        | PointerGesture::Scroll { at, .. }
        | PointerGesture::Drag { to: at, .. } => Some(at),
        PointerGesture::DragEnd => None,
    }
}

/// The wheel act's one notch as the Surface state's whole step (design D8):
/// the act carries one notch's signed amount, and the surfaces step one row —
/// or one volume step — per notch.
fn wheel_step(delta: f32) -> i64 {
    if delta > 0.0 {
        1
    } else if delta < 0.0 {
        -1
    } else {
        0
    }
}

/// The queue row a region names, if it names a row: the row's own region.
pub(crate) fn row_region_target(target: &RegionTarget) -> Option<QueueSlotId> {
    match target {
        RegionTarget::Queue(QueueTargetId::Slot(raw)) => Some(QueueSlotId::from_raw(*raw)),
        // The row's hover Play control is no row region: a press on it plays
        // the row (design D6 of `gui-row-hover-actions`), so it names no drag
        // anchor. Every other queue target resolves to no row either.
        RegionTarget::Queue(
            QueueTargetId::RowPlay(_)
            | QueueTargetId::PlaylistPill
            | QueueTargetId::RowMenuEntry(_)
            | QueueTargetId::Filter
            | QueueTargetId::QueueChooser
            | QueueTargetId::NewQueue
            | QueueTargetId::CloseQueue
            | QueueTargetId::RenameQueue
            | QueueTargetId::QueueChooserEntry(_)
            | QueueTargetId::QueueChooserPeer,
        )
        | RegionTarget::QueuePlayback(_)
        | RegionTarget::StatusBar(_)
        | RegionTarget::Confirm(_)
        | RegionTarget::DaemonLost(_)
        | RegionTarget::Attach(_) => None,
    }
}

/// The queue row the point lands on, resolved against the reported regions:
/// the row's own region.
pub(crate) fn row_slot_at(regions: &HitMap<RegionTarget>, at: Position) -> Option<QueueSlotId> {
    regions.resolve(at).and_then(row_region_target)
}

/// The queue row the pointer hovers, resolved against the reported regions: the
/// row's own region, or the row whose hover Play control holds the point. The
/// control sits over its row, so a pointer resting on it keeps that row hovered
/// — otherwise the hover would clear, the next report would re-resolve the point
/// to the row beneath, and the control would flicker under a resting pointer
/// (design D6 of `gui-row-hover-actions`). Every other routing rule (press,
/// wheel, right-click, drag) keeps [`row_slot_at`], so the control stays no row
/// for them.
pub(crate) fn row_hover_at(regions: &HitMap<RegionTarget>, at: Position) -> Option<QueueSlotId> {
    regions.resolve(at).and_then(row_hover_target)
}

/// The queue row a target hovers, the target-side rule of [`row_hover_at`]:
/// the row's own region, or the row whose hover Play control the target is.
pub(crate) fn row_hover_target(target: &RegionTarget) -> Option<QueueSlotId> {
    match target {
        RegionTarget::Queue(QueueTargetId::RowPlay(raw)) => Some(QueueSlotId::from_raw(*raw)),
        target => row_region_target(target),
    }
}

/// The last painted seekbar region holding `at`, the resolution precedence
/// the hit map gives the last push; `None` when the pointer is away from the
/// bar.
pub(crate) fn seekbar_region(regions: &HitMap<RegionTarget>, at: Position) -> Option<HitRegion> {
    regions
        .iter()
        .filter(|(region, target)| {
            matches!(
                target,
                RegionTarget::QueuePlayback(QueuePlaybackTargetId::Seekbar)
            ) && region.contains(at)
        })
        .last()
        .map(|(region, _)| *region)
}

/// The Queue panel's leaf: the Queue Surface state and the reported regions.
///
/// The click, double-click, right-click, wheel, and drag arms mirror the
/// TUI Queue component's pointer path (`mbv-components` `queue/pointer.rs`)
/// with the reported regions in place of its retained paint geometry, plus
/// the canvas queue's row gestures (add-tauri-gui-client row 6.5): a press on
/// a row arms its drag and selects it, a right-click opens the row menu, and
/// an open menu's entry executes. The playlist pill's click opens the TUI's
/// playlists overlay, which the first slice does not present, so it resolves
/// to nothing here — the same documented absence the GUI dispatch records for
/// the surfaces it has not ported.
pub(crate) struct QueueLeaf<'a> {
    surface: &'a mut QueueSurface,
    regions: &'a HitMap<RegionTarget>,
}

impl<'a> QueueLeaf<'a> {
    pub(crate) fn new(surface: &'a mut QueueSurface, regions: &'a HitMap<RegionTarget>) -> Self {
        Self { surface, regions }
    }

    /// The act the window reports for one painted target (design D8): the
    /// per-target handling below, keyed by the target the component painted
    /// instead of a resolved point. A press the window reports takes the plain
    /// selection: the list act is what carries the toggle and range modes
    /// (`GuiListIntent::press`).
    pub(crate) fn act(&mut self, target: RegionTarget, gesture: GuiPointerGesture) -> Option<Msg> {
        match gesture {
            GuiPointerGesture::Press => self.press(&target, ClickSelection::Plain),
            GuiPointerGesture::DoubleClick => self.activate(&target),
            GuiPointerGesture::Context => self.menu(&target),
            GuiPointerGesture::Wheel(delta) => self.scroll(&target, wheel_step(delta)),
            // The Queue paints no scrubber, so a seek names no queue region.
            GuiPointerGesture::Seek(_) => None,
        }
    }

    /// The row region under `at`, with its slot: the last painted row region
    /// holding the point. A row drag reads the pointer's half of the region
    /// it names, so the insertion side follows the painted row's height.
    fn row_region_at(&self, at: Position) -> Option<(HitRegion, QueueSlotId)> {
        self.regions
            .iter()
            .filter_map(|(region, target)| row_region_target(target).map(|slot| (*region, slot)))
            .filter(|(region, _)| region.contains(at))
            .last()
    }

    /// The viewport length the row-local delegation clamps its wheel with:
    /// the capacity the window reported, at least one row.
    fn viewport_len(&self) -> usize {
        self.surface.viewport_height().max(1)
    }

    /// Select a row and emit the TUI single click's App effects.
    fn select_row(&mut self, target: QueueSlotId, selection: ClickSelection) -> Msg {
        let operation = match selection {
            ClickSelection::Plain => MediaListOperation::Select(target),
            ClickSelection::Toggle => MediaListOperation::Toggle(target),
            ClickSelection::Range => MediaListOperation::Range(target),
        };
        self.surface
            .delegate_operation_with_viewport_len(operation, self.viewport_len());
        Msg::Shell(Box::new(ShellRequest::QueueRowClick {
            slot_id: self.surface.selected_target().copied(),
        }))
    }

    /// Select a row and emit the activation request the double-click emits.
    fn activate_row(&mut self, target: QueueSlotId) -> Msg {
        self.surface.delegate_operation_with_viewport_len(
            MediaListOperation::Select(target),
            self.viewport_len(),
        );
        Msg::Shell(Box::new(ShellRequest::QueueRowActivate {
            slot_id: self.surface.selected_target().copied(),
        }))
    }

    /// The press a queue target takes: the row's selection, the hover Play
    /// control's activation, a header control's request, or the open row
    /// menu's entry. The playlist pill's press opens the TUI's playlists
    /// overlay, which the first slice does not present, so it resolves to
    /// nothing here — the same documented absence the GUI dispatch records for
    /// the surfaces it has not ported.
    fn press(&mut self, target: &RegionTarget, selection: ClickSelection) -> Option<Msg> {
        match target {
            RegionTarget::Queue(QueueTargetId::Slot(raw)) => {
                Some(self.select_row(QueueSlotId::from_raw(*raw), selection))
            }
            // The row's hover Play control (design D6 of
            // `gui-row-hover-actions`): the press selects the row and emits
            // the double-click's activation request, so the control plays the
            // row the same way. A double-click on the control resolves to no
            // activation (the double-click takes only a row region), so it
            // never plays the row twice.
            RegionTarget::Queue(QueueTargetId::RowPlay(raw)) => {
                Some(self.activate_row(QueueSlotId::from_raw(*raw)))
            }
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
            RegionTarget::Queue(QueueTargetId::RenameQueue) => {
                Some(Msg::Playback(PlaybackRequest::RenameQueue))
            }
            RegionTarget::Queue(QueueTargetId::CloseQueue) => {
                Some(Msg::Playback(PlaybackRequest::CloseQueue))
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
            // The footer's playlist pill is informational in the GUI (its
            // layout report carries no `playlistPill` region — the GUI
            // presents no playlists surface, so no press resolves here).
            // The TUI's pill opens the Playlists overlay.
            RegionTarget::Queue(QueueTargetId::PlaylistPill)
            | RegionTarget::QueuePlayback(_)
            | RegionTarget::StatusBar(_)
            // A confirm button and a daemon-lost dialog's button resolve in
            // the core's own route_pointer arm, never through a surface
            // leaf.
            | RegionTarget::Confirm(_)
            | RegionTarget::DaemonLost(_)
            | RegionTarget::Attach(_) => None,
        }
    }

    /// The activation a queue target takes: the TUI's double click re-selects
    /// the row (the first press already did) and lets the dispatched activation
    /// play it. Only the row's own region plays.
    fn activate(&mut self, target: &RegionTarget) -> Option<Msg> {
        let RegionTarget::Queue(QueueTargetId::Slot(raw)) = target else {
            return None;
        };
        Some(self.activate_row(QueueSlotId::from_raw(*raw)))
    }

    /// The row menu a right press on a queue target opens. Legacy parity with
    /// the TUI: a right-click on blank queue space opens no menu, so only a
    /// row's target produces one. A right press on the row's hover Play
    /// control is a right press on its row, so the control opens the same menu
    /// as the rest of the row (design D6 of `gui-row-hover-actions`). The
    /// context menu is a surface the first slice does not present, so the
    /// dispatched request stays undelivered (the GUI dispatch's documented
    /// no-op).
    fn menu(&mut self, target: &RegionTarget) -> Option<Msg> {
        let slot = row_hover_target(target)?;
        let outcome = self.surface.delegate_operation_with_viewport_len(
            MediaListOperation::Context(slot),
            self.viewport_len(),
        );
        let targets = match outcome.external_intent {
            Some(RowIntent::Context(target)) => vec![target],
            Some(RowIntent::ContextSelection(targets)) => targets,
            _ => vec![slot],
        };
        Some(Msg::Shell(Box::new(ShellRequest::RowContextMenu(
            ContextMenuTargets::Queue(targets),
        ))))
    }

    /// The wheel's viewport move over a painted row: the TUI's claim covers its
    /// whole painted list rect, and the GUI's reported regions stand in for it
    /// row by row.
    fn scroll(&mut self, target: &RegionTarget, delta: i64) -> Option<Msg> {
        row_region_target(target)?;
        self.surface.delegate_operation_with_viewport_len(
            MediaListOperation::Scroll(delta),
            self.viewport_len(),
        );
        // The mutation stands on the Surface state; the next batch carries it.
        None
    }

    fn drag(&mut self, to: Position) -> Option<Msg> {
        // Motion only previews the drop: the row drag's request is the
        // release's, and a motion the drag does not own (the press anchor
        // landed off the rows) changes nothing.
        self.surface.row_drag()?;
        let Some((region, anchor)) = self.row_region_at(to) else {
            // Off the rows: the drag keeps its last preview.
            return None;
        };
        let side = if to.y < region.y + region.height / 2.0 {
            QueueRowInsertionSide::Before
        } else {
            QueueRowInsertionSide::After
        };
        self.surface.preview_row_drag_drop(anchor, side);
        None
    }

    /// End the drag: one move request when the drop changes the slot's place,
    /// and none when the release lands it where it started or the rows no
    /// longer hold the dragged slot (a content refresh can drop it).
    fn finish_drag(&mut self) -> Option<Msg> {
        let drag = self.surface.take_row_drag()?;
        if drag.drop_index == drag.from_index {
            return None;
        }
        self.surface.item_index_of(drag.slot_id)?;
        Some(Msg::Queue(QueueRequest::MoveToIndex {
            link: self.surface.link(),
            slot_id: drag.slot_id,
            to_index: drag.drop_index,
        }))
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

    fn pointer(&mut self, gesture: PointerGesture<Position>) -> Option<Msg> {
        match gesture {
            // The point path resolves the gesture's point to the target it
            // lands on and runs the per-target handling the act path reaches
            // (design D8). A point in no queue region resolves to nothing.
            PointerGesture::Click { at, selection } => {
                let target = self.regions.resolve(at)?;
                self.press(target, selection)
            }
            PointerGesture::DoubleClick(at) => {
                let target = self.regions.resolve(at)?;
                self.activate(target)
            }
            PointerGesture::RightClick(at) => {
                let target = self.regions.resolve(at)?;
                self.menu(target)
            }
            PointerGesture::Scroll { at, delta } => {
                let target = self.regions.resolve(at)?;
                self.scroll(target, delta)
            }
            // A drag's insertion side reads the painted row's height at the
            // pointer's place, which an act carries none of: the row drag
            // stays on the point path.
            PointerGesture::Drag { to, .. } => self.drag(to),
            // The release finalizes the row drag: one move request, or none.
            PointerGesture::DragEnd => self.finish_drag(),
        }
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
/// reported regions, the transport availability, and the choice lists the
/// last window paint.
///
/// The arms mirror the TUI Queue playback panel's pointer path: the transport
/// glyphs act on a left press — the second press of a double-click pair
/// included, so a double-click on a glyph toggles twice and nets out — and
/// the seekbar seeks on a press (the `gui-client` spec's single-press seek)
/// and scrubs on a left-drag anchored inside its bar. The footer band's target
/// control opens the chooser the Sessions sidebar is in the TUI, a
/// chooser row selects its painted output through the same `SelectSession`
/// request, and the footer's collapse control and the folded line's expand
/// control run the `z`/`q` toggles' dispatches. The audio and subtitle chips toggle their track
/// popover through the `OpenTrackPopover` request's open path, and a
/// popover row selects the track its painted row named (row 6.5's review of
/// row 6.4: the index addresses the list the window painted).
/// The visual slot's chrome menu is a surface the
/// first slice does not present, so a right-click resolves to nothing here.
pub(crate) struct PlaybackLeaf<'a> {
    surface: &'a mut QueuePlaybackSurface,
    regions: &'a HitMap<RegionTarget>,
    availability: TransportAvailability,
    /// The choice lists the window last painted: a chooser or popover
    /// row's index resolves against what the window shows, not a fresh
    /// projection that may have shifted under it.
    painted: &'a PaintedChoices,
}

impl<'a> PlaybackLeaf<'a> {
    pub(crate) fn new(
        surface: &'a mut QueuePlaybackSurface,
        regions: &'a HitMap<RegionTarget>,
        availability: TransportAvailability,
        painted: &'a PaintedChoices,
    ) -> Self {
        Self {
            surface,
            regions,
            availability,
            painted,
        }
    }

    /// The act the window reports for one painted target (design D8): the
    /// per-target handling below, keyed by the target the component painted
    /// instead of a resolved point. A seek carries the fraction the window's
    /// scrubber derived from its bar, and a right press opens the player menu
    /// as the point path's right-click arm does; the wheel scrolls nothing on
    /// the transport band.
    pub(crate) fn act(&mut self, target: RegionTarget, gesture: GuiPointerGesture) -> Option<Msg> {
        match gesture {
            GuiPointerGesture::Press | GuiPointerGesture::DoubleClick => self.press(&target, None),
            // The act carries the fraction as an `f32`; the Surface state's
            // seek takes an `f64`, and the widening is exact.
            GuiPointerGesture::Seek(fraction) => self.press(&target, Some(f64::from(fraction))),
            // A right press anywhere on the transport band opens the player
            // menu at the pointer (gui-player-overlay-menu). The act carries no
            // point: the window keeps the press point in its menu anchor
            // (`MenuAnchor`) and paints the card there, so the request's
            // coordinates are the zero point.
            GuiPointerGesture::Context => Some(Msg::Playback(PlaybackRequest::OpenPlayerMenu {
                x: 0.0,
                y: 0.0,
            })),
            GuiPointerGesture::Wheel(_) => None,
        }
    }

    /// The seekbar's painted region holding `at`, the core thread's hover
    /// resolution's shared rule.
    fn seekbar_at(&self, at: Position) -> Option<HitRegion> {
        seekbar_region(self.regions, at)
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
            // The seekbar seeks to the fraction the press or the seek names: a
            // press that resolved to the bar carries the fraction its column
            // spans, and a target that is no bar carries none.
            RegionTarget::QueuePlayback(QueuePlaybackTargetId::Seekbar) => {
                seek.map(|fraction| Msg::Playback(PlaybackRequest::SeekTo(fraction)))
            }
            _ => None,
        }
    }

    /// The seek a press on the bar seeks to: the press column's fraction
    /// of the painted bar span.
    fn seek_fraction(&self, at: Position) -> Option<f64> {
        let bar = self.seekbar_at(at)?;
        self.surface.seek_target(bar, at.x)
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

    fn pointer(&mut self, gesture: PointerGesture<Position>) -> Option<Msg> {
        match gesture {
            // A press seeks or activates what it lands on: the point resolves
            // to the target, the seekbar seeks to the pressed column's
            // fraction (the `gui-client` spec), and the transport and
            // playback-panel targets act through the act path's per-target
            // handling. The second press of a pair resolves through the same
            // arms, so a double-click on the bar seeks twice to the same
            // position — the kept double-click behaviour.
            PointerGesture::Click { at, .. } | PointerGesture::DoubleClick(at) => {
                let target = self.regions.resolve(at)?;
                self.press(target, self.seek_fraction(at))
            }
            // A right-click anywhere on the panel opens the player menu at
            // the pointer (gui-player-overlay-menu): the menu's auto-hide
            // entry replaces the checkbox the bottom overlay's second row
            // painted. The wheel scrolls nothing on the transport band; and
            // the scrub's grab re-derives from the anchor every motion, so
            // the drag's end carries no state to clear.
            PointerGesture::RightClick(at) => {
                // The anchor is the pointer's CSS pixels, and the window
                // paints the card at them, as the Library's right-click menu
                // anchors at its event's client coordinates.
                Some(Msg::Playback(PlaybackRequest::OpenPlayerMenu {
                    x: at.x,
                    y: at.y,
                }))
            }
            PointerGesture::Scroll { .. } | PointerGesture::DragEnd => None,
            PointerGesture::Drag { from, to } => {
                // The scrub's bar must hold both the anchor and the pointer:
                // a drag that merely crossed the bar is not a scrub of it.
                let bar = self.seekbar_at(to)?;
                self.surface
                    .admit_scrub(bar, from, to, std::time::Instant::now())
                    .map(|fraction| Msg::Playback(PlaybackRequest::SeekTo(fraction)))
            }
        }
    }

    fn move_selected_row(&mut self, _direction: QueueMove) -> Option<Msg> {
        // The transport band paints no queue rows, so it holds no selection
        // for the GUI-only row move to address.
        None
    }
}

/// The Status bar's leaf over the reported pill regions.
///
/// The volume pill takes the uniform wheel step as one shared
/// [`VOLUME_STEP`] per notch (the TUI's wheel mapping), and the mute pill
/// toggles mute on a press. The visual-mode indicator's clear action is a
/// shell-level projection the GUI sections do not carry — the status
/// projection names the armed pill and the toast only — so no region can
/// report it until a later slice carries the fact.
pub(crate) struct StatusBarLeaf<'a> {
    regions: &'a HitMap<RegionTarget>,
}

impl<'a> StatusBarLeaf<'a> {
    pub(crate) fn new(regions: &'a HitMap<RegionTarget>) -> Self {
        Self { regions }
    }

    /// The act the window reports for one painted pill (design D8): the volume
    /// pill takes the wheel, the mute pill takes a press, and every other
    /// gesture and target resolves to nothing, exactly as the point path's
    /// arms do.
    pub(crate) fn act(target: RegionTarget, gesture: GuiPointerGesture) -> Option<Msg> {
        match gesture {
            GuiPointerGesture::Wheel(delta) => Self::scroll(&target, wheel_step(delta)),
            GuiPointerGesture::Press => Self::press(&target),
            GuiPointerGesture::DoubleClick
            | GuiPointerGesture::Context
            | GuiPointerGesture::Seek(_) => None,
        }
    }

    /// The volume step a wheel over the volume pill takes: scroll up raises the
    /// volume, scroll down lowers it, one shared step per notch. A zero amount
    /// moves nothing.
    fn scroll(target: &RegionTarget, delta: i64) -> Option<Msg> {
        if !matches!(
            target,
            RegionTarget::StatusBar(StatusBarTargetId::VolumePill)
        ) || delta == 0
        {
            return None;
        }
        let step = if delta < 0 { VOLUME_STEP } else { -VOLUME_STEP };
        Some(Msg::Playback(PlaybackRequest::VolumeDelta(step)))
    }

    /// The mute pill's press: the same `ToggleMute` the `m` key dispatches. The
    /// visual-mode indicator's clear action is a shell-level projection the GUI
    /// sections do not carry, so no other pill acts.
    fn press(target: &RegionTarget) -> Option<Msg> {
        matches!(target, RegionTarget::StatusBar(StatusBarTargetId::MutePill))
            .then_some(Msg::Playback(PlaybackRequest::ToggleMute))
    }
}

impl GuiSurfaceLeaf for StatusBarLeaf<'_> {
    fn id(&self) -> ComponentId {
        ComponentId::StatusBarPanel
    }

    fn visual_selection_active(&self) -> bool {
        false
    }

    fn key(&mut self, _key: KeyEvent) -> LeafKeyResult {
        LeafKeyResult::Unhandled
    }

    fn pointer(&mut self, gesture: PointerGesture<Position>) -> Option<Msg> {
        // The point resolves to the pill it lands on, and the pill's own
        // handling runs as the act path runs it (design D8). A point in no
        // pill region resolves to nothing.
        match gesture {
            PointerGesture::Scroll { at, delta } => {
                let target = self.regions.resolve(at)?;
                Self::scroll(target, delta)
            }
            PointerGesture::Click { at, .. } => {
                let target = self.regions.resolve(at)?;
                Self::press(target)
            }
            _ => None,
        }
    }

    fn move_selected_row(&mut self, _direction: QueueMove) -> Option<Msg> {
        // The Status bar paints no queue rows, so it holds no selection for
        // the GUI-only row move to address.
        None
    }
}

#[cfg(test)]
mod tests;
