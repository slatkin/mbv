//! The brand marks' painted structure (design D9 of `add-snapcast-service`;
//! task 8.5 of `add-subsonic-service`): each brand mark paints one `path` in
//! the svg, so everything it carries is a single shape. The marks paint their
//! brand fill, so the component asks the theme nothing: the test mounts it in a
//! headless document and reads the svg tree Blitz holds. No window opens, and
//! nothing reaches the core.

use blitz_dom::{Document as _, local_name};
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};
use rstest::rstest;

use super::{SNAPCAST_PATH, SUBSONIC_PATH, ServiceMark, ServiceMarkIcon};

/// A document whose root mounts the `mark`.
fn mounted(mark: ServiceMark) -> DioxusDocument {
    let mut doc = DioxusDocument::new(
        VirtualDom::new_with_props(|mark: ServiceMark| rsx! { ServiceMarkIcon { mark } }, mark),
        DocumentConfig::default(),
    );
    doc.initial_build();
    doc
}

/// Contract (design D9 of `add-snapcast-service`: the Snapcast mark is one path
/// element, so the disc and everything cut out of it are a single shape; task
/// 8.5 of `add-subsonic-service`: the Subsonic mark is one path too): the mark
/// paints exactly one path, and that path is the mark's own.
#[rstest]
#[case::snapcast(ServiceMark::Snapcast, SNAPCAST_PATH)]
#[case::subsonic(ServiceMark::Subsonic, SUBSONIC_PATH)]
fn a_brand_mark_paints_one_path(#[case] mark: ServiceMark, #[case] path: &str) {
    let doc = mounted(mark);
    let dom = doc.inner();
    let paths = dom
        .query_selector_all("svg path")
        .expect("the selector is valid");
    assert_eq!(paths.len(), 1, "the mark did not paint exactly one path");
    let node = dom.get_node(paths[0]).expect("the path is in the document");
    assert_eq!(node.attr(local_name!("d")), Some(path));
}
