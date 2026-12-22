//! The layout report that the window sends after each paint that moved a
//! region (design D4). It carries the whole visible rows of each list.
//!
//! The target ids mirror the surface hit target enums variant for variant:
//! `QueueTargetId` names `QueueHitTarget` and `QueuePlaybackTargetId` names
//! `QueuePlaybackHitTarget`.

/// One layout report (design D4). The window sends it after each paint that
/// moved a region.
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutReport {
    /// The whole visible rows of each list that the window painted.
    pub lists: Vec<ListRows>,
    /// The panel container's painted size in logical pixels (design D10):
    /// the measured size the window picks the panel state from.
    /// The core stores it so the capacity the same report carries stays
    /// matched to the layout the window painted; the panel-state decision
    /// itself stays in the window. A window that omits it reads as the zero
    /// size.
    pub container_size: LayoutSize,
}

/// A size in logical pixels, as the window measures the panel container.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct LayoutSize {
    /// The painted width in logical pixels.
    pub width: f32,
    /// The painted height in logical pixels.
    pub height: f32,
}

/// The whole visible rows of one list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ListRows {
    /// The list that the row count applies to.
    pub list: ListId,
    /// The rows that the list's viewport fully shows.
    pub whole_rows: usize,
}

/// The lists that report whole visible rows. Only the Queue reports a count
/// today (`QueueFrameReport::capacity`); a list that reports one adds a variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListId {
    Queue,
}

/// The semantic target of one painted control: the surface that owns it and
/// the target id a press there resolves to. On the wire it is
/// `{ "surface": ..., "id": ... }`. A Speaker device row names the sink it
/// painted, so the value is owned rather than `Copy`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegionTarget {
    /// A Queue region.
    Queue(QueueTargetId),
    /// A Queue playback region.
    QueuePlayback(QueuePlaybackTargetId),
    /// A Speaker control region: the Queue header bar's icon and the open
    /// dropdown's rows (design D8 of `local-audio-output`).
    Speaker(SpeakerTargetId),
    /// The confirm overlay's button: the press answers the modal through the
    /// same execution the button's key hint applies.
    Confirm(ConfirmTargetId),
    /// The daemon-lost dialog's button: the press answers the dialog through
    /// the same execution the button's key hint applies.
    DaemonLost(DaemonLostTargetId),
}

impl RegionTarget {
    /// Whether a press on this region lands on an open overlay's own target
    /// (add-tauri-gui-client row 6.5): the overlay's rows, or a control that
    /// swaps or closes it. Every other region is "outside", and a press
    /// there dismisses the open overlay instead of reaching the surface
    /// beneath.
    #[must_use]
    pub(crate) fn owns_gui_overlay(&self) -> bool {
        match self {
            // A chooser, popover, or row-menu row; the chips and the
            // playback-target control whose presses toggle
            // their overlay (a sibling chip's press swaps the open popover).
            Self::QueuePlayback(
                QueuePlaybackTargetId::TargetChoice(_)
                | QueuePlaybackTargetId::RefreshTargets
                | QueuePlaybackTargetId::TrackPopoverChoice(_)
                | QueuePlaybackTargetId::AudioChip
                | QueuePlaybackTargetId::SubtitleChip
                | QueuePlaybackTargetId::PlayerMenuEntry
                | QueuePlaybackTargetId::PlaybackTarget,
            )
            | Self::Queue(
                QueueTargetId::RowMenuEntry(_)
                | QueueTargetId::QueueChooser
                | QueueTargetId::QueueChooserEntry(_)
                | QueueTargetId::QueueChooserEntryRename(_)
                | QueueTargetId::QueueChooserEntryClose(_)
                | QueueTargetId::QueueChooserPeer,
            )
            | Self::Confirm(_)
            | Self::DaemonLost(_)
            // The Speaker control and its rows (design D8 of
            // `local-audio-output`): the icon toggles the dropdown, so a
            // second press closes it, and a row's press acts inside the open
            // dropdown instead of dismissing it first. Its device rows carry
            // the sink's stable `node.name`, never a position.
            | Self::Speaker(_) => true,
            // A row's own region, its hover Play control, the footer's
            // playlist pill, and the header's controls open nothing: a press
            // there reaches the surface, or dismisses the open overlay. The
            // queue variants are listed one by one, so a new target is a
            // compile error here rather than a silent pass-through.
            Self::Queue(
                QueueTargetId::Slot(_)
                | QueueTargetId::RowPlay(_)
                | QueueTargetId::PlaylistPill
                | QueueTargetId::Filter
                | QueueTargetId::NewQueue
                | QueueTargetId::ToggleVideoInWindow,
            )
            | Self::QueuePlayback(_) => false,
        }
    }
}

/// A Speaker control target (design D8 of `local-audio-output`): the Queue
/// header bar's icon, or one row of its open dropdown. A device row names the
/// sink it painted by its stable `node.name`, so a sink that left the list
/// between the paint and the press applies nothing instead of the row its
/// position now holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpeakerTargetId {
    /// The Queue header bar's icon: a press opens the dropdown, and a second
    /// press or Esc closes it.
    Control,
    /// The volume row's slider: a slide carries the absolute volume the
    /// pointer names on the row's range.
    Volume,
    /// The mute row: a press toggles the shown Player owner's mute.
    Mute,
    /// The "System default" row: a press removes mbv's device choice.
    SystemDefault,
    /// A live sink of this machine, by its stable `node.name`.
    Device(String),
}

/// The confirm overlay's button targets: one per painted button, by its
/// index in the overlay's `buttons`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfirmTargetId {
    Button(usize),
}
/// The daemon-lost dialog's button targets: one per painted recovery choice,
/// by its index in the overlay's `buttons`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DaemonLostTargetId {
    Button(usize),
}

/// The Queue target ids, mirroring `QueueHitTarget` variant for variant, plus
/// the canvas queue's own row chrome (add-tauri-gui-client row 6.5), which the
/// TUI paints no counterpart of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueueTargetId {
    /// A queue row for one stable slot. The number is `QueueSlotId::raw`.
    Slot(u64),
    /// A queue row's hover Play control (gui-row-hover-actions design D6): a
    /// press plays the row, as a double-click on the row does. The number is
    /// the row's `QueueSlotId::raw`. The control paints only while the row is
    /// hovered, so a press reaches this target only then.
    RowPlay(u64),
    /// The playlist pill in the queue footer.
    PlaylistPill,
    /// One entry of the open row menu: the entry's index in the section's
    /// overlay `entries` list. A press executes the entry.
    RowMenuEntry(usize),
    /// The queue header's filter control: a press runs the `/` chord's text
    /// entry (add-tauri-gui-client row 6.5).
    Filter,
    /// The queue header's Queue chooser button (gui-named-queues design D9): a
    /// press toggles the Queue chooser dropdown open or closed, as the GUI-only
    /// `t` chord does. The button paints only while the chooser lists two or
    /// more entries.
    QueueChooser,
    /// The queue header's new-queue control (gui-named-queues design D9): a
    /// press asks the local Owner for a new Named queue, as `Ctrl+T` does.
    NewQueue,
    /// The queue header's video-in-window control (design D5 of
    /// `toggle-video-in-window`): a press toggles `[mpv] video_in_window` and
    /// states the route on the local Owner. The control paints only while the
    /// toggle has a route to act on, and it has no chord.
    ToggleVideoInWindow,
    /// One entry of the open Queue chooser that is a local Named queue
    /// (gui-named-queues task 8.3): the number is `NamedQueueId::raw`. A press
    /// shows that queue, as the chooser's Enter does, and starts, stops, and
    /// moves no playback.
    QueueChooserEntry(u64),
    /// The open Queue chooser's peer entry (gui-named-queues task 8.3): a press
    /// shows the connected peer Player owner's queue, as the chooser's Enter
    /// does. The entry carries no queue id of its own, so it needs its own
    /// target.
    QueueChooserPeer,
    /// One local Queue chooser entry's rename control: the number is
    /// `NamedQueueId::raw`. A press opens that queue's name for edit, and shows
    /// no queue — the control stops the press, so the row's own target never
    /// runs.
    QueueChooserEntryRename(u64),
    /// One local Queue chooser entry's close control: the number is
    /// `NamedQueueId::raw`. A press closes that queue through the same path the
    /// close chord reaches, and shows no queue. A control the row disables — the
    /// only local queue has no close — reports no region, so a press never
    /// reaches this target.
    QueueChooserEntryClose(u64),
}

/// The Queue playback target ids, mirroring `QueuePlaybackHitTarget`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueuePlaybackTargetId {
    /// The play/pause glyph.
    PlayPause,
    /// The stop glyph.
    Stop,
    /// The previous glyph.
    Previous,
    /// The next glyph.
    Next,
    /// The seekbar.
    Seekbar,
    /// The playback-target control in the Queue footer band.
    PlaybackTarget,
    /// The visual slot's image rectangle.
    VisualSlot,
    /// The player menu's auto-hide entry: a press runs the entry through the
    /// same execution the menu's Enter applies, and the menu closes with it
    /// (gui-player-overlay-menu).
    PlayerMenuEntry,
    /// The back-10 s control: the `seek_back` chord's pointer target
    /// (add-tauri-gui-client row 6.4).
    SeekBack,
    /// The forward-30 s control: the `seek_forward` chord's pointer target.
    SeekForward,
    /// The Queue footer's collapse control: the `z` toggle's pointer target.
    Collapse,
    /// The folded queue line's expand control: the `q` toggle's pointer
    /// target.
    QueueFold,
    /// One row of the open playback-target chooser: the choice's index in
    /// the `targetChoices` list.
    TargetChoice(usize),
    /// The open playback-target chooser's Refresh row, below the choices: a
    /// press starts the same session and cast discovery the TUI's F3 refresh
    /// starts, and the chooser stays open.
    RefreshTargets,
    /// The audio chip: a press toggles its track popover.
    AudioChip,
    /// The subtitle chip: a press toggles its track popover. The video
    /// chip is label-only (design D4a's ruling) and reports no target.
    SubtitleChip,
    /// One row of the open track popover: the choice's index in the
    /// popover's `choices` list.
    TrackPopoverChoice(usize),
}
