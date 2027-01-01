//! The playhead compare of design D3, rule 4. Each collect samples the playing
//! track and book, and marks the gated sections when either changed. The
//! deadline samples moved to the step's due-deadline pass (design D5 of
//! `event-driven-core-mailbox`), so this is the only sampled fact left.

use std::collections::HashSet;

use crate::gui_core::{GuiCore, GuiPlayheadMarks};

use super::Section;

/// What the last collect sampled. The next sample compares against it.
#[derive(Debug, Default)]
pub(super) struct PlayheadCompare {
    /// The playing track and book at the last sample.
    playhead: GuiPlayheadMarks,
}

impl PlayheadCompare {
    /// Sample the playhead and mark the Library, Search, and Playlists sections
    /// when it moved since the last sample.
    pub(super) fn sample(&mut self, core: &GuiCore, marked: &mut HashSet<Section>) {
        let playhead = core.gui_playhead_marks();
        if playhead != self.playhead {
            marked.insert(Section::Library);
            marked.insert(Section::Search);
            marked.insert(Section::Playlists);
            self.playhead = playhead;
        }
    }
}
