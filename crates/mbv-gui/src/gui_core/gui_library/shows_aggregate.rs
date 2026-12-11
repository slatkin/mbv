//! The GUI's aggregate TV Shows member scoping (change `aggregate-libraries`
//! design D4, tasks 5.2 and 5.3): a Shows destination whose members aggregate
//! settles each checked member's All series root through the core's own
//! library-open intents, so the union projection of task 5.3 can read every
//! member's root level without a parallel load per member, and scopes the New
//! and Upcoming shelves to the checked members.
//!
//! The member's root lives in the core's `nav_stack`, unlike a plain Emby
//! library's GUI root store, so the load runs the same activation and All-mode
//! path the single Shows destination runs (`load_shows_root`). One member per
//! pass keeps each member's own root load alone.

use mbv_client_core::App;

use crate::gui_core::gui_client_state::GuiClientState;

/// The library ids whose New and Upcoming shelves the destination presents
/// (design D4, task 5.3): an aggregate destination's checked members, or
/// `None` for a single library, whose shelves keep the every-library merged
/// list they have always shown. It reads only the core's catalog and the
/// destination's stored set, so the projection, the Hero, and the row commands
/// share it.
pub(in crate::gui_core::gui_library) fn shelf_library_ids<'a>(
    app: &'a App,
    gui: &GuiClientState,
    lib_idx: usize,
) -> Option<Vec<&'a str>> {
    super::emby_aggregate::is_member_aggregate(app, lib_idx).then(|| {
        super::emby_aggregate::checked_members(app, gui, lib_idx)
            .into_iter()
            .filter_map(|member| app.emby_library_id(member))
            .collect()
    })
}

/// Whether `library_id` is one of the destination's shelf members (design D4):
/// every library for a single destination, and only the checked members for an
/// aggregate.
pub(in crate::gui_core::gui_library) fn shelf_holds(
    shelf: Option<&[&str]>,
    library_id: &str,
) -> bool {
    shelf.is_none_or(|ids| ids.contains(&library_id))
}
