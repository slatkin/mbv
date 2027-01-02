//! Frame builders that more than one section's neutral projection paints the
//! same way: an item row, the Hero's action row, its larger unit's name and its
//! short facts as meta entries, a letter heading, a duration segment, and the
//! rolling-window options a Homevideos band and the summary panel's toolbar
//! share.

use crate::bridge::frame::hero::{
    GuiHeroActionFrame, GuiHeroActionId, GuiHeroFactRowFrame, GuiHeroMenuEntryFrame,
    GuiHeroMetaFrame,
};
use crate::bridge::frame::library::{GuiRowArtFrame, GuiRowMediaKindFrame, row_thumb_frame};
use crate::bridge::frame::list::{
    GuiHomeRowStateFrame, GuiListHeadingFrame, GuiListRowFrame, GuiMetaKindFrame,
    GuiMetaSegmentFrame, GuiRowActionId, GuiRowActionsFrame, GuiRowCellsFrame, GuiRowKey,
    GuiRowRole, GuiServiceMarkFrame,
};
use crate::gui_core::GuiHeroFacts;

use super::GuiLibraryMenuItem;
use super::artwork::{GuiRowArt, GuiRowMediaKind};
use mbv_ui_model::feed::IncomingWindow;

/// The labels the Hero's own action buttons already send: the More-actions
/// entries whose labels match drop at mint time, so the menu names only what
/// no button offers.
pub(in crate::gui_core::gui_library) const HERO_BUTTON_LABELS: [&str; 4] =
    ["Play", "Play All", "Shuffle", "Enqueue"];

/// The Hero's More-actions entries: `menu` minus the entries the Hero's own
/// action buttons already send, as the frame carries them.
pub(in crate::gui_core::gui_library) fn hero_menu_entries(
    menu: &[GuiLibraryMenuItem],
) -> Vec<GuiHeroMenuEntryFrame> {
    menu.iter()
        .filter(|entry| !HERO_BUTTON_LABELS.contains(&entry.label.as_str()))
        .map(|entry| GuiHeroMenuEntryFrame {
            label: entry.label.clone(),
            key_hint: entry.key_hint.clone(),
            index: entry.index,
            destructive: entry.destructive,
        })
        .collect()
}

/// The child count a tree parent row paints: `32 albums`, in the singular when
/// the count is one.
pub(in crate::gui_core) fn child_count_text(count: usize, noun: &str) -> String {
    match count {
        1 => format!("1 {noun}"),
        _ => format!("{count} {noun}s"),
    }
}

/// [`child_count_text`] as the segment a top-level row's trailing cell paints.
pub(in crate::gui_core) fn child_count_segment(count: usize, noun: &str) -> GuiMetaSegmentFrame {
    GuiMetaSegmentFrame {
        text: child_count_text(count, noun),
        kind: GuiMetaKindFrame::Count,
    }
}

/// A section's child count as its trailing cell, or `None` while it holds no
/// child.
pub(super) fn child_count(count: usize, noun: &str) -> Option<GuiMetaSegmentFrame> {
    (count > 0).then(|| child_count_segment(count, noun))
}

/// One item row (change `library-summary-panel` design D4): a flat `Leaf` at
/// depth zero that paints the item's own labels, its date, its play state, its
/// art, and its hover controls, and no number, fact run, column, description,
/// span, or child. A summary panel's card and a flat list's row are the one
/// shape, so each row builder hands over what its item says and nothing else.
///
/// `trailing` is the row's date, which paints as its `Date` segment. A caller
/// that places the row under a band — the Podcasts tree's episode rows — sets
/// its role and depth after the build.
pub(in crate::gui_core::gui_library) fn item_row(
    key: String,
    title: String,
    subtitle: Option<String>,
    trailing: Option<String>,
    play: Option<GuiHomeRowStateFrame>,
    art: &GuiRowArt,
    media: GuiRowMediaKind,
    actions: Vec<GuiRowActionId>,
) -> GuiListRowFrame {
    GuiListRowFrame {
        key: GuiRowKey::new(key),
        role: GuiRowRole::Leaf,
        depth: 0,
        cells: GuiRowCellsFrame {
            number: None,
            title,
            subtitle,
            facts: Vec::new(),
            trailing: trailing.map(|text| GuiMetaSegmentFrame {
                text,
                kind: GuiMetaKindFrame::Date,
            }),
        },
        columns: Vec::new(),
        description: None,
        play,
        playing: false,
        span: None,
        art: Some(row_thumb_frame(
            &GuiRowArtFrame::from(art),
            GuiRowMediaKindFrame::from(media),
        )),
        expandable: false,
        date_added: None,
        hover_actions: GuiRowActionsFrame {
            actions,
            toggle: false,
        },
    }
}

/// The gap between two sections: a `Spacer` row, which paints no cell, takes no
/// press, and opens nothing.
pub(super) fn spacer_row(key: String) -> GuiListRowFrame {
    GuiListRowFrame {
        key: GuiRowKey::new(key),
        role: GuiRowRole::Spacer,
        depth: 0,
        cells: GuiRowCellsFrame {
            number: None,
            title: String::new(),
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
        expandable: false,
        date_added: None,
        hover_actions: GuiRowActionsFrame {
            actions: Vec::new(),
            toggle: false,
        },
    }
}

/// The Hero's action row (design D5): one control per `(id, label)` pair, in
/// paint order.
pub(super) fn hero_actions(table: &[(&str, &str)]) -> Vec<GuiHeroActionFrame> {
    table
        .iter()
        .map(|(id, label)| GuiHeroActionFrame {
            id: GuiHeroActionId::new(*id),
            label: (*label).to_owned(),
            active: false,
            disabled: false,
        })
        .collect()
}

/// The Hero's meta line (design D3, D6): the larger unit's name first when the
/// item belongs to one — the library-place link when `place` — then the item's
/// own short facts in their old order, each with its external link.
pub(super) fn hero_meta(
    parent: Option<&str>,
    place: bool,
    facts: &GuiHeroFacts,
) -> Vec<GuiHeroMetaFrame> {
    let parent = parent
        .filter(|name| !name.is_empty())
        .map(|name| GuiHeroMetaFrame {
            segments: vec![GuiMetaSegmentFrame {
                text: name.to_owned(),
                kind: GuiMetaKindFrame::Plain,
            }],
            link: None,
            place,
        });
    parent
        .into_iter()
        .chain(facts.pills.iter().map(GuiHeroMetaFrame::from))
        .collect()
}

/// The Hero's labelled fact rows (design D1), in paint order.
pub(super) fn fact_rows(facts: &GuiHeroFacts) -> Vec<GuiHeroFactRowFrame> {
    facts.rows.iter().map(GuiHeroFactRowFrame::from).collect()
}

/// One heading row: a `Heading` row under `key` that paints `title` and no
/// press. A letter rail's letter and a Search Service's own name are both a
/// heading of this shape.
pub(super) fn letter_heading(key: String, title: String) -> GuiListRowFrame {
    GuiListRowFrame {
        key: GuiRowKey::new(key),
        role: GuiRowRole::Heading,
        depth: 0,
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
        expandable: false,
        date_added: None,
        hover_actions: GuiRowActionsFrame {
            actions: Vec::new(),
            toggle: false,
        },
    }
}

/// The Time segment of a meta line, or `None` when the duration is empty.
pub(super) fn duration_segment(duration: &str) -> Option<GuiMetaSegmentFrame> {
    (!duration.is_empty()).then(|| GuiMetaSegmentFrame {
        text: duration.to_owned(),
        kind: GuiMetaKindFrame::Time,
    })
}

/// A list header's mark beside the destination's library name (user request
/// 2026-12-08): the tab's label, the library's display name. A destination
/// with no label — the Feeds platform and Home's route — paints the mark's own
/// Service name.
pub(super) fn heading_mark(mark: GuiServiceMarkFrame, label: Option<&str>) -> GuiListHeadingFrame {
    GuiListHeadingFrame::Mark {
        mark,
        name: label.map(ToOwned::to_owned),
    }
}

/// The `7d` / `14d` / `30d` rolling-window options, in paint order (change
/// `homevideos-grouped-tree-view` design D3, D4; change `library-summary-panel`
/// design D1): the key an act names, which a switch also paints as its label,
/// and the window it selects. The Homevideos band's switch and the summary
/// panel's toolbar paint the one vocabulary, so a key names one window wherever
/// it is pressed.
pub(in crate::gui_core) const WINDOW_CHOICES: [(&str, IncomingWindow); 3] = [
    ("7d", IncomingWindow::Days7),
    ("14d", IncomingWindow::Days14),
    ("30d", IncomingWindow::Days30),
];

/// The rolling window one window option's key names: the mirror of the switch
/// that paints [`WINDOW_CHOICES`], so the option a press names and the option a
/// control paints are one vocabulary. `None` for a key no switch paints.
pub(in crate::gui_core) fn window_choice(key: &str) -> Option<IncomingWindow> {
    WINDOW_CHOICES
        .iter()
        .find(|(option, _)| *option == key)
        .map(|(_, choice)| *choice)
}
