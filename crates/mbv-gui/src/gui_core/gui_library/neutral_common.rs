//! Frame builders that more than one section's neutral projection paints the
//! same way: the Hero's action row, its larger unit's name and its short facts
//! as meta entries, a letter heading, and a duration segment.

use crate::bridge::frame::hero::{
    GuiHeroActionFrame, GuiHeroActionId, GuiHeroMetaFrame, GuiHeroPillFrame,
};
use crate::bridge::frame::list::{
    GuiListRowFrame, GuiMetaKindFrame, GuiMetaSegmentFrame, GuiRowActionsFrame, GuiRowCellsFrame,
    GuiRowKey, GuiRowRole,
};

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

/// One Hero meta entry per short fact (design D3): the pill's typed segments
/// and its external link, and no place entry. A Hero's own facts follow the
/// larger unit's name in their old order.
pub(super) fn meta_entries(pills: Vec<GuiHeroPillFrame>) -> Vec<GuiHeroMetaFrame> {
    pills
        .into_iter()
        .map(|pill| GuiHeroMetaFrame {
            segments: pill.segments,
            link: pill.link,
            place: false,
        })
        .collect()
}

/// The larger unit's name as one meta entry (design D3, D6): plain text that
/// opens no URL and names no library place, so a press picks nothing.
pub(super) fn meta_entry(name: &str) -> GuiHeroMetaFrame {
    GuiHeroMetaFrame {
        segments: vec![GuiMetaSegmentFrame {
            text: name.to_owned(),
            kind: GuiMetaKindFrame::Plain,
        }],
        link: None,
        place: false,
    }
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
    }
}

/// The Time segment of a meta line, or `None` when the duration is empty.
pub(super) fn duration_segment(duration: &str) -> Option<GuiMetaSegmentFrame> {
    (!duration.is_empty()).then(|| GuiMetaSegmentFrame {
        text: duration.to_owned(),
        kind: GuiMetaKindFrame::Time,
    })
}
