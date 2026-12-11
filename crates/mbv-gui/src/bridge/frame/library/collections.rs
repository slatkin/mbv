//! The collection destinations' one selector frame (gui-collection-dropdown
//! design D6): the Music, Podcasts, Feeds, and Emby feed-group destinations
//! paint the same dropdown over it — All, every collection in catalog order
//! with its checked flag, and the destination's noun. A destination with no
//! collections (Shows, a plain Emby library, Audiobooks) carries no frame, so
//! no dropdown paints there. The list sort is its own frame on each flat list
//! (gui-flat-list-sort design D7), so the selector carries no order.
//!
//! The frame is the core's own value type, [`GuiCollections`], which the
//! projection builds and the frame carries as it is; the trigger's label rides
//! an extension trait over it, because the core type sits below this crate and
//! cannot carry the window's paint vocabulary. The core mints the choice
//! command itself, so no window path names a collection command.

use crate::bridge::frame::list::{
    GuiChoiceEntryFrame, GuiChoiceFilterFrame, GuiChoiceFrame, GuiChoiceId, GuiChoiceKey,
    GuiChoiceMarkFrame,
};

pub use crate::gui_core::ALL_KEY;
pub use crate::gui_core::GuiCollections;

/// The collection selector's choice data (design D6, D7): the All row, then
/// every collection in catalog order with its checked flag, the selector's own
/// label as the trigger, the checkbox every entry paints, and the filter row
/// that narrows the entries by name. `id` is the choice identity the `Choose`
/// act names, which the core resolves to the destination's own selector.
#[must_use]
pub fn collections_choice(id: &str, collections: &GuiCollections) -> GuiChoiceFrame {
    let mut entries = vec![GuiChoiceEntryFrame {
        key: GuiChoiceKey::new(ALL_KEY),
        label: "All".to_owned(),
        checked: collections.all,
    }];
    entries.extend(collections.entries.iter().map(|entry| GuiChoiceEntryFrame {
        key: GuiChoiceKey::new(entry.key.clone()),
        label: entry.name.clone(),
        checked: entry.checked,
    }));
    GuiChoiceFrame {
        id: GuiChoiceId::new(id),
        heading: None,
        label: collections.label(),
        mark: GuiChoiceMarkFrame::Checkbox,
        filter: Some(collections_filter(collections.noun)),
        entries,
    }
}

/// The filter row the collection selector's open menu paints (design D6): the
/// destination's noun in the singular.
#[must_use]
pub fn collections_filter(noun: crate::gui_core::GuiCollectionNoun) -> GuiChoiceFilterFrame {
    GuiChoiceFilterFrame {
        placeholder: noun.find_placeholder().to_owned(),
    }
}

/// The paint helper over the core's collection selector (design D5, D6): the
/// label the trigger reads.
pub trait GuiCollectionsFrame {
    /// The selector's label (design D6): `All`, the one checked collection's
    /// name, or the count with the destination's noun.
    fn label(&self) -> String;
}

impl GuiCollectionsFrame for GuiCollections {
    fn label(&self) -> String {
        if self.all {
            return "All".to_owned();
        }
        let checked: Vec<&crate::gui_core::GuiCollectionEntry> =
            self.entries.iter().filter(|entry| entry.checked).collect();
        match checked.as_slice() {
            [one] => one.name.clone(),
            [] => "All".to_owned(),
            many => format!("{} {}", many.len(), self.noun.word()),
        }
    }
}
