//! The Snapcast mark's painted structure (design D9 of
//! `add-snapcast-service`): one `path` in the svg, the traced disc with its
//! speaker and waves cut out. The mark paints its brand fill, so the component
//! asks the theme nothing: the test mounts it in a headless document and reads
//! the svg tree Blitz holds. No window opens, and nothing reaches the core.

use blitz_dom::{Document as _, local_name};
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};

use super::{SNAPCAST_PATH, ServiceMark, ServiceMarkIcon};

/// A document whose root mounts the Snapcast mark.
fn mounted() -> DioxusDocument {
    let mut doc = DioxusDocument::new(
        VirtualDom::new(|| rsx! { ServiceMarkIcon { mark: ServiceMark::Snapcast } }),
        DocumentConfig::default(),
    );
    doc.initial_build();
    doc
}

/// Contract (design D9): the Snapcast mark paints as one path element, so the
/// disc and everything cut out of it are a single shape, and that shape is the
/// traced path.
#[test]
fn the_snapcast_mark_paints_one_path() {
    let doc = mounted();
    let dom = doc.inner();
    let paths = dom
        .query_selector_all("svg path")
        .expect("the selector is valid");
    assert_eq!(paths.len(), 1, "the mark did not paint exactly one path");
    let path = dom.get_node(paths[0]).expect("the path is in the document");
    assert_eq!(path.attr(local_name!("d")), Some(SNAPCAST_PATH));
}
