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
use crate::bridge::intent::{GuiListAct, GuiListIntent};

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
        self.send.call(GuiListIntent {
            list: self.list.clone(),
            act,
        });
    }

    /// The core's row key for one of the level's keys.
    #[must_use]
    pub fn row_key(&self, key: Key) -> GuiRowKey {
        self.key.call(key)
    }
}
