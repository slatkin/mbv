//! The Library panel's collection dropdown (gui-collection-dropdown design
//! D6): one component for every destination that has collections — Music groups,
//! Podcast shows, Feeds subscriptions, and an Emby library's feed-group folders
//! — so the four cannot drift. It supplies the collection frame's All row,
//! entries, and filter to the shared [`LibraryDropdown`] presentation; the
//! core owns the selection and the window owns the open fact and filter text
//! (design D7).
//!
//! The component sits in the list header on the title's line (design D6a), so
//! the panel paints no selector row between the window's global header and
//! its list. The
//! trigger is an outlined box in the accent with a trailing chevron; the open
//! popover paints the artboard's filter strip, All row, and checkbox rows under
//! it, over the list.

use dioxus_native::prelude::*;

use crate::gui_core::GuiCollectionNoun;

use crate::bridge::frame::library::{
    ALL_KEY, GuiCollectionEntry, GuiCollections, GuiCollectionsFrame as _,
};
use crate::window::components::library_dropdown::LibraryDropdown;
use crate::window::components::popup::menu::MenuFilter;
use crate::window::components::popup::menu::entry::{MenuEntry, MenuFlag, MenuMark, chosen_flags};
use crate::window::library::list::filter_match;
use crate::window::library::state::LibraryState;

/// The props of the collection dropdown: the destination's carried collections
/// frame alone (design D6), so a panel repaint never clones the list's rows for
/// the dropdown.
#[derive(Props, Debug, Clone, PartialEq)]
pub struct LibraryCollectionDropdownProps {
    /// The carried collections frame: the destination the commands name, All,
    /// every collection in catalog order with its checked flag, and the noun
    /// the trigger reads.
    pub collections: GuiCollections,
}

/// The entries the open dropdown paints under `filter` (design D7): the
/// collections whose name matches by the Library filter's rule.
fn matching_entries<'a>(
    collections: &'a GuiCollections,
    filter: &str,
) -> Vec<&'a GuiCollectionEntry> {
    collections
        .entries
        .iter()
        .filter(|entry| filter_match(&entry.name, filter))
        .collect()
}

/// The filter strip's placeholder (design D6): the destination's noun in the
/// singular, as the artboard's "Find a category" names the frame's
/// "categories".
fn placeholder_for(noun: GuiCollectionNoun) -> &'static str {
    match noun {
        GuiCollectionNoun::Groups => "Find a group",
        GuiCollectionNoun::Shows => "Find a show",
        GuiCollectionNoun::Subscriptions => "Find a subscription",
        GuiCollectionNoun::Folders => "Find a folder",
    }
}

/// The collection rows the open menu paints, the All row first: the shared
/// dropdown's checkbox row, so this destination adds no paint of its own.
fn rows(collections: &GuiCollections, filter: &str) -> Vec<MenuEntry> {
    let mark_attrs = vec![Attribute::new(
        "data-library-collections-checkbox",
        "",
        None,
        false,
    )];
    let mut rows = vec![MenuEntry {
        label: "All".to_owned(),
        key: Some(ALL_KEY.to_owned()),
        mark: Some(MenuMark::Checkbox(collections.all)),
        mark_attrs: mark_attrs.clone(),
        flags: {
            let mut flags = vec![MenuFlag::SpaceBelow];
            if collections.all {
                flags.push(MenuFlag::Chosen);
            }
            flags
        },
        attrs: vec![
            Attribute::new("data-library-collections-row", ALL_KEY, None, false),
            Attribute::new("data-library-collections-all", "", None, false),
        ],
        ..MenuEntry::default()
    }];
    rows.extend(
        matching_entries(collections, filter)
            .into_iter()
            .map(|entry| MenuEntry {
                label: entry.name.clone(),
                key: Some(entry.key.clone()),
                mark: Some(MenuMark::Checkbox(entry.checked)),
                mark_attrs: mark_attrs.clone(),
                flags: chosen_flags(entry.checked),
                attrs: vec![Attribute::new(
                    "data-library-collections-row",
                    entry.key.clone(),
                    None,
                    false,
                )],
                ..MenuEntry::default()
            }),
    );
    rows
}

/// The collection dropdown: the shared trigger and popover over one carried
/// collections frame.
#[component]
pub fn LibraryCollectionDropdown(props: LibraryCollectionDropdownProps) -> Element {
    let library = consume_context::<LibraryState>();
    let collections = props.collections;
    let ui = library.ui.cloned();
    let open = ui.collections.is_open();
    let filter = ui.collections.filter().to_owned();
    let label = collections.label();
    let placeholder = placeholder_for(collections.noun);
    let entries = if open {
        rows(&collections, &filter)
    } else {
        Vec::new()
    };

    let toggle_library = library.clone();
    let on_toggle = Callback::new(move |()| toggle_library.toggle_collections_dropdown());
    let inside_library = library.clone();
    let on_inside_press = Callback::new(move |()| inside_library.close_library_row_menu());
    let filter_library = library.clone();
    let on_filter = Callback::new(move |text: String| filter_library.set_collections_filter(text));
    let filter = open.then(|| MenuFilter {
        value: filter.clone(),
        placeholder: Some(placeholder.to_owned()),
        on_input: on_filter,
        attrs: vec![Attribute::new(
            "data-library-collections-filter",
            "",
            None,
            false,
        )],
    });
    let target = collections.target.clone();
    let on_select = Callback::new(move |key: String| {
        library.press_collection_target(&target, &key);
    });

    rsx! {
        LibraryDropdown {
            label,
            open,
            entries,
            aria_label: "Collections",
            trigger_attr: "data-library-collections-trigger",
            menu_attr: "data-library-collections-menu",
            filter,
            on_toggle,
            on_select,
            on_inside_press,
        }
    }
}
