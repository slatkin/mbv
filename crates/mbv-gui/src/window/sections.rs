//! The window's section stores (D6 of `replace-tauri-with-blitz`): the port
//! of `lib/bridge/sections.ts`. One signal for each window section, fed by
//! the one section batch the core thread sends per tick. [`Sections::apply_batch`]
//! writes a section's signal only when the batch's revision differs from the
//! one the window holds, so a `sync` re-send of a section the window already
//! holds writes nothing, and every write of one batch happens in one task
//! poll, so Dioxus renders the batch once and no frame shows half a batch
//! (ADR 0038).
//!
//! The stores hold no interaction state — the core thread owns that — so a
//! window start calls `CoreLink::sync` and repaints from the full batch the
//! core answers with (D4). Components read their sections from the
//! [`Sections`] context value; a signal write notifies only that signal's
//! readers, so a `queue` batch re-renders only the queue.

use dioxus_native::prelude::*;

use mbv_client_core::AudioOutputAvailability;
use mbv_client_core::{AttachedTargetKind, NowPlayingMediaKind};

use crate::bridge::frame::GuiPanelToggles;
use crate::bridge::frame::chrome::{GuiFooterPill, GuiQueueFooter, GuiStatusBar, GuiToasts};
use crate::bridge::frame::library::{GuiLibraryRowMenuFrame, GuiLibrarySection};
use crate::bridge::frame::list::GuiListFrame;
use crate::bridge::frame::marks::GuiMarksFrame;
use crate::bridge::frame::overlay::GuiOverlayFrame;
use crate::bridge::frame::playback::{
    GuiPlayerControls, GuiQueuePlayback, GuiTransportAvailability,
};
use crate::bridge::frame::queue::{GuiQueue, GuiQueueHeaderFacts, GuiQueueSummary};
use crate::bridge::frame::reader::GuiReaderFrame;
use crate::bridge::frame::settings::GuiSettingsFrame;
use crate::bridge::frame::snapcast::GuiSnapcastFrame;
use crate::bridge::frame::speaker::GuiSpeakerControl;
use crate::bridge::frame::theme::{GuiRole, GuiTheme};
use crate::bridge::sections::{GuiSection, GuiSectionBatch};
use mbv_config::PanelConfig;

mod shared;

pub use shared::SectionRef;
use shared::shared_option;

/// The window's section stores (D6): one signal per section, the
/// context-provided port of the store module. Create once in the root's
/// `use_hook` and provide as context; the signals need the root's scope.
#[derive(Clone)]
pub struct Sections {
    /// The role-to-colour map of the last carried theme section, `None`
    /// before the first batch. The colours the window paints live in the CSS
    /// custom properties the theme element (`window/theme.rs`) writes.
    pub theme: Signal<Option<GuiTheme>>,
    /// The Queue rows inside the viewport, with the cursor, marks, and the
    /// active slot, as the one handle every reader clones.
    pub queue: Signal<SectionRef<GuiQueue>>,
    /// The queue summary: the remaining count, the finish clock, the right
    /// column's mode, and the filter.
    pub summary: Signal<GuiQueueSummary>,
    /// The panel toggles the window picks the layout with, and the
    /// UI-reset counter that resets its interaction stores.
    pub panel: Signal<GuiPanelToggles>,
    /// The open menu or popover, `None` while none is open.
    pub overlay: Signal<Option<GuiOverlayFrame>>,
    /// The transport band's facts, without the playhead facts (D6: they ride
    /// the `playhead` anchor, `window/playhead.rs`).
    pub playback: Signal<GuiQueuePlayback>,
    /// The Queue footer's status pills.
    pub footer: Signal<GuiQueueFooter>,
    /// The Status bar projection.
    pub status: Signal<GuiStatusBar>,
    /// The Speaker control's own facts (`local-audio-output` design D8): what
    /// its dropdown's device part can do here, and where the audio plays
    /// otherwise. The Queue header bar's control reads them for its tooltip
    /// while the dropdown is closed.
    pub speaker: Signal<GuiSpeakerControl>,
    /// The live toasts the toast stack paints as floating cards, oldest
    /// first (design D6 of `gui-floating-toasts`).
    pub toasts: Signal<GuiToasts>,
    /// The Library section: the shown list and Hero, and the destination tabs,
    /// `None` while no destination presents one, as the one handle every
    /// reader clones.
    pub library: Signal<Option<SectionRef<GuiLibrarySection>>>,
    /// The right-click item menu the window last opened, `None` while none
    /// is open.
    pub row_menu: Signal<Option<GuiLibraryRowMenuFrame>>,
    /// The Search results' list frame, `None` while the field is closed, as the
    /// one handle every reader clones.
    pub search: Signal<Option<SectionRef<GuiListFrame>>>,
    /// The Settings screen, `None` while the screen is closed, as the one
    /// handle every reader clones.
    pub settings: Signal<Option<SectionRef<GuiSettingsFrame>>>,
    /// The Playlists screen's list frame, `None` while the screen is closed,
    /// as the one handle every reader clones.
    pub playlists: Signal<Option<SectionRef<GuiListFrame>>>,
    /// The Snapcast rows' frame: the Settings screen's Snapcast section and
    /// the top bar's Connect-to-Snapserver toggle read it, as the one handle
    /// every reader clones.
    pub snapcast: Signal<SectionRef<GuiSnapcastFrame>>,
    /// The reader's own section (change `add-opds-ebook-reader`, design D4):
    /// the book the reader has open and the `[reader]` settings it paints
    /// with, `None` while the window has opened no book.
    pub reader: Signal<Option<SectionRef<GuiReaderFrame>>>,
    /// Every GUI list's marks but the Queue's: the rows a Ctrl or Shift press
    /// and a drag box picked. A list viewport reads it to paint the marked
    /// fill; the Queue carries its own marks inside its own frame.
    pub marks: Signal<GuiMarksFrame>,
    /// Whether a section batch has arrived: the window paints its main
    /// content while this holds and nothing before that (design D4 of
    /// `gui-attach-before-window`).
    pub connected: Signal<bool>,
    /// The revision of each section the window last wrote (D6): a batch
    /// section at a revision the window holds writes nothing. Not
    /// presentation state — no component reads it.
    held: Signal<Held>,
}

impl std::fmt::Debug for Sections {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Sections")
            .field("connected", &self.connected.peek().clone())
            .finish_non_exhaustive()
    }
}

/// The revision of each section the window last wrote (D6): a batch section
/// at a revision the window holds writes nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Held {
    theme: Option<u64>,
    queue: Option<u64>,
    summary: Option<u64>,
    panel: Option<u64>,
    overlay: Option<u64>,
    playback: Option<u64>,
    footer: Option<u64>,
    status: Option<u64>,
    speaker: Option<u64>,
    toasts: Option<u64>,
    library: Option<u64>,
    row_menu: Option<u64>,
    search: Option<u64>,
    settings: Option<u64>,
    playlists: Option<u64>,
    snapcast: Option<u64>,
    reader: Option<u64>,
    marks: Option<u64>,
}

impl Default for Sections {
    fn default() -> Self {
        Self::new()
    }
}

impl Sections {
    /// The fresh-window stores (D6): the value each section signal holds
    /// before the first batch arrives. The window paints no main content
    /// before that batch, so these are the bare values a start paints from,
    /// not painted state. Call from a component (the signals need its
    /// scope) — [`Sections::default`] is the same constructor under the
    /// clippy-mandated name.
    #[must_use]
    pub fn new() -> Self {
        Self::seeded(fresh_panel())
    }

    /// The fresh-window stores with the startup `[panel]` config already in the
    /// panel section (design D6 of `add-gui-pin-window`), so a reader before the
    /// first batch sees the user's layout, not the default. The first batch that
    /// carries a panel section still replaces it by revision.
    #[must_use]
    pub fn with_panel_config(config: PanelConfig) -> Self {
        Self::seeded(GuiPanelToggles {
            config,
            ..fresh_panel()
        })
    }

    /// The fresh-window stores over `panel` as the panel section's value.
    fn seeded(panel: GuiPanelToggles) -> Self {
        Self {
            theme: Signal::new(None),
            queue: Signal::new(SectionRef::new(fresh_queue())),
            summary: Signal::new(fresh_summary()),
            panel: Signal::new(panel),
            overlay: Signal::new(None),
            playback: Signal::new(fresh_playback()),
            footer: Signal::new(fresh_footer()),
            status: Signal::new(fresh_status()),
            speaker: Signal::new(fresh_speaker()),
            toasts: Signal::new(fresh_toasts()),
            library: Signal::new(None),
            row_menu: Signal::new(None),
            search: Signal::new(None),
            settings: Signal::new(None),
            playlists: Signal::new(None),
            snapcast: Signal::new(SectionRef::new(fresh_snapcast())),
            reader: Signal::new(None),
            marks: Signal::new(GuiMarksFrame::default()),
            connected: Signal::new(false),
            held: Signal::new(Held::default()),
        }
    }

    /// Write a batch into the section signals (D6): each present section
    /// whose revision the window does not hold replaces its signal's value.
    /// Sections the batch leaves out leave their signals as they are. Every
    /// write of one batch happens here, in the caller's one task poll, so
    /// Dioxus renders the batch once.
    ///
    /// The batch is destructured with every field named and no `..` (D8), so a
    /// batch field this write does not apply fails the build. The playhead
    /// anchor is the one field this write stores nothing for: the window's
    /// caller stamps it, and the binding stays named here so a new batch field
    /// still fails the build.
    ///
    /// `connected` is written only on its false-to-true flip (D15): an equal
    /// write marks the root as a subscriber, so a batch the root does not read
    /// would re-render it.
    pub fn apply_batch(&mut self, batch: &GuiSectionBatch) {
        let GuiSectionBatch {
            theme,
            queue,
            summary,
            panel,
            overlay,
            playback,
            footer,
            status,
            speaker,
            toasts,
            library,
            row_menu,
            search,
            settings,
            playlists,
            snapcast,
            reader,
            marks,
            playhead: _playhead,
        } = batch;
        if !*self.connected.peek() {
            self.connected.set(true);
        }
        let mut held = self.held.write();
        write(theme.as_ref(), &mut held.theme, self.theme);
        write_shared(queue.as_ref(), &mut held.queue, self.queue, SectionRef::new);
        write(summary.as_ref(), &mut held.summary, self.summary);
        write(panel.as_ref(), &mut held.panel, self.panel);
        write(overlay.as_ref(), &mut held.overlay, self.overlay);
        write(playback.as_ref(), &mut held.playback, self.playback);
        write(footer.as_ref(), &mut held.footer, self.footer);
        write(status.as_ref(), &mut held.status, self.status);
        write(speaker.as_ref(), &mut held.speaker, self.speaker);
        write(toasts.as_ref(), &mut held.toasts, self.toasts);
        write_shared(
            library.as_ref(),
            &mut held.library,
            self.library,
            shared_option,
        );
        write(row_menu.as_ref(), &mut held.row_menu, self.row_menu);
        write_shared(
            search.as_ref(),
            &mut held.search,
            self.search,
            shared_option,
        );
        write_shared(
            settings.as_ref(),
            &mut held.settings,
            self.settings,
            shared_option,
        );
        write_shared(
            playlists.as_ref(),
            &mut held.playlists,
            self.playlists,
            shared_option,
        );
        write_shared(
            snapcast.as_ref(),
            &mut held.snapcast,
            self.snapcast,
            SectionRef::new,
        );
        write_shared(
            reader.as_ref(),
            &mut held.reader,
            self.reader,
            shared_option,
        );
        write(marks.as_ref(), &mut held.marks, self.marks);
    }
}

/// Write one carried section when its revision is new (D6): a section at the
/// revision the window holds is ignored, and a section at any other revision
/// — lower or higher — is written.
fn write<T: Clone + 'static, S: From<T> + 'static>(
    carried: Option<&GuiSection<T>>,
    held: &mut Option<u64>,
    signal: Signal<S>,
) {
    write_shared(carried, held, signal, S::from);
}

/// Write one carried section as one shared handle (`share-gui-sections-by-rc`
/// design D2): the batch carries an owned value across the core channel, and
/// the window builds the one [`SectionRef`] its readers clone here, inside the
/// write, so a section update copies its content once however many readers it
/// has.
fn write_shared<T: Clone + 'static, S: 'static>(
    carried: Option<&GuiSection<T>>,
    held: &mut Option<u64>,
    mut signal: Signal<S>,
    share: impl FnOnce(T) -> S,
) {
    let Some(section) = carried else {
        return;
    };
    if *held == Some(section.revision) {
        return;
    }
    *held = Some(section.revision);
    signal.set(share(section.value.clone()));
}

/// The fresh queue: an empty viewport.
fn fresh_queue() -> GuiQueue {
    GuiQueue {
        rows: Vec::new(),
        empty: true,
        cursor: None,
        marks: Vec::new(),
        active: None,
    }
}

/// The fresh summary: nothing played, no filter, no chooser entry, and the
/// queue's total unknown.
fn fresh_summary() -> GuiQueueSummary {
    GuiQueueSummary {
        remaining: 0,
        next_title: None,
        tail_secs: None,
        filter: String::new(),
        filter_active: false,
        total_secs: 0,
        total_partial: false,
        marked_secs: None,
        marked_partial: false,
        video_in_window: None,
        header: GuiQueueHeaderFacts {
            shown_name: String::new(),
            shown_len: 0,
        },
    }
}

/// The fresh panel toggles: expanded and unfolded, zero epochs, and the default
/// `[panel]` config.
fn fresh_panel() -> GuiPanelToggles {
    GuiPanelToggles {
        collapsed: false,
        queue_folded: false,
        ui_reset_epoch: 0,
        user_play_epoch: 0,
        config: PanelConfig::default(),
    }
}

/// The fresh transport band: idle, with nothing to show.
fn fresh_playback() -> GuiQueuePlayback {
    GuiQueuePlayback {
        host: String::new(),
        host_is_remote: false,
        attached_target: AttachedTargetKind::default(),
        shown: false,
        show_controls: false,
        now_playing_title: None,
        now_playing_media: NowPlayingMediaKind::default(),
        parent_line: None,
        episode_badge: None,
        availability: GuiTransportAvailability {
            stop: false,
            next: false,
            previous: false,
        },
        status_indicators: None,
        artwork: None,
        track_chips: None,
        target_choices: Vec::new(),
        controls: GuiPlayerControls::default(),
    }
}

/// The fresh footer: an empty playlist pill, no autosave, no dirty marker.
fn fresh_footer() -> GuiQueueFooter {
    GuiQueueFooter {
        playlist: GuiFooterPill {
            text: String::new(),
            role: GuiRole::TextPrimary,
            bold: false,
        },
        autosave: None,
        dirty: None,
    }
}

/// The fresh Status bar: no armed prefix.
fn fresh_status() -> GuiStatusBar {
    GuiStatusBar {
        prefix_armed: false,
    }
}

/// The fresh Speaker control: `PipeWire`'s state is unknown before the first
/// batch, so the control paints as unavailable until the core names one. No
/// device name is claimed that the core has not read, and nothing starts muted.
fn fresh_speaker() -> GuiSpeakerControl {
    GuiSpeakerControl {
        availability: AudioOutputAvailability::Unavailable,
        muted: false,
    }
}

/// The fresh toast stack: no live toast.
fn fresh_toasts() -> GuiToasts {
    GuiToasts::default()
}

/// The fresh Snapcast frame: Snapcast not set up, the toggle off, and no rows.
fn fresh_snapcast() -> GuiSnapcastFrame {
    GuiSnapcastFrame::not_configured()
}

#[cfg(test)]
mod tests;
