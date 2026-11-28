//! The collection destinations' one selector frame (gui-collection-dropdown
//! design D6): the Music, Podcasts, Feeds, and Emby feed-group destinations
//! paint the same dropdown over it — All, every collection in catalog order
//! with its checked flag, and the destination's noun. A destination with no
//! collections (Shows, a plain Emby library, Audiobooks) carries no frame, so
//! no dropdown paints there. The list sort is its own frame on each flat list
//! (gui-flat-list-sort design D7), so the selector carries no order.
//!
//! The frame is the core's own value type, [`GuiCollections`], which the
//! projection builds and the frame carries as it is; the paint and press
//! helpers ride an extension trait over it, because the core type sits below
//! this crate and cannot carry the window's command vocabulary.

use crate::gui_core::GuiCollectionTarget;

use crate::bridge::frame::list::{
    GuiChoiceEntryFrame, GuiChoiceFilterFrame, GuiChoiceFrame, GuiChoiceId, GuiChoiceKey,
    GuiChoiceMarkFrame,
};
use crate::bridge::library::GuiLibraryCommand;

pub use crate::gui_core::{GuiCollectionEntry, GuiCollections};

/// The paint key the All row carries: no collection's stable Service id is
/// empty, so the row keeps All and the entries in one key space and a press
/// names one row's command (design D6).
pub const ALL_KEY: &str = "";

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

/// The frame-shaped helpers over the core's collection selector (design D5,
/// D6): the label the trigger reads and the wire command a row press sends.
pub trait GuiCollectionsFrame {
    /// The selector's label (design D6): `All`, the one checked collection's
    /// name, or the count with the destination's noun.
    fn label(&self) -> String;

    /// The wire command a press on the row painted with `key` sends (design
    /// D5): the All row selects All, and every other key toggles its
    /// collection.
    fn pressed(&self, key: &str) -> GuiLibraryCommand;

    /// The wire command a press on the row painted with `key` of `target`
    /// sends (design D5): the target-only form lets a handler send the
    /// command from the target alone, so a repaint captures no whole frame in
    /// a closure.
    fn pressed_target(target: &GuiCollectionTarget, key: &str) -> GuiLibraryCommand;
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

    /// The wire command a press on the row painted with `key` of `target`
    /// sends (design D5): the All row selects All, and every other key
    /// toggles its collection.
    fn pressed_target(target: &GuiCollectionTarget, key: &str) -> GuiLibraryCommand {
        if key == ALL_KEY {
            GuiLibraryCommand::CollectionAll {
                target: target.clone(),
            }
        } else {
            GuiLibraryCommand::CollectionToggle {
                target: target.clone(),
                key: key.to_owned(),
            }
        }
    }

    fn pressed(&self, key: &str) -> GuiLibraryCommand {
        Self::pressed_target(&self.target, key)
    }
}
