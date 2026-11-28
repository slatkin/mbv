//! Where a list level sends its acts (design D2, D7): one callback that carries
//! a whole [`GuiListIntent`] to the core, and one that names the core's row key
//! for a level's own row.
//!
//! The sink stamps the list instance into every intent, so a level never names
//! its list at a call site, and the row callback is the level's single place
//! that maps its key — a `GuiRowKey`, a `QueueSlotId`, a workspace row — to the
//! key a [`GuiListAct`] carries. A level builds one sink per paint and paints
//! its rows from it.

use dioxus_native::prelude::Callback;

use crate::bridge::frame::list::{GuiListId, GuiRowKey};
use crate::bridge::intent::{GuiListAct, GuiListIntent, GuiPressMode};

/// Where a list level's acts go (design D2, D7).
#[derive(Debug)]
pub struct ListSink<Key> {
    /// The list instance every act belongs to.
    list: GuiListId,
    /// Send one act for this list to the core.
    send: Callback<GuiListIntent>,
    /// The core's row key for one of the level's keys.
    key: Callback<Key, GuiRowKey>,
}

impl<Key> Clone for ListSink<Key> {
    fn clone(&self) -> Self {
        Self {
            list: self.list.clone(),
            send: self.send,
            key: self.key,
        }
    }
}

impl<Key: 'static> ListSink<Key> {
    /// The sink of one list instance: its identity, where its intents go, and
    /// how its own keys name the core's rows.
    #[must_use]
    pub fn new(
        list: GuiListId,
        send: Callback<GuiListIntent>,
        key: Callback<Key, GuiRowKey>,
    ) -> Self {
        Self { list, send, key }
    }

    /// The list instance every act belongs to.
    #[must_use]
    pub fn list(&self) -> &GuiListId {
        &self.list
    }

    /// Send one act for this list to the core.
    pub fn send(&self, act: GuiListAct) {
        self.send.call(GuiListIntent::new(self.list.clone(), act));
    }

    /// The core's row key for one of the level's keys.
    #[must_use]
    pub fn row_key(&self, key: Key) -> GuiRowKey {
        self.key.call(key)
    }

    /// The sink with the level's key mapping already applied: the row host
    /// names a core row, so it sends acts through this sender and never sees
    /// the level's key type.
    #[must_use]
    pub(super) fn sender(&self) -> RowSender {
        RowSender {
            list: self.list.clone(),
            send: self.send,
        }
    }
}

/// The list's intent sink without its key mapping (design D2, D7): what the
/// row host sends through, because the shell maps the level's key to a
/// [`GuiRowKey`] before the row paints.
#[derive(Debug, Clone, PartialEq)]
pub struct RowSender {
    /// The list instance every act belongs to.
    list: GuiListId,
    /// Send one act for this list to the core.
    send: Callback<GuiListIntent>,
}

impl RowSender {
    /// Send one act for this row's list to the core.
    pub(super) fn send(&self, act: GuiListAct) {
        self.send.call(GuiListIntent::new(self.list.clone(), act));
    }

    /// Send a press on one row, with the selection its click requests (design
    /// D7): the row host derives the mode from the click's modifiers.
    pub(super) fn send_press(&self, key: GuiRowKey, press: GuiPressMode) {
        self.send.call(GuiListIntent {
            list: self.list.clone(),
            act: GuiListAct::Press(key),
            press,
        });
    }
}
