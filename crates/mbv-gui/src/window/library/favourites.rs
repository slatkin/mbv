//! The Favourites view's carried list part (emby-favourites design D6, D7): the
//! favourites frame the destination's list part holds, and the destination it
//! belongs to.
//!
//! The list paints through LIBRARY LIST (`gui-component-architecture` tasks
//! 6.4b, 6.4c), so its scroll, filter, pick, and rows are the window's list
//! state keyed by the frame's own id (design D11), and its acts resolve in the
//! core (design D7). Nothing here holds a second copy of them: the All lists,
//! their selection, and their scroll belong to their own stores and are never
//! edited here, so pressing All finds them as they were.

use crate::bridge::frame::library::{GuiDestinationList, GuiFavouritesList, GuiLibraryList};

/// The Favourites list part the carried list section holds (design D6): `None`
/// while the active destination's view is not Favourites. A Grouped Music
/// destination paints no favourites list (design D11), so it carries none.
#[must_use]
pub fn favourites_part(list: Option<&GuiLibraryList>) -> Option<&GuiFavouritesList> {
    match list.map(|list| &list.destination) {
        Some(GuiDestinationList::Shows(destination)) => destination.favourites.as_ref(),
        Some(GuiDestinationList::Emby(destination)) => destination.favourites.as_ref(),
        Some(
            GuiDestinationList::Music(_)
            | GuiDestinationList::Home(_)
            | GuiDestinationList::Audiobooks(_)
            | GuiDestinationList::Podcasts(_)
            | GuiDestinationList::Feeds(_),
        )
        | None => None,
    }
}
