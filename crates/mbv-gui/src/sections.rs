//! The section ledger (design D2 of `gui-change-driven-sections`): the Client
//! core's state for what the window holds. For each section it keeps the last
//! built value, the revision that value carries, and whether the window holds
//! that revision.
//!
//! [`SectionLedger::collect`] builds the compared sections on every collect and
//! compares them with their last built value. It builds the gated sections only
//! when a mark names them (design D3), and it sends a section only when the
//! window does not hold its revision. The result is one [`GuiSectionBatch`],
//! or `None` when the window already holds everything.
//!
//! The GUI core thread's step calls `collect` only when an event landed, a
//! non-`Art`/`Layout` input ran, a due deadline fired, or a restart or a test
//! asked for it (design D5 of `event-driven-core-mailbox`), and sends the batch
//! it returns. The ledger is the only builder of the sections.

pub(crate) mod library;
mod marks;
mod playhead;
mod playhead_compare;

pub(crate) use marks::marks_for_origin;

use std::collections::HashSet;
use std::time::{Duration, Instant};

use crate::gui_core::GuiCore;
use mbv_client_core::LocalPlaybackTarget;
use mbv_surfaces::queue::QueueSurface;

use crate::bridge::frame::GuiPanelToggles;
use crate::bridge::frame::chrome::{GuiQueueFooter, GuiStatusBar, GuiToasts};
use crate::bridge::frame::library::{GuiLibraryRowMenuFrame, GuiLibrarySection};
use crate::bridge::frame::list::{GuiListFrame, GuiListId, GuiRowKey};
use crate::bridge::frame::marks::{GuiListMarksFrame, GuiMarksFrame};
use crate::bridge::frame::overlay::GuiOverlayFrame;
use crate::bridge::frame::playback::{
    GuiPlayerControls, GuiPlayhead, GuiQueuePlayback, card_artwork_ref,
};
use crate::bridge::frame::queue::{GuiQueue, GuiQueueSummary};
use crate::bridge::frame::reader::GuiReaderFrame;
use crate::bridge::frame::settings::GuiSettingsFrame;
use crate::bridge::frame::snapcast::GuiSnapcastFrame;
use crate::bridge::frame::speaker::GuiSpeakerControl;
use crate::bridge::frame::theme::GuiTheme;
use crate::bridge::sections::{GuiSection, GuiSectionBatch};

use self::playhead_compare::PlayheadCompare;

/// One section of the window (design D1). The compared sections build at every
/// collect, so a mark on one of them changes nothing; the gated sections need a
/// mark to build.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Section {
    Theme,
    Queue,
    Summary,
    Panel,
    Overlay,
    Playback,
    Footer,
    Status,
    Speaker,
    Toasts,
    Library,
    Search,
    Settings,
    Playlists,
    Snapcast,
    /// The reader's own section (change `add-opds-ebook-reader`, design D4). A
    /// gated section (design D7 of `event-driven-core-mailbox`): each writer of
    /// its sources marks it, at its input or its origin.
    Reader,
    /// Every GUI list's marks but the Queue's. A compared section: a press
    /// moves a mark and no drain names it, so it is built at every collect.
    Marks,
}

/// The gated sections (design D2). A mark on each one rebuilds them all; the
/// ledger compares each build, so an unchanged section sends nothing.
const GATED_SECTIONS: &[Section] = &[
    Section::Theme,
    Section::Library,
    Section::Search,
    Section::Settings,
    Section::Playlists,
    Section::Snapcast,
    Section::Reader,
];

/// What one [`SectionLedger::collect`] reads: the GUI core whose read-only
/// projections the sections carry (and whose gated builds start their loads)
/// and the Queue Surface state.
#[derive(Debug)]
pub struct SectionSources<'a> {
    /// The GUI Client's core the sections read.
    pub core: &'a mut GuiCore,
    /// The Queue Surface state. The caller has already adopted the Queue
    /// projection into it for this step.
    pub queue: &'a QueueSurface,
    /// The step's clock: the playhead anchor's drift rule reads it.
    pub now: Instant,
}

/// The ledger's state for one section (design D2): the last built value, its
/// revision, and whether the window holds that revision.
#[derive(Debug)]
struct Slot<T> {
    /// The last built value; `None` until the section's first build.
    value: Option<T>,
    /// The revision `value` carries. It starts at 0 and mints 1 on the first
    /// build.
    revision: u64,
    /// Whether the window holds `revision`. `release` clears it.
    held: bool,
}

impl<T> Default for Slot<T> {
    fn default() -> Self {
        Self {
            value: None,
            revision: 0,
            held: false,
        }
    }
}

impl<T: PartialEq> Slot<T> {
    /// Adopt a fresh build. A value that differs from the last built value mints
    /// the next revision and arms the send; an equal value changes nothing.
    fn adopt(&mut self, built: T) {
        if self.value.as_ref() == Some(&built) {
            return;
        }
        // The counter wraps like the library memo's revision mint: a client
        // lives far shorter than a revision's range.
        self.revision = self.revision.wrapping_add(1);
        self.value = Some(built);
        self.held = false;
    }
}

impl<T: Clone> Slot<T> {
    /// The section to send, or `None` when the window already holds its
    /// revision or the section was never built. A sent section is held.
    fn take(&mut self) -> Option<GuiSection<T>> {
        if self.held {
            return None;
        }
        let value = self.value.clone()?;
        self.held = true;
        Some(GuiSection {
            revision: self.revision,
            value,
        })
    }
}

impl<T> Slot<T> {
    /// Forget what the window holds, so the next take sends the value again at
    /// its current revision (the `sync` path).
    fn release(&mut self) {
        self.held = false;
    }

    /// Drop the built value, so the next adopt starts over: it treats the
    /// section as never built and mints a new revision (the playhead's `sync`
    /// path, design D5).
    fn forget(&mut self) {
        self.value = None;
        self.held = false;
    }
}

/// The audit's check of one clean gated section (design D3): its fresh build
/// must equal the last built value. A difference is a source that changed with
/// no mark, so the section would stay stale in production.
fn audit_clean<T: PartialEq>(section: Section, slot: &Slot<T>, built: &T) {
    assert!(
        slot.value.as_ref() == Some(built),
        "section {section:?} changed without a mark: a drain hook or an input misses its mark"
    );
}

/// The section ledger (design D2). Each field is one section's slot. The marks
/// name the gated sections whose sources changed since the last collect.
#[derive(Debug)]
pub struct SectionLedger {
    theme: Slot<GuiTheme>,
    queue: Slot<GuiQueue>,
    summary: Slot<GuiQueueSummary>,
    panel: Slot<GuiPanelToggles>,
    overlay: Slot<Option<GuiOverlayFrame>>,
    playback: Slot<GuiQueuePlayback>,
    footer: Slot<GuiQueueFooter>,
    status: Slot<GuiStatusBar>,
    /// The Speaker control's own facts (`local-audio-output` design D8): the
    /// Queue header bar's control reads them while its dropdown is closed, so
    /// its tooltip names the device before any press.
    speaker: Slot<GuiSpeakerControl>,
    toasts: Slot<GuiToasts>,
    /// The Library section (design D6): the shown list and Hero, and the
    /// destination tabs. One gated Library pass builds it with `row_menu`.
    library: Slot<Option<GuiLibrarySection>>,
    /// The `rowMenu` section: the right-click item menu.
    row_menu: Slot<Option<GuiLibraryRowMenuFrame>>,
    /// The Search results' list frame, `None` while the field is closed.
    search: Slot<Option<GuiListFrame>>,
    settings: Slot<Option<GuiSettingsFrame>>,
    /// The Playlists screen's list frame, `None` while the screen is closed.
    playlists: Slot<Option<GuiListFrame>>,
    /// The Snapcast rows' frame. A gated section (design D7 of
    /// `event-driven-core-mailbox`): the Snapcast origin and the screen's writers
    /// mark it. It adopts after `Library`, because the Library build can close
    /// the screen.
    snapcast: Slot<GuiSnapcastFrame>,
    /// The reader's own section (design D4): the book the reader has open. A
    /// gated section (design D7 of `event-driven-core-mailbox`): the reader's
    /// commands, the Library origin, and the startup origin mark it.
    reader: Slot<Option<GuiReaderFrame>>,
    /// Every GUI list's marks but the Queue's. Compared at every collect, like the
    /// toast cards: a press writes the store and no deadline or drain names it.
    marks: Slot<GuiMarksFrame>,
    /// The playhead anchor (design D5): the last sent anchor, the revision it
    /// carries, and whether the window holds it. A trigger adopts a new
    /// anchor; the window predicts the position between anchors.
    playhead: Slot<GuiPlayhead>,
    marked: HashSet<Section>,
    /// The playhead the last collect sampled (design D3 rule 4).
    playhead_compare: PlayheadCompare,
    /// The anchor compare's own state (design D5): the last observed position
    /// and the `Instant` the last anchor went out.
    playhead_anchor: playhead::PlayheadAnchor,
    /// Whether the audit runs (design D3). Production never turns it on; the
    /// core-thread tests do, through `CoreThread::set_section_audit_for_test`.
    audit: bool,
}

impl Default for SectionLedger {
    /// A fresh ledger holds no section. Every gated section carries a mark
    /// from the start, so its first collect builds it (design D4): a gated
    /// section no drain or input has marked yet would otherwise never reach the
    /// window, because no mark would name it. The theme and the Library, Search,
    /// and Settings builds all start this way.
    fn default() -> Self {
        let mut ledger = Self {
            theme: Slot::default(),
            queue: Slot::default(),
            summary: Slot::default(),
            panel: Slot::default(),
            overlay: Slot::default(),
            playback: Slot::default(),
            footer: Slot::default(),
            status: Slot::default(),
            speaker: Slot::default(),
            toasts: Slot::default(),
            library: Slot::default(),
            row_menu: Slot::default(),
            search: Slot::default(),
            settings: Slot::default(),
            playlists: Slot::default(),
            snapcast: Slot::default(),
            reader: Slot::default(),
            marks: Slot::default(),
            playhead: Slot::default(),
            marked: HashSet::new(),
            playhead_compare: PlayheadCompare::default(),
            playhead_anchor: playhead::PlayheadAnchor::new(Instant::now()),
            audit: false,
        };
        ledger.mark_all_gated();
        ledger
    }
}

/// The frames the window holds (design D7 of `gui-component-architecture`):
/// the Library section, whose list and Hero ids name the lists a neutral intent
/// may address. A neutral intent resolves against this, so an act that names a
/// list no section carries runs nothing.
#[derive(Debug, Clone, Copy)]
pub(crate) struct PaintedFrames<'a> {
    /// The Library section: the shown list's frame and its Hero.
    pub(crate) library: Option<&'a GuiLibrarySection>,
    /// The Search results' list frame, `None` while the field is closed.
    pub(crate) search: Option<&'a GuiListFrame>,
    /// The Playlists screen's list frame, `None` while it is closed.
    pub(crate) playlists: Option<&'a GuiListFrame>,
}

impl PaintedFrames<'_> {
    /// Every list the window paints, with its rows' keys in paint order.
    ///
    /// A mark names a row by its stable key, and a range needs the order the
    /// rows paint in: the shift press from the anchor to the pressed row covers
    /// exactly the rows between them on screen, a closed subtree's rows
    /// included never. The frames here are the last the ledger built, which is
    /// what the window painted.
    pub(crate) fn orders(&self) -> Vec<(GuiListId, Vec<GuiRowKey>)> {
        self.lists()
            .into_iter()
            .map(|list| (list.id.clone(), row_keys(list)))
            .collect()
    }

    /// The rows of the list `list` names, in paint order, or `None` while the
    /// window paints no such list. Only that list's keys are built.
    pub(crate) fn order_of(&self, list: &GuiListId) -> Option<Vec<GuiRowKey>> {
        self.lists()
            .into_iter()
            .find(|painted| &painted.id == list)
            .map(row_keys)
    }

    fn lists(&self) -> Vec<&GuiListFrame> {
        let mut lists: Vec<&GuiListFrame> = Vec::new();
        if let Some(section) = self.library {
            lists.push(&section.list);
            lists.extend(section.hero.as_ref().and_then(|hero| hero.body.list()));
        }
        lists.extend(self.search);
        lists.extend(self.playlists);
        lists
    }
}

/// One list frame's selectable rows in paint order: the key every act names a
/// row by. A heading, a spacer, and a draft field take no press, so a range or a
/// box never marks one.
fn row_keys(list: &GuiListFrame) -> Vec<GuiRowKey> {
    list.rows
        .iter()
        .filter(|row| row.role.takes_press())
        .map(|row| row.key.clone())
        .collect()
}

impl SectionLedger {
    /// The frames the window holds (design D7 of `gui-component-architecture`),
    /// for a neutral intent to resolve against. A section the ledger never
    /// built, or built as `None`, reads as absent: an intent it would name
    /// runs nothing.
    pub(crate) fn painted_frames(&self) -> PaintedFrames<'_> {
        PaintedFrames {
            library: self.library.value.as_ref().and_then(Option::as_ref),
            search: self.search.value.as_ref().and_then(Option::as_ref),
            playlists: self.playlists.value.as_ref().and_then(Option::as_ref),
        }
    }

    /// Mark one section for the next collect. A gated section builds then; a
    /// compared section builds on every collect anyway.
    pub fn mark(&mut self, section: Section) {
        self.marked.insert(section);
    }

    /// Mark every gated section (design D3): the startup drains and the
    /// reprojections change their sources, which no single section names.
    pub fn mark_all_gated(&mut self) {
        for section in GATED_SECTIONS {
            self.mark(*section);
        }
    }

    /// Turn the audit on or off (design D3). With it on, `collect` builds every
    /// clean gated section and panics when the build differs from the last
    /// built value, which names a missed mark.
    pub fn set_audit_for_test(&mut self, on: bool) {
        self.audit = on;
    }

    /// Move the playhead anchor's send instant back by `by` (design D5's
    /// drift rule), for a core-thread test that pins the drift with no real
    /// wait. Production never calls it.
    pub(crate) fn backdate_playhead_anchor_for_test(&mut self, by: Duration) {
        self.playhead_anchor.backdate_for_test(by);
    }

    /// Forget every section the window holds (design D4, the `sync` path). The
    /// next collect sends every present section at its current revision.
    ///
    /// The playhead is the one exception (design D5): its value is a
    /// position-at-send sample the window stamps on receipt, so replaying
    /// it would rewind the position by the age of the anchor. Sync forgets it
    /// instead, and the next collect re-adopts a fresh anchor — current
    /// position, fresh send instant — at a new revision.
    pub fn release_all(&mut self) {
        self.theme.release();
        self.queue.release();
        self.summary.release();
        self.panel.release();
        self.overlay.release();
        self.playback.release();
        self.footer.release();
        self.status.release();
        self.speaker.release();
        self.toasts.release();
        self.library.release();
        self.row_menu.release();
        self.search.release();
        self.settings.release();
        self.playlists.release();
        self.snapcast.release();
        self.reader.release();
        self.marks.release();
        self.playhead.forget();
        self.playhead_anchor.reset();
    }

    /// Build the sections this step reads and return the batch of the sections
    /// the window does not hold, or `None` when it holds all of them. Consumes
    /// the marks.
    pub fn collect(&mut self, sources: SectionSources<'_>) -> Option<GuiSectionBatch> {
        let SectionSources { core, queue, now } = sources;
        let mut marked = std::mem::take(&mut self.marked);
        // One playback projection read feeds the playback section and the
        // overlay, so they cannot disagree.
        let playback = core.app().queue_playback_projection();
        self.playhead_compare.sample(core, &mut marked);
        // The frame's reset counter is read before the core's longer read
        // borrow, so both borrows stay sequential.
        let reset_epoch = core.gui_ui_reset_epoch();
        let app = core.app();
        let summary = app.queue_summary_projection(queue.multi_selection());
        // The queue's end offsets (design D5): the duration facts the summary
        // and queue sections carry in place of the clock strings the window
        // now derives from the playhead anchor.
        let offsets = app.queue_end_offsets();
        // The header's chooser facts read the same shown queue and entry list
        // the projections above read, so the frame cannot disagree inside one
        // step.
        let header = core.gui_queue_header_projection();
        // The Queue header's video-in-window toggle (design D5 of
        // `toggle-video-in-window`): the flag, offered only while the toggle
        // has a route to act on, so a Client that cannot host video paints no
        // control.
        let video_in_window = app
            .window_video_route_available()
            .then(|| app.video_in_window());
        self.queue.adopt(GuiQueue::from_surface(queue, &summary));
        self.summary.adopt(GuiQueueSummary::build(
            summary,
            &offsets,
            &header,
            video_in_window,
        ));
        self.panel.adopt(GuiPanelToggles::new(
            &core.panel_toggles_projection(),
            reset_epoch,
        ));
        self.overlay.adopt(
            core.gui_overlay_projection(&playback)
                .as_ref()
                .map(GuiOverlayFrame::from),
        );
        let artwork = card_artwork_ref(&core.app_mut().queue_card_artwork());
        let app = core.app();
        // The GUI-only fact (gui-art-player-overlay design D5): the auto-hide
        // preference the core owns. A core read.
        let controls = GuiPlayerControls {
            auto_hide: core.gui_player_auto_hide(),
        };
        self.playback.adopt(GuiQueuePlayback {
            artwork,
            controls,
            ..GuiQueuePlayback::from(&playback)
        });
        self.footer
            .adopt(GuiQueueFooter::from(&app.queue_footer_projection()));
        self.status
            .adopt(GuiStatusBar::from(&app.status_bar_projection()));
        // The Speaker control's own facts (`local-audio-output` design D8): the
        // availability decides its tooltip while the dropdown is closed, and the
        // same read feeds the open dropdown's frame in this collect. The mute is
        // the fact the open dropdown's mute row reads, so the rail's Mute
        // control — the same press — names the action it takes (design D5 of
        // `gui-tooltips`).
        self.speaker.adopt(GuiSpeakerControl {
            availability: app.audio_output_availability(),
            muted: LocalPlaybackTarget::displayed_mute(app),
        });
        // The toast cards the window's stack paints (design D6). The section
        // is compared, so a toast that expires leaves on the next build with
        // no deadline of its own.
        self.toasts.adopt(GuiToasts::from(app.toast_cards()));
        // The anchor reads the same projection read and the same now-playing
        // marker the queue section built from, so it cannot disagree with
        // them (design D5).
        self.playhead_anchor
            .sample(&mut self.playhead, &playback, queue, now);
        self.adopt_marked_gated(core, &marked);
        // The Snapcast stream art (design D7 of `event-driven-core-mailbox`): the
        // request reads the value the Snapcast slot holds, on every collect, so an
        // evicted or interrupted image gets its retry, and no frame is built for it.
        // The screen's rows name the Snapserver's art URLs, and the cache fetches
        // them while the Settings screen shows the section (design D8 of
        // `add-snapcast-service`).
        if let Some(frame) = self.snapcast.value.as_ref() {
            core.gui_snapcast_request_stream_art(frame);
        }
        // The marks section (every GUI list but the Queue): the store drops a
        // mark whose row the window no longer paints, so a refresh or a closed
        // subtree cannot leave a selection nothing acts on.
        let painted = self.painted_frames();
        core.gui.list_marks.retain_painted(&painted.orders());
        self.marks.adopt(GuiMarksFrame {
            lists: core
                .gui
                .list_marks
                .lists()
                .map(|(list, marks)| GuiListMarksFrame {
                    list: list.clone(),
                    marks: marks.to_vec(),
                })
                .collect(),
        });
        if self.audit {
            self.audit_clean_gated(core, &marked);
        }
        self.take_batch()
    }

    /// The audit of design D3: build each clean gated section (one without a
    /// mark this collect) and check that the build equals its last built value.
    /// A mismatch means a source changed with no mark, so the section would stay
    /// stale in production.
    fn audit_clean_gated(&self, core: &mut GuiCore, marked: &HashSet<Section>) {
        if !marked.contains(&Section::Theme) {
            audit_clean(Section::Theme, &self.theme, &GuiTheme::current());
        }
        if !marked.contains(&Section::Library) {
            let pass = library::build(core);
            audit_clean(Section::Library, &self.library, &pass.neutral);
            audit_clean(Section::Library, &self.row_menu, &pass.row_menu);
        }
        if !marked.contains(&Section::Snapcast) {
            let snapcast = core.gui_snapcast_frame();
            audit_clean(Section::Snapcast, &self.snapcast, &snapcast);
        }
        if !marked.contains(&Section::Reader) {
            let reader = core.gui_reader_frame();
            audit_clean(Section::Reader, &self.reader, &reader);
        }
        if !marked.contains(&Section::Search) {
            let search = core.gui_search_list_frame();
            audit_clean(Section::Search, &self.search, &search);
        }
        if !marked.contains(&Section::Settings) {
            let settings = GuiSettingsFrame::build(core);
            audit_clean(Section::Settings, &self.settings, &settings);
        }
        if !marked.contains(&Section::Playlists) {
            let playlists = core.gui_playlists_list_frame();
            audit_clean(Section::Playlists, &self.playlists, &playlists);
        }
    }

    /// Build each gated section that carries a mark (design D2). A mark that
    /// changes nothing sends nothing, because the build compares equal.
    fn adopt_marked_gated(&mut self, core: &mut GuiCore, marked: &HashSet<Section>) {
        if marked.contains(&Section::Theme) {
            self.theme.adopt(GuiTheme::current());
        }
        if marked.contains(&Section::Library) {
            let before = self.library.revision;
            let pass = library::build(core);
            self.library.adopt(pass.neutral);
            self.row_menu.adopt(pass.row_menu);
            if self.library.revision != before {
                library::log_built(
                    self.library.revision,
                    self.library.value.as_ref().and_then(Option::as_ref),
                );
            }
        }
        // `Snapcast` adopts after `Library`: the Library build can close the
        // Snapcast screen (fact 5 of `event-driven-core-mailbox`).
        if marked.contains(&Section::Snapcast) {
            self.snapcast.adopt(core.gui_snapcast_frame());
        }
        if marked.contains(&Section::Reader) {
            self.reader.adopt(core.gui_reader_frame());
        }
        if marked.contains(&Section::Search) {
            self.search.adopt(core.gui_search_list_frame());
        }
        if marked.contains(&Section::Settings) {
            self.settings.adopt(GuiSettingsFrame::build(core));
        }
        if marked.contains(&Section::Playlists) {
            self.playlists.adopt(core.gui_playlists_list_frame());
        }
    }

    /// The batch of every slot the window does not hold, or `None` when the
    /// batch is empty. Each sent slot is held after this.
    fn take_batch(&mut self) -> Option<GuiSectionBatch> {
        let batch = GuiSectionBatch {
            theme: self.theme.take(),
            queue: self.queue.take(),
            summary: self.summary.take(),
            panel: self.panel.take(),
            overlay: self.overlay.take(),
            playback: self.playback.take(),
            footer: self.footer.take(),
            status: self.status.take(),
            speaker: self.speaker.take(),
            toasts: self.toasts.take(),
            library: self.library.take(),
            row_menu: self.row_menu.take(),
            search: self.search.take(),
            settings: self.settings.take(),
            playlists: self.playlists.take(),
            snapcast: self.snapcast.take(),
            reader: self.reader.take(),
            marks: self.marks.take(),
            playhead: self.playhead.take(),
        };
        (!batch.is_empty()).then_some(batch)
    }
}
