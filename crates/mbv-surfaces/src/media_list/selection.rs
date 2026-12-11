//! Mark (multi-selection) mechanics of the canonical media-list owner.

use super::MediaList;

impl<Target: Clone + Eq> MediaList<Target> {
    /// Toggle one target's mark and freeze the resulting explicit set: a Ctrl
    /// press marks exactly the row it names — never a row the cursor happens to
    /// rest on — and unmarks it on the next press. The toggled row becomes the
    /// anchor the Shift press extends from.
    pub fn toggle_selection(&mut self, target: &Target) {
        if !self.multi_selection.remove(target) && self.position_of(target).is_some() {
            self.multi_selection.add(target.clone());
        }
        if self.multi_selection.is_empty() {
            self.clear_selection();
            return;
        }
        self.selection_anchor = Some(target.clone());
        self.frozen_selection = self.multi_selection.targets().to_vec();
        self.live_range = false;
    }

    /// Extend the anchored range, unioning it with the frozen selection.
    pub fn extend_selection_to(&mut self, target: &Target) {
        let Some(end) = self.position_of(target) else {
            return;
        };
        let anchor = self
            .selection_anchor
            .clone()
            .or_else(|| self.selected_target().cloned())
            .unwrap_or_else(|| target.clone());
        let Some(start) = self.position_of(&anchor) else {
            self.selection_anchor = Some(target.clone());
            self.multi_selection.set_targets([target.clone()]);
            return;
        };
        let (lo, hi) = if start <= end {
            (start, end)
        } else {
            (end, start)
        };
        let selected: Vec<Target> = self
            .selectable
            .iter()
            .enumerate()
            .filter_map(|(index, &row)| {
                let candidate = self.rows[row].selectable_target()?;
                (self.frozen_selection.iter().any(|item| item == candidate)
                    || (lo..=hi).contains(&index))
                .then(|| candidate.clone())
            })
            .collect();
        self.multi_selection.set_targets(selected);
        self.selection_anchor = Some(anchor);
    }

    /// Replace the marks with exactly `targets`, the rows a drag box crossed:
    /// the box is the whole selection, so no earlier mark survives it, and the
    /// cursor stays where it was because a box picks rows and moves nothing.
    /// The box's first row anchors the next Shift press, and a target the list
    /// no longer paints is no mark.
    pub fn set_selection(&mut self, targets: &[Target]) {
        let selected: Vec<Target> = self
            .selectable
            .iter()
            .filter_map(|&row| self.rows[row].selectable_target().cloned())
            .filter(|target| targets.contains(target))
            .collect();
        self.selection_anchor = selected.first().cloned();
        self.frozen_selection.clone_from(&selected);
        self.multi_selection.set_targets(selected);
        self.live_range = false;
    }

    /// Multi-select every selectable row in display order (Ctrl+A), freezing
    /// the full set: the cursor stays, `Esc` clears, `Space` toggles one row.
    pub fn select_all(&mut self) {
        let selected: Vec<Target> = self
            .selectable
            .iter()
            .filter_map(|&row| self.rows[row].selectable_target().cloned())
            .collect();
        self.selection_anchor = self.selected_target().cloned();
        self.multi_selection.set_targets(selected.clone());
        self.frozen_selection = selected;
        self.live_range = false;
    }

    /// Exit Visual mode and discard all selected targets.
    pub fn clear_selection(&mut self) {
        self.multi_selection.clear();
        self.frozen_selection.clear();
        self.selection_anchor = None;
        self.live_range = false;
    }
}

#[cfg(test)]
mod tests {
    use super::super::MediaList;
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

    /// The two mark tests that read the private `selection_anchor` stay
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
        assert_eq!(list.selection_anchor.as_ref(), Some(&2));
    }

    #[test]
    fn refresh_keeps_the_anchor_while_it_paints_and_reanchors_the_cursor() {
        let mut list = list();
        list.select_target(&3);
        list.toggle_selection(&6);
        list.set_content(vec![item(2), item(4), item(6), item(7)]);
        assert_eq!(list.multi_selection(), &[6]);
        assert_eq!(list.selected_target(), Some(&2));
        assert_eq!(list.selection_anchor.as_ref(), Some(&6));
    }

    fn list() -> MediaList<u8> {
        let mut list = MediaList::new();
        list.set_content((1..=8).map(item).collect());
        list
    }
}
