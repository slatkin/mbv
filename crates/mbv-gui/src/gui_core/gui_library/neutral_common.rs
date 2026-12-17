//! Frame builders that more than one section's neutral projection paints the
//! same way: the Hero's action row, its larger unit's name and its short facts
//! as meta entries, a letter heading, a duration segment, and the `Incoming`
//! band's rolling-window switch.

use mbv_ui_model::feed::IncomingWindow;

use crate::bridge::frame::hero::{
    GuiHeroActionFrame, GuiHeroActionId, GuiHeroFactRowFrame, GuiHeroMetaFrame,
};
use crate::bridge::frame::list::{
    GuiChoiceKey, GuiListHeadingFrame, GuiListRowFrame, GuiMetaKindFrame, GuiMetaSegmentFrame,
    GuiRowActionsFrame, GuiRowCellsFrame, GuiRowKey, GuiRowRole, GuiRowSwitchFrame,
    GuiRowSwitchOptionFrame, GuiServiceMarkFrame,
};
use crate::gui_core::GuiHeroFacts;

/// The `Incoming` band's rolling-window choices, in paint order (change
/// `homevideos-grouped-tree-view` design D3, D4): the option key a `RowChoice`
/// act names, which the control also paints as its label, and the window it
/// selects.
const WINDOW_CHOICES: [(&str, IncomingWindow); 3] = [
    ("7d", IncomingWindow::Days7),
    ("14d", IncomingWindow::Days14),
    ("30d", IncomingWindow::Days30),
];

/// The accessible name of the `Incoming` band's window switch.
const WINDOW_SWITCH_LABEL: &str = "Incoming window";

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
        hover_actions: GuiRowActionsFrame {
            actions: Vec::new(),
            toggle: false,
        },
        switch: None,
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

/// One letter heading: a `Heading` row under `key` that paints no press.
pub(super) fn letter_heading(key: String, letter: char) -> GuiListRowFrame {
    GuiListRowFrame {
        key: GuiRowKey::new(key),
        role: GuiRowRole::Heading,
        depth: 0,
        cells: GuiRowCellsFrame {
            number: None,
            title: letter.to_string(),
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
        hover_actions: GuiRowActionsFrame {
            actions: Vec::new(),
            toggle: false,
        },
        switch: None,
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

/// The `Incoming` band's rolling-window switch (change
/// `homevideos-grouped-tree-view` design D4; change
/// `podcasts-grouped-tree-view` design D4 shares it): one option per window,
/// the active one marked, each option's key the string a `RowChoice` act names.
pub(super) fn window_switch(window: IncomingWindow) -> GuiRowSwitchFrame {
    GuiRowSwitchFrame {
        label: WINDOW_SWITCH_LABEL.to_owned(),
        options: WINDOW_CHOICES
            .iter()
            .map(|(key, choice)| GuiRowSwitchOptionFrame {
                key: GuiChoiceKey::new(*key),
                label: (*key).to_owned(),
                active: *choice == window,
            })
            .collect(),
    }
}

/// The window a switch option `key` selects (design D3, D4): the mirror of
/// [`window_switch`], so the option a `RowChoice` act names and the option the
/// band paints are one vocabulary. `None` for an option key no band paints.
pub(super) fn window_choice(key: &str) -> Option<IncomingWindow> {
    WINDOW_CHOICES
        .iter()
        .find(|(option, _)| *option == key)
        .map(|(_, choice)| *choice)
}
