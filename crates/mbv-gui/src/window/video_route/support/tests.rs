//! The offer's decision (`add-gui-inline-video` design D8): each fact that fails
//! the offer names itself, so the launch log says which one keeps the route
//! off.

use rstest::rstest;

use super::{Facts, Globals, Support, support};

#[rstest]
#[case::every_fact_holds(Some(Globals::Both), true, Support::Offered)]
#[case::no_compositor_globals(None, true, Support::NoGlobals)]
#[case::no_subcompositor(Some(Globals::NoSubcompositor), true, Support::NoSubcompositor)]
#[case::no_viewporter(Some(Globals::NoViewporter), true, Support::NoViewporter)]
#[case::opaque_surface(Some(Globals::Both), false, Support::OpaqueSurface)]
fn the_offer_names_the_fact_that_keeps_it_off(
    #[case] globals: Option<Globals>,
    #[case] pre_multiplied: bool,
    #[case] expected: Support,
) {
    let facts = Facts {
        globals,
        pre_multiplied,
    };
    assert_eq!(support(facts), expected);
}
