//! The App's one event mailbox (design D1 of `event-driven-core-mailbox`).
//!
//! Every asynchronous event that a family of workers reports to `App` travels
//! through `AppInbox::rx`. A read moves the ready events to the back of
//! `deferred`, then takes the first event of the wanted kind. Events of one
//! kind keep their order, and an event of another kind is never dropped.

use crate::app::dispatch::session::service_startup::{
    AudiobookshelfCatalogCompletion, AudiobookshelfCompletion, AudiobookshelfMarkCompletion,
    Completion, FilesystemFolderCompletion, OpdsStartupCompletion, SubsonicStartupCompletion,
};
use crate::app::state::events::{LibEvent, SessionEvent};
use crate::app::state::library_fetch_events::LibraryFetchEvent;
use crate::app::state::service_setup::{ServiceSetupEvent, WorkerAnswer};
use crate::app::state::types::cast::CastEvent;
use mbv_audiobookshelf::socket::SocketEvent;
use mbv_ctrl::player::PlayerEvent;
use mbv_images::ImageFetchOutcome;
use mbv_remote_player::RemoteEvent;
use mbv_snapcast::SnapcastEvent;
use mbv_ui_model::feed_tab::FeedTabRefreshResult;
use mbv_ui_model::feeds_manage::FeedAddResult;
use mbv_ui_model::search_sidebar::GlobalSearchResponse;
use mbv_ws::WsEvent;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// The identity of one Owner link. A connect gives its reader thread a sink
/// that tags every event with this id, so `App` knows which link an event
/// came from. Ids are unique for the process.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LinkId(u64);

static NEXT_LINK_ID: AtomicU64 = AtomicU64::new(1);

impl LinkId {
    /// An id no other link in this process has.
    #[must_use]
    pub fn fresh() -> Self {
        Self(NEXT_LINK_ID.fetch_add(1, Ordering::Relaxed))
    }
}

/// An asynchronous event that reaches `App` through the mailbox.
///
/// The worker events carry the tag of the connection or worker start that
/// produced them. `App` ignores an event whose tag is no longer current.
pub(in crate::app) enum AppEvent {
    /// One event of an Owner link. `App` reads it only while `link` is live.
    Owner {
        link: LinkId,
        event: Box<RemoteEvent>,
    },
    Sessions(Box<SessionEvent>),
    Cast(CastEvent),
    NotifAction(String),
    Library(Box<LibEvent>),
    ClientLibraryFetch(Box<LibraryFetchEvent>),
    Search(GlobalSearchResponse),
    /// One Feeds tab subscription fetch, tagged with the fetch generation it
    /// started in.
    FeedTab {
        tag: u64,
        result: Box<FeedTabRefreshResult>,
    },
    FeedAdd(Box<FeedAddResult>),
    CardImage(String, ImageFetchOutcome),
    EmbyWs {
        tag: u64,
        event: WsEvent,
    },
    AudiobookshelfSocket {
        tag: u64,
        event: SocketEvent,
    },
    Snapcast {
        tag: u64,
        event: Box<SnapcastEvent>,
    },
    /// The answer of one one-shot setup or startup worker.
    ServiceSetup(ServiceSetupEvent),
}

/// A cloneable handle onto the mailbox. `send` returns `false` only when the
/// receiving `App` is gone.
#[derive(Clone, Debug)]
pub(in crate::app) struct AppEventSender {
    tx: mpsc::Sender<AppEvent>,
}

impl AppEventSender {
    pub(in crate::app) fn send(&self, event: AppEvent) -> bool {
        self.tx.send(event).is_ok()
    }
}

/// A sender for one family: it wraps each value in that family's `AppEvent`
/// variant, so a worker sends its own event type unchanged.
pub(in crate::app) struct FamilySender<T> {
    sender: AppEventSender,
    wrap: fn(T) -> AppEvent,
}

impl<T> Clone for FamilySender<T> {
    fn clone(&self) -> Self {
        Self {
            sender: self.sender.clone(),
            wrap: self.wrap,
        }
    }
}

impl<T> FamilySender<T> {
    pub(in crate::app) fn send(&self, event: T) -> bool {
        self.sender.send((self.wrap)(event))
    }
}

/// The receiving half of the mailbox, owned by `App`.
pub(in crate::app) struct AppInbox {
    tx: mpsc::Sender<AppEvent>,
    rx: mpsc::Receiver<AppEvent>,
    deferred: VecDeque<AppEvent>,
}

impl AppInbox {
    pub(in crate::app) fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            tx,
            rx,
            deferred: VecDeque::new(),
        }
    }

    pub(in crate::app) fn sender(&self) -> AppEventSender {
        AppEventSender {
            tx: self.tx.clone(),
        }
    }

    pub(in crate::app) fn sessions_sender(&self) -> FamilySender<SessionEvent> {
        FamilySender {
            sender: self.sender(),
            wrap: |event| AppEvent::Sessions(Box::new(event)),
        }
    }

    pub(in crate::app) fn cast_sender(&self) -> FamilySender<CastEvent> {
        FamilySender {
            sender: self.sender(),
            wrap: AppEvent::Cast,
        }
    }

    pub(in crate::app) fn notif_action_sender(&self) -> FamilySender<String> {
        FamilySender {
            sender: self.sender(),
            wrap: AppEvent::NotifAction,
        }
    }

    pub(in crate::app) fn library_sender(&self) -> FamilySender<LibEvent> {
        FamilySender {
            sender: self.sender(),
            wrap: |event| AppEvent::Library(Box::new(event)),
        }
    }

    pub(in crate::app) fn search_sender(&self) -> FamilySender<GlobalSearchResponse> {
        FamilySender {
            sender: self.sender(),
            wrap: AppEvent::Search,
        }
    }

    pub(in crate::app) fn feed_tab_sender(&self) -> FamilySender<(u64, FeedTabRefreshResult)> {
        FamilySender {
            sender: self.sender(),
            wrap: |(tag, result)| AppEvent::FeedTab {
                tag,
                result: Box::new(result),
            },
        }
    }

    pub(in crate::app) fn feed_add_sender(&self) -> FamilySender<FeedAddResult> {
        FamilySender {
            sender: self.sender(),
            wrap: |result| AppEvent::FeedAdd(Box::new(result)),
        }
    }

    pub(in crate::app) fn card_image_sender(&self) -> FamilySender<(String, ImageFetchOutcome)> {
        FamilySender {
            sender: self.sender(),
            wrap: |(key, outcome)| AppEvent::CardImage(key, outcome),
        }
    }

    pub(in crate::app) fn client_library_fetch_sender(&self) -> FamilySender<LibraryFetchEvent> {
        FamilySender {
            sender: self.sender(),
            wrap: |event| AppEvent::ClientLibraryFetch(Box::new(event)),
        }
    }

    /// The sink a connect gives its reader thread: every event goes into the
    /// mailbox tagged with `link`. It returns `false` once the App is gone.
    pub(in crate::app) fn owner_sink(
        &self,
        link: LinkId,
    ) -> impl Fn(RemoteEvent) -> bool + Send + 'static {
        let sender = self.sender();
        move |event| {
            sender.send(AppEvent::Owner {
                link,
                event: Box::new(event),
            })
        }
    }

    /// Remove every deferred event of `link`, so a closed probe link leaves
    /// nothing behind.
    pub(in crate::app) fn discard_link(&mut self, link: LinkId) {
        self.collect_ready();
        self.deferred.retain(|event| !is_owner_of(event, link));
    }

    /// The first Player event of `link` in `deferred`, in order, after ready
    /// events move there. An event [`discards`] accepts is removed when it is
    /// met; any other event keeps its place.
    pub(in crate::app) fn take_owner_player(
        &mut self,
        link: LinkId,
        live: &[LinkId],
    ) -> Option<PlayerEvent> {
        self.collect_ready();
        let mut index = 0;
        while index < self.deferred.len() {
            if discards(&self.deferred[index], live) {
                self.deferred.remove(index);
                continue;
            }
            let event = self.deferred.remove(index)?;
            match owner_player(event, link) {
                Ok(player) => return Some(player),
                Err(event) => {
                    self.deferred.insert(index, event);
                    index += 1;
                }
            }
        }
        None
    }

    /// How many events `deferred` holds now.
    pub(in crate::app) fn deferred_len(&self) -> usize {
        self.deferred.len()
    }

    /// Take the oldest deferred event.
    pub(in crate::app) fn pop_front(&mut self) -> Option<AppEvent> {
        self.deferred.pop_front()
    }

    /// Put an event back at the front of `deferred`: the oldest position.
    pub(in crate::app) fn push_front(&mut self, event: AppEvent) {
        self.deferred.push_front(event);
    }

    /// Put an event at the back of `deferred`: the newest position.
    pub(in crate::app) fn push_back(&mut self, event: AppEvent) {
        self.deferred.push_back(event);
    }

    /// Wait up to `timeout` for the next event on `rx`, without moving any
    /// other event: the caller decides where each one goes.
    pub(in crate::app) fn recv_timeout(
        &mut self,
        timeout: Duration,
    ) -> Result<AppEvent, mpsc::RecvTimeoutError> {
        self.rx.recv_timeout(timeout)
    }

    /// The next Sessions event. Ready events move to `deferred` first.
    pub(in crate::app) fn next_session(&mut self) -> Option<SessionEvent> {
        self.collect_ready();
        self.take_deferred(session)
    }

    /// The next cast event. Ready events move to `deferred` first.
    pub(in crate::app) fn next_cast(&mut self) -> Option<CastEvent> {
        self.collect_ready();
        self.take_deferred(cast)
    }

    /// The next notification action. Ready events move to `deferred` first.
    pub(in crate::app) fn next_notif_action(&mut self) -> Option<String> {
        self.collect_ready();
        self.take_deferred(notif_action)
    }

    /// The next library event. Ready events move to `deferred` first.
    pub(in crate::app) fn next_library(&mut self) -> Option<LibEvent> {
        self.collect_ready();
        self.take_deferred(library)
    }

    /// The next Search result. Ready events move to `deferred` first.
    pub(in crate::app) fn next_search(&mut self) -> Option<GlobalSearchResponse> {
        self.collect_ready();
        self.take_deferred(search)
    }

    /// The next Feeds tab result with its generation tag. Ready events move to `deferred` first.
    pub(in crate::app) fn next_feed_tab(&mut self) -> Option<(u64, FeedTabRefreshResult)> {
        self.collect_ready();
        self.take_deferred(feed_tab)
    }

    /// The next feed-add result. Ready events move to `deferred` first.
    pub(in crate::app) fn next_feed_add(&mut self) -> Option<FeedAddResult> {
        self.collect_ready();
        self.take_deferred(feed_add)
    }

    /// The next card-image completion. Ready events move to `deferred` first.
    pub(in crate::app) fn next_card_image(&mut self) -> Option<(String, ImageFetchOutcome)> {
        self.collect_ready();
        self.take_deferred(card_image)
    }

    /// The next Client-only library fetch result. Ready events move to `deferred` first.
    pub(in crate::app) fn next_client_library_fetch(&mut self) -> Option<LibraryFetchEvent> {
        self.collect_ready();
        self.take_deferred(client_library_fetch)
    }

    /// Wait at most `bound` for a Client-only library fetch result when none is
    /// ready: the bounded read a test uses, so a broken fetch fails instead of
    /// hanging.
    #[cfg(any(test, feature = "test"))]
    pub(in crate::app) fn recv_client_library_fetch_within(
        &mut self,
        bound: Duration,
    ) -> Option<LibraryFetchEvent> {
        self.next_client_library_fetch()
            .or_else(|| self.recv_within(bound, client_library_fetch))
    }

    /// The next Emby websocket event with its tag. Ready events move to `deferred` first.
    pub(in crate::app) fn next_emby_ws(&mut self) -> Option<(u64, WsEvent)> {
        self.collect_ready();
        self.take_deferred(emby_ws)
    }

    /// The next Audiobookshelf socket event with its tag. Ready events move to `deferred` first.
    pub(in crate::app) fn next_audiobookshelf_socket(&mut self) -> Option<(u64, SocketEvent)> {
        self.collect_ready();
        self.take_deferred(audiobookshelf_socket)
    }

    /// The next Snapcast worker event with its tag. Ready events move to `deferred` first.
    pub(in crate::app) fn next_snapcast(&mut self) -> Option<(u64, SnapcastEvent)> {
        self.collect_ready();
        self.take_deferred(snapcast)
    }

    /// The next Emby startup answer with its token. Ready events move to `deferred` first.
    pub(in crate::app) fn next_emby_startup(&mut self) -> Option<(u64, WorkerAnswer<Completion>)> {
        self.next_service_setup(|event| {
            if let ServiceSetupEvent::EmbyStartup(token, answer) = event {
                Ok((token, *answer))
            } else {
                Err(event)
            }
        })
    }

    /// The next Emby account-name answer with its token. Ready events move to `deferred` first.
    pub(in crate::app) fn next_emby_account_name(
        &mut self,
    ) -> Option<(u64, WorkerAnswer<Option<String>>)> {
        self.next_service_setup(|event| {
            if let ServiceSetupEvent::EmbyAccountName(token, answer) = event {
                Ok((token, *answer))
            } else {
                Err(event)
            }
        })
    }

    /// The next Audiobookshelf startup answer with its token. Ready events move to `deferred` first.
    pub(in crate::app) fn next_audiobookshelf_startup(
        &mut self,
    ) -> Option<(u64, WorkerAnswer<AudiobookshelfCompletion>)> {
        self.next_service_setup(|event| {
            if let ServiceSetupEvent::AudiobookshelfStartup(token, answer) = event {
                Ok((token, *answer))
            } else {
                Err(event)
            }
        })
    }

    /// The next Audiobookshelf catalog answer with its token. Ready events move to `deferred` first.
    pub(in crate::app) fn next_audiobookshelf_catalog(
        &mut self,
    ) -> Option<(u64, WorkerAnswer<AudiobookshelfCatalogCompletion>)> {
        self.next_service_setup(|event| {
            if let ServiceSetupEvent::AudiobookshelfCatalog(token, answer) = event {
                Ok((token, *answer))
            } else {
                Err(event)
            }
        })
    }

    /// The next Audiobookshelf mark answer with its token. Ready events move to `deferred` first.
    pub(in crate::app) fn next_audiobookshelf_mark(
        &mut self,
    ) -> Option<(u64, WorkerAnswer<AudiobookshelfMarkCompletion>)> {
        self.next_service_setup(|event| {
            if let ServiceSetupEvent::AudiobookshelfMark(token, answer) = event {
                Ok((token, *answer))
            } else {
                Err(event)
            }
        })
    }

    /// The next Subsonic startup answer with its token. Ready events move to `deferred` first.
    pub(in crate::app) fn next_subsonic_startup(
        &mut self,
    ) -> Option<(u64, WorkerAnswer<SubsonicStartupCompletion>)> {
        self.next_service_setup(|event| {
            if let ServiceSetupEvent::SubsonicStartup(token, answer) = event {
                Ok((token, *answer))
            } else {
                Err(event)
            }
        })
    }

    /// The next OPDS startup answer with its token. Ready events move to `deferred` first.
    pub(in crate::app) fn next_opds_startup(
        &mut self,
    ) -> Option<(u64, WorkerAnswer<OpdsStartupCompletion>)> {
        self.next_service_setup(|event| {
            if let ServiceSetupEvent::OpdsStartup(token, answer) = event {
                Ok((token, *answer))
            } else {
                Err(event)
            }
        })
    }

    /// The next Filesystem folder read answer with its token. Ready events move to `deferred` first.
    pub(in crate::app) fn next_filesystem_folder(
        &mut self,
    ) -> Option<(u64, WorkerAnswer<FilesystemFolderCompletion>)> {
        self.next_service_setup(|event| {
            if let ServiceSetupEvent::FilesystemFolder(token, answer) = event {
                Ok((token, *answer))
            } else {
                Err(event)
            }
        })
    }

    /// The first Sessions event already in `deferred`, without reading `rx`.
    pub(in crate::app) fn take_deferred_session(&mut self) -> Option<SessionEvent> {
        self.take_deferred(session)
    }

    /// Wait up to `timeout` for the next Sessions event on `rx`. Events of
    /// other kinds that arrive meanwhile go to the back of `deferred`.
    pub(in crate::app) fn recv_session_timeout(
        &mut self,
        timeout: Duration,
    ) -> Option<SessionEvent> {
        self.recv_within(timeout, session)
    }

    /// The next library event, waiting at most `bound` when none is ready: the
    /// bounded read a test uses, so a broken fetch fails instead of hanging.
    pub(in crate::app) fn recv_library_within(&mut self, bound: Duration) -> Option<LibEvent> {
        self.next_library()
            .or_else(|| self.recv_within(bound, library))
    }

    /// Wait at most `bound` for a library event, and leave it at the front of
    /// `deferred` for the next read. Returns whether one landed.
    pub(in crate::app) fn wait_library_within(&mut self, bound: Duration) -> bool {
        let Some(event) = self.recv_library_within(bound) else {
            return false;
        };
        self.deferred.push_front(AppEvent::Library(Box::new(event)));
        true
    }

    /// Take the first deferred event that `extract` accepts. `extract` gives
    /// back the event it rejects, and that event keeps its place in
    /// `deferred`.
    fn take_deferred<T>(&mut self, extract: impl Fn(AppEvent) -> Result<T, AppEvent>) -> Option<T> {
        for index in 0..self.deferred.len() {
            let event = self.deferred.remove(index)?;
            match extract(event) {
                Ok(value) => return Some(value),
                Err(event) => self.deferred.insert(index, event),
            }
        }
        None
    }

    /// Wait up to `timeout` on `rx` for the first event that `extract`
    /// accepts. Events it rejects go to the back of `deferred`.
    fn recv_within<T>(
        &mut self,
        timeout: Duration,
        extract: fn(AppEvent) -> Result<T, AppEvent>,
    ) -> Option<T> {
        let deadline = Instant::now() + timeout;
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            match self.rx.recv_timeout(remaining) {
                Ok(event) => match extract(event) {
                    Ok(value) => return Some(value),
                    Err(other) => self.deferred.push_back(other),
                },
                Err(_) => return None,
            }
        }
    }

    /// The first one-shot worker answer that `extract` accepts. Ready events
    /// move to `deferred` first.
    fn next_service_setup<T>(
        &mut self,
        extract: fn(ServiceSetupEvent) -> Result<T, ServiceSetupEvent>,
    ) -> Option<T> {
        self.collect_ready();
        self.take_deferred(|event| {
            if let AppEvent::ServiceSetup(setup) = event {
                extract(setup).map_err(AppEvent::ServiceSetup)
            } else {
                Err(event)
            }
        })
    }

    /// Move every event ready on `rx` to the back of `deferred`, in arrival order.
    fn collect_ready(&mut self) {
        while let Ok(event) = self.rx.try_recv() {
            self.deferred.push_back(event);
        }
    }
}

/// Whether a read discards `event` when it meets it: a `StatusUpdated` (no
/// reader uses it yet), or an Owner event of a link that is not in `live`.
pub(in crate::app) fn discards(event: &AppEvent, live: &[LinkId]) -> bool {
    match event {
        AppEvent::Owner { event, .. } if matches!(event.as_ref(), RemoteEvent::StatusUpdated) => {
            true
        }
        AppEvent::Owner { link, .. } => !live.contains(link),
        _ => false,
    }
}

/// The Player event of `event` when it is an event of `link`; otherwise
/// `event` comes back unchanged.
pub(in crate::app) fn owner_player(event: AppEvent, link: LinkId) -> Result<PlayerEvent, AppEvent> {
    match event {
        AppEvent::Owner { link: owner, event } if owner == link => match *event {
            RemoteEvent::Player(player) => Ok(player),
            RemoteEvent::StatusUpdated => Err(AppEvent::Owner {
                link: owner,
                event: Box::new(RemoteEvent::StatusUpdated),
            }),
        },
        other => Err(other),
    }
}

/// An Owner event of `link` that carries `player`.
pub(in crate::app) fn owner_player_event(link: LinkId, player: PlayerEvent) -> AppEvent {
    AppEvent::Owner {
        link,
        event: Box::new(RemoteEvent::Player(player)),
    }
}

fn is_owner_of(event: &AppEvent, link: LinkId) -> bool {
    matches!(event, AppEvent::Owner { link: owner, .. } if *owner == link)
}

fn session(event: AppEvent) -> Result<SessionEvent, AppEvent> {
    if let AppEvent::Sessions(event) = event {
        Ok(*event)
    } else {
        Err(event)
    }
}

fn cast(event: AppEvent) -> Result<CastEvent, AppEvent> {
    if let AppEvent::Cast(event) = event {
        Ok(event)
    } else {
        Err(event)
    }
}

fn notif_action(event: AppEvent) -> Result<String, AppEvent> {
    if let AppEvent::NotifAction(action) = event {
        Ok(action)
    } else {
        Err(event)
    }
}

fn library(event: AppEvent) -> Result<LibEvent, AppEvent> {
    if let AppEvent::Library(event) = event {
        Ok(*event)
    } else {
        Err(event)
    }
}

fn search(event: AppEvent) -> Result<GlobalSearchResponse, AppEvent> {
    if let AppEvent::Search(response) = event {
        Ok(response)
    } else {
        Err(event)
    }
}

fn feed_tab(event: AppEvent) -> Result<(u64, FeedTabRefreshResult), AppEvent> {
    if let AppEvent::FeedTab { tag, result } = event {
        Ok((tag, *result))
    } else {
        Err(event)
    }
}

fn feed_add(event: AppEvent) -> Result<FeedAddResult, AppEvent> {
    if let AppEvent::FeedAdd(result) = event {
        Ok(*result)
    } else {
        Err(event)
    }
}

fn card_image(event: AppEvent) -> Result<(String, ImageFetchOutcome), AppEvent> {
    if let AppEvent::CardImage(key, outcome) = event {
        Ok((key, outcome))
    } else {
        Err(event)
    }
}

fn client_library_fetch(event: AppEvent) -> Result<LibraryFetchEvent, AppEvent> {
    if let AppEvent::ClientLibraryFetch(event) = event {
        Ok(*event)
    } else {
        Err(event)
    }
}

fn emby_ws(event: AppEvent) -> Result<(u64, WsEvent), AppEvent> {
    if let AppEvent::EmbyWs { tag, event } = event {
        Ok((tag, event))
    } else {
        Err(event)
    }
}

fn audiobookshelf_socket(event: AppEvent) -> Result<(u64, SocketEvent), AppEvent> {
    if let AppEvent::AudiobookshelfSocket { tag, event } = event {
        Ok((tag, event))
    } else {
        Err(event)
    }
}

fn snapcast(event: AppEvent) -> Result<(u64, SnapcastEvent), AppEvent> {
    if let AppEvent::Snapcast { tag, event } = event {
        Ok((tag, *event))
    } else {
        Err(event)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn taking_sessions_leaves_other_kinds_in_deferred_in_order() {
        let mut inbox = AppInbox::new();
        let sender = inbox.sender();
        sender.send(AppEvent::NotifAction("first".into()));
        sender.send(AppEvent::Sessions(Box::new(SessionEvent::Error(
            "one".into(),
        ))));
        sender.send(AppEvent::Cast(CastEvent::DiscoveryCompleted(Vec::new())));
        sender.send(AppEvent::Sessions(Box::new(SessionEvent::Error(
            "two".into(),
        ))));

        let taken = inbox.next_session();

        assert!(matches!(taken, Some(SessionEvent::Error(text)) if text == "one"));
        assert_eq!(inbox.deferred.len(), 3);
        assert!(matches!(&inbox.deferred[0], AppEvent::NotifAction(action) if action == "first"));
        assert!(matches!(&inbox.deferred[1], AppEvent::Cast(_)));
        assert!(matches!(
            &inbox.deferred[2],
            AppEvent::Sessions(event) if matches!(event.as_ref(), SessionEvent::Error(text) if text == "two")
        ));
    }
}
