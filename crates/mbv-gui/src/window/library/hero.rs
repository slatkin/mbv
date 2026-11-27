//! The Library Hero's facts and geometry (`add-gui-library-panel` design D5, D8,
//! the port of `lib/library/hero.ts`): the picked album's lines as the canvas
//! prints them. The data is the core's, so this module only reads the carried
//! Hero; keeping the lines here lets the painters stay markup.
//!
//! A line that joins values of several data types is built as typed segments
//! (`add-gui-settings-screen` design D14): colour carries the type, so a count
//! and a time on one line each carry their own kind, and the painter paints the
//! kinds through `TypedText`. The Hero's fact pills are the frame's own data
//! now, minted with it (`crate::bridge::frame::library::music`).

use crate::bridge::frame::library::GuiLibraryDetail;
use crate::bridge::frame::list::{GuiMetaKindFrame, GuiMetaSegmentFrame};
use crate::window::sections::SectionRef;

use super::lettered::LetteredDestination;
use super::state::LibraryState;

/// One meta row as the frames carry it: a line of typed segments.
pub type MetaRow = Vec<GuiMetaSegmentFrame>;

/// One line's typed runs, in display order (design D14).
pub type Segments = MetaRow;

/// A line with no typed part: it inherits the colour the painter gives it.
#[must_use]
pub fn plain_segments(text: &str) -> Segments {
    if text.is_empty() {
        Vec::new()
    } else {
        vec![GuiMetaSegmentFrame {
            text: text.to_owned(),
            kind: GuiMetaKindFrame::Plain,
        }]
    }
}

/// The attribute name of one part of a destination's Hero (`add-gui-library-panel`
/// design D15): `data-library-hero-<name>` for Music (`attr` empty) and
/// `data-library-<attr>-hero-<name>` for the rest. The one rule the frame, the
/// artwork arm, and the action buttons share, so a destination's hooks stay
/// stable.
#[must_use]
pub fn hero_attr(attr: &str, name: &str) -> String {
    if attr.is_empty() {
        format!("data-library-hero-{name}")
    } else {
        format!("data-library-{attr}-hero-{name}")
    }
}

/// The id a Hero's action names (`add-gui-library-panel` design D12): the
/// frame's selection, only while the frame also carries a Hero. A button whose
/// Hero is gone sends nothing, and the guard reads the same in every
/// destination's Hero.
#[must_use]
pub fn selected_with_hero<T: ?Sized>(selected: Option<&T>, hero_present: bool) -> Option<&T> {
    if hero_present { selected } else { None }
}

/// The command a Hero's button sends (`gui-tech-debt-simplification` design
/// D12): destination `D`'s command over the frame's selected item, which sends
/// only while the frame holds both the selection and a Hero. The frame's
/// narrowing and the guard read the same in every lettered destination's Hero,
/// so a Hero names the destination's command and holds no mapping of its own.
/// The `IMDb` link and the chapter and episode Workspace plays name no
/// destination command, so they stay in their Heroes.
pub fn hero_command<D: LetteredDestination>(
    state: &LibraryState,
    detail: &SectionRef<GuiLibraryDetail>,
    command: fn(&LibraryState, &str),
) {
    let Some(part) = D::detail(Some(detail)) else {
        return;
    };
    let Some(item_id) = selected_with_hero(D::selected(part), D::hero_present(part)) else {
        return;
    };
    command(state, item_id);
}
