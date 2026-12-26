//! A tree root's or category header's play, enqueue, and shuffle.

use mbv_client_core::{GroupMember, GroupVerb};
use mbv_ui_model::context_menu::{AudiobookshelfMenuTarget, ContextAction};

use super::GuiGroup;
use crate::gui_core::GuiCore;

impl GuiCore {
    pub(super) fn run_gui_group(&mut self, group: GuiGroup, verb: GroupVerb) {
        match group {
            GuiGroup::Movies { lib_idx, ids } => {
                let members = ids
                    .iter()
                    .filter_map(|id| {
                        super::emby_projection::emby_item(&self.app, &self.gui, lib_idx, id)
                    })
                    .map(|item| GroupMember::Item(Box::new(item)))
                    .collect();
                self.app.run_emby_group(lib_idx, members, verb);
            }
            GuiGroup::Folders { lib_idx, ids } => {
                let members = ids.into_iter().map(GroupMember::Folder).collect();
                self.app.run_emby_group(lib_idx, members, verb);
            }
            GuiGroup::Podcast { lib_idx, show_id } => {
                let targets = self
                    .app
                    .podcast_show_episodes_now(lib_idx, &show_id)
                    .into_iter()
                    .map(
                        |(library_item_id, episode_id)| AudiobookshelfMenuTarget::Episode {
                            library_item_id,
                            episode_id,
                        },
                    )
                    .collect();
                let action = match verb {
                    GroupVerb::Play => ContextAction::AudiobookshelfPlay(targets),
                    GroupVerb::Shuffle => ContextAction::AudiobookshelfShuffle(targets),
                    GroupVerb::Enqueue => ContextAction::AudiobookshelfEnqueue(targets),
                };
                self.app.execute_context_action(Some(action), None);
            }
        }
    }
}
