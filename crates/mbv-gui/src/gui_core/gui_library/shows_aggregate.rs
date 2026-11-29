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

use super::request::GuiSectionRequest;
use crate::gui_core::gui_client_state::GuiClientState;

/// The library ids whose New and Upcoming shelves the destination presents
/// (design D4, task 5.3): an aggregate destination's checked members, or
/// `None` for a single library, whose shelves keep the every-library merged
/// list they have always shown. It reads only the core's catalog and the
/// destination's stored set, so the projection, the Hero, and the row commands
/// share it.
pub(in crate::gui_core::gui_library) fn shelf_library_ids(
    app: &App,
    gui: &GuiClientState,
    lib_idx: usize,
) -> Option<Vec<String>> {
    super::emby_aggregate::is_member_aggregate(app, lib_idx).then(|| {
        super::emby_aggregate::checked_members(app, gui, lib_idx)
            .into_iter()
            .filter_map(|member| app.emby_library_id(member).map(str::to_string))
            .collect()
    })
}

/// Whether `library_id` is one of the destination's shelf members (design D4):
/// every library for a single destination, and only the checked members for an
/// aggregate.
pub(in crate::gui_core::gui_library) fn shelf_holds(
    shelf: Option<&[String]>,
    library_id: &str,
) -> bool {
    shelf.is_none_or(|ids| ids.iter().any(|id| id == library_id))
}

/// Whether the New list has not landed (design D9, D4): a single
/// destination's own New fetch, or an aggregate destination's every checked
/// member's shelf. A checked member whose shelf has not landed keeps the union
/// loading; an unchecked member's state never holds it back.
pub(in crate::gui_core::gui_library) fn shelf_new_loading(
    app: &App,
    gui: &GuiClientState,
    lib_idx: usize,
) -> bool {
    match shelf_library_ids(app, gui, lib_idx) {
        None => app.emby_library_id(lib_idx).is_some_and(|library_id| {
            !gui.shows_new
                .get(library_id)
                .is_some_and(GuiSectionRequest::is_landed)
        }),
        Some(ids) => ids.iter().any(|library_id| {
            !gui.shows_new
                .get(library_id)
                .is_some_and(GuiSectionRequest::is_landed)
        }),
    }
}

/// Start the next checked member's All series root load (design D4, task 5.2):
/// the first checked member whose root the GUI's one view mode has not settled
/// yet takes the activation and All-mode load the single Shows destination
/// runs, so the member's series list lands in its own nav stack. All means
/// every member and a checked set only its members.
///
/// The step is its own load-once guard, because the root check reads the
/// core's settled All mode rather than a per-member mark: a member whose root
/// rests in All — loaded, loading, or failed — is never asked again, so one
/// member's state neither blocks nor re-asks another. One member starts per
/// pass, in catalog order, so two member roots never load together. Returns
/// whether a member's load started.
pub(in crate::gui_core::gui_library) fn ensure_checked_member_root(
    app: &mut App,
    gui: &GuiClientState,
    lead: usize,
) -> bool {
    let Some(member) = super::emby_aggregate::checked_members(app, gui, lead)
        .into_iter()
        .find(|member| super::shows_projection::shows_root_needs_load(app, *member))
    else {
        return false;
    };
    super::tv::load_shows_root(app, member);
    true
}
