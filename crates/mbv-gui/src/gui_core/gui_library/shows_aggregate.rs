//! The GUI's aggregate TV Shows member root loads (change `aggregate-libraries`
//! design D4, task 5.2): a Shows destination whose members aggregate settles
//! each checked member's All series root through the core's own library-open
//! intents, so the union projection of task 5.3 can read every member's root
//! level without a parallel load per member.
//!
//! The member's root lives in the core's `nav_stack`, unlike a plain Emby
//! library's GUI root store, so the load runs the same activation and All-mode
//! path the single Shows destination runs (`load_shows_root`). One member per
//! pass keeps each member's own root load alone.

use mbv_client_core::App;

use crate::gui_core::gui_client_state::GuiClientState;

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
