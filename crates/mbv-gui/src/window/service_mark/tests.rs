//! The brand marks' painted structure (design D9 of `add-snapcast-service`;
//! task 8.5 of `add-subsonic-service`): each brand mark paints one `path` in
//! the svg, so everything it carries is a single shape, and the Search scope's
//! mark (design D5 of `expand-global-search-services`) paints the same glyph
//! with no `data-library-list-mark`. The marks paint their brand fill, so the
//! component asks the theme nothing: the test mounts it in a headless document
//! and reads the svg tree Blitz holds. No window opens, and nothing reaches the
//! core.

use blitz_dom::{Document as _, local_name};
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};
use mbv_ui_model::search_sidebar::SearchService;
use rstest::rstest;

use super::{
    SNAPCAST_PATH, SUBSONIC_PATH, SearchServiceMark, ServiceMark, ServiceMarkIcon,
    search_service_mark,
};

/// A document whose root mounts the `mark`.
fn mounted(mark: ServiceMark) -> DioxusDocument {
    let mut doc = DioxusDocument::new(
        VirtualDom::new_with_props(|mark: ServiceMark| rsx! { ServiceMarkIcon { mark } }, mark),
        DocumentConfig::default(),
    );
    doc.initial_build();
    doc
}

/// A document whose root mounts the Search scope's mark for `mark`.
fn scope_mounted(mark: ServiceMark) -> DioxusDocument {
    let mut doc = DioxusDocument::new(
        VirtualDom::new_with_props(
            |mark: ServiceMark| rsx! { SearchServiceMark { mark } },
            mark,
        ),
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

/// Contract (design D5 of `expand-global-search-services`): the Search scope
/// paints each Service's own mark, and Feeds the generic RSS lockup while the
/// row's label stays the Service name.
#[rstest]
#[case::emby(SearchService::Emby, ServiceMark::Emby)]
#[case::audiobookshelf(SearchService::Audiobookshelf, ServiceMark::Audiobookshelf)]
#[case::subsonic(SearchService::Subsonic, ServiceMark::Subsonic)]
#[case::feeds(SearchService::Feeds, ServiceMark::Rss)]
fn a_search_service_paints_its_own_mark(#[case] service: SearchService, #[case] mark: ServiceMark) {
    assert_eq!(search_service_mark(service), mark);
}

/// Contract (design D5 of `expand-global-search-services`): the Search scope's
/// mark carries no `data-library-list-mark`, so a Library header mark query
/// keeps naming the header's own mark.
#[rstest]
#[case::emby(ServiceMark::Emby)]
#[case::feeds(ServiceMark::Rss)]
fn a_search_scope_mark_carries_no_header_hook(#[case] mark: ServiceMark) {
    let doc = scope_mounted(mark);
    let dom = doc.inner();
    let hooks = dom
        .query_selector_all("[data-library-list-mark]")
        .expect("the selector is valid");
    assert_eq!(hooks.len(), 0, "the scope mark carried the header's hook");
}
