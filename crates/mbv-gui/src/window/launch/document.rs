//! The window's document: the root element the keyboard needs focused, and the
//! empty tree a moved-out view keeps in its place.

use super::*;

/// Give the root element the DOM focus back when it sits outside the window's
/// tree ([`ROOT_ELEMENT_ID`], D8).
///
/// The shell delivers a keydown to the document's focused node, and the
/// window's one `keydown` handler lives on the root. Blitz clears the focus
/// after a click that matches no text input, checkbox, radio, summary, label
/// or link (blitz-dom's `handle_click`'s `if !matched { clear_focus() }`) —
/// a press on a queue row is such a click — and the focus then lands on the
/// document's `<html>` element, which carries no Dioxus id: the keydown
/// reaches no handler and every key in the window is dead from the first row
/// click on (live run of `replace-tauri-with-blitz`). A focused node the
/// click removed (a closed search field) leaves the focus the same way. A
/// node inside the root — a text input a click landed on, a field a shortcut
/// armed — keeps the focus, so only the outside ones are answered here.
pub(super) fn restore_root_focus(document: &mut BaseDocument) {
    let Some(root) = document.get_element_by_id(ROOT_ELEMENT_ID) else {
        return;
    };
    if focus_within(document, root) {
        return;
    }
    document.set_focus_to(root);
}

/// Whether the document's focus sits inside `root`, the window's own tree: the
/// focused node or one of its ancestors is `root`. Focus on the document's
/// `<html>` (`NodeId` 2 in a document built by `blitz-dom`) is not inside it,
/// and neither is no focus at all.
pub(super) fn focus_within(document: &BaseDocument, root: blitz_dom::NodeId) -> bool {
    let mut candidate = document.get_focussed_node_id();
    while let Some(node) = candidate {
        if node == root {
            return true;
        }
        candidate = document.get_node(node).and_then(|node| node.parent);
    }
    false
}

/// The document a moved-out view keeps in its place until it drops (design D5,
/// step 2): an empty tree that nothing rebuilds.
pub(super) fn placeholder_document() -> DioxusDocument {
    DioxusDocument::new(VirtualDom::new(placeholder_app), DocumentConfig::default())
}

pub(super) fn placeholder_app() -> Element {
    rsx! {}
}
