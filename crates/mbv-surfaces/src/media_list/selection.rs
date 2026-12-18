//! Mark (multi-selection) mechanics of the canonical media-list owner.

use std::hash::Hash;

use super::MediaList;

impl<Target: Clone + Eq + Hash> MediaList<Target> {
    /// Toggle one target's mark and freeze the resulting explicit set: a Ctrl
    /// press marks exactly the row it names — never a row the cursor happens to
    /// rest on — and unmarks it on the next press. The toggled row becomes the
    /// anchor the Shift press extends from.
    pub fn toggle_selection(&mut self, target: &Target) {
        let order = self.selectable_order();
        self.marks.toggle(target, &order);
        self.live_range = false;
    }

    /// Extend the anchored range, unioning it with the frozen selection.
    pub fn extend_selection_to(&mut self, target: &Target) {
        let order = self.selectable_order();
        let fallback = self.selected_target().cloned();
        self.marks.extend_to(target, &order, fallback.as_ref());
    }

    /// Replace the marks with exactly `targets`, the rows a drag box crossed:
    /// the box is the whole selection, so no earlier mark survives it, and the
    /// cursor stays where it was because a box picks rows and moves nothing.
    /// The box's first row anchors the next Shift press, and a target the list
    /// no longer paints is no mark.
    pub fn set_selection(&mut self, targets: &[Target]) {
        let order = self.selectable_order();
        self.marks.set(targets, &order);
        self.live_range = false;
    }

    /// Multi-select every selectable row in display order (Ctrl+A), freezing
    /// the full set: the cursor stays and anchors the next Shift press, `Esc`
    /// clears, `Space` toggles one row.
    pub fn select_all(&mut self) {
        let order = self.selectable_order();
        let cursor = self.selected_target().cloned();
        self.marks.set_all(&order, cursor.as_ref());
        self.live_range = false;
    }

    /// Exit Visual mode and discard all selected targets.
    pub fn clear_selection(&mut self) {
        self.marks.clear();
        self.live_range = false;
    }
}

#[cfg(test)]
mod tests {
    use super::super::{MediaList, MediaListOperation, RowIntent};
    use mbv_ui_model::media_list::{MediaKind, MediaListRow, MediaSemanticState};

    fn item(target: u8) -> MediaListRow<u8> {
        MediaListRow::Item {
            target,
            primary: target.to_string(),
            secondary: None,
            trailing: None,
            duration: None,
            kind: MediaKind::Media,
            semantic_state: MediaSemanticState::Ordinary,
        }
    }

    /// The two mark tests that read the private anchor stay
    /// `src` tests beside the mark mechanics they own; their assertions are
    /// unchanged from the `mbv-components` home. The pointer-input mapping
    /// they exercised there (`into_operation`) stayed with the TUI adapter,
    /// so the moved halves construct the target-resolved operation directly.
    #[test]
    fn refresh_keeps_surviving_multi_selection_and_reanchors_vanished_anchor() {
        let mut list = list();
        list.select_target(&3);
        list.toggle_selection(&5);
        list.toggle_selection(&7);
        assert_eq!(list.multi_selection(), &[5, 7]);

        list.set_content(vec![item(2), item(5), item(8)]);
        assert_eq!(list.multi_selection(), &[5]);
        assert_eq!(list.selected_target(), Some(&2));
        assert_eq!(list.marks.anchor(), Some(&2));
    }

    #[test]
    fn refresh_keeps_the_anchor_while_it_paints_and_reanchors_the_cursor() {
        let mut list = list();
        list.select_target(&3);
        list.toggle_selection(&6);
        list.set_content(vec![item(2), item(4), item(6), item(7)]);
        assert_eq!(list.multi_selection(), &[6]);
        assert_eq!(list.selected_target(), Some(&2));
        assert_eq!(list.marks.anchor(), Some(&6));
    }

    /// Contract (spec `media-list-multi-select`, "Context menu acts on the
    /// whole multi-selection"): a right press on a row the marks hold keeps
    /// every mark, so the menu it opens covers the whole set, and a right press
    /// outside them clears the set and names the pressed row alone.
    #[test]
    fn a_context_press_keeps_the_marks_that_hold_the_row() {
        let mut list = list();
        list.toggle_selection(&4);
        list.toggle_selection(&6);

        let inside = list.delegate_operation(MediaListOperation::Context(6));
        assert_eq!(
            inside.external_intent,
            Some(RowIntent::ContextSelection(vec![4, 6]))
        );

        let outside = list.delegate_operation(MediaListOperation::Context(3));
        assert_eq!(outside.external_intent, Some(RowIntent::Context(3)));
        assert_eq!(list.multi_selection(), &[] as &[u8]);
    }

    fn list() -> MediaList<u8> {
        let mut list = MediaList::new();
        list.set_content((1..=8).map(item).collect());
        list
    }
}
