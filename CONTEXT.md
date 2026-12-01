# mbv

mbv is a media client for Emby, Audiobookshelf, and Feeds. It browses catalogs and plays media through a TUI Client or a GUI Client. Every local launch attaches to the per-user Owner process. That process is the only local Player-owner host. Stay-alive controls whether that process outlives its Clients.

## Services

Service:
One of the singleton media integrations in mbv. The three kinds are Emby, Audiobookshelf, and Feeds. Each kind exists at most one time in mbv. Feeds is always present, even with no subscriptions. The GUI Client's *Settings screen* labels its Services section "Sources". That is a UI label only: when the user says Source or Sources, they mean Service, and the code, the specs, and the TUI keep the name Service.
_Avoid_: account, provider, backend, Source (outside that one GUI label)

Remote Service:
An Emby or Audiobookshelf Service at a configured server. It uses its own Service credential for authorization.
_Avoid_: account, remote provider, backend

Service setup:
The act that establishes a Remote Service. It validates the server and the Service credential with success. mbv starts without Service setup.
_Avoid_: app login, account creation, onboarding

Service-independent startup:
The guarantee that mbv shows its TUI before any Remote Service authenticates. Each configured Remote Service starts on its own after the first frame. Failure of one Service does not delay another Service. Feeds needs no Remote Service.
_Avoid_: no-auth mode, offline mode, provider mode

Services view:
The Settings surface for Remote Service setup and feed subscriptions. mbv opens it at start when no Remote Service is configured and Feeds has no subscriptions.
_Avoid_: login screen, setup wizard, authentication gate

Service state:
The current availability of a Remote Service. The five values are Not configured, Connecting, Ready, Needs authentication, and Unavailable. Unavailable keeps stored credentials. Needs authentication means the Remote Service rejected the credentials.
_Avoid_: login state, account state, online status

Service replacement:
The change of a Remote Service to a different server. It invalidates queued and stored state that belongs only to the prior setup. It preserves unrelated state in mixed queues, for example Feed entries and items of another Service.
_Avoid_: reconnect, migration, account switch

Service removal:
The deletion of a Remote Service setup, credential, and local state. The Service returns to Not configured. Only state owned by that Service is purged. Queued and stored media of other Services remain.
_Avoid_: logout, disconnect, disable

Service credential:
A secret from Emby or Audiobookshelf that authorizes mbv to that Service. It belongs only to that Service. mbv stores it in a per-Service secret file with mode 0600. It never lives in `config.toml`.
_Avoid_: account credential, mbv token, control token

Control credential:
A secret owned by mbv. The Owner process uses it to admit Clients. It works apart from all Service credentials. It grants control access. It grants no identity and no login. Packaged mbvd does not use it. Unix-socket filesystem permissions and trusted-LAN reachability are its access boundaries (`ctrl-protocol` spec).
_Avoid_: Emby token, API key, login token

Service-owned state:
Local state with a remote-native identity that is valid only for one Remote Service setup. Repair of authentication preserves it. Replacement or removal of the Service invalidates only state owned by that Service. It preserves unrelated Services and Feeds.
_Avoid_: provider cache, account state

Setup generation:
A per-Service counter that rises in order. It guards late async setup completions. Every replace, retry, and setup attempt raises it. A completion applies only when its generation matches the current run.
_Avoid_: setup version, auth generation, connection ID

Service mark:
The brand mark that names a Service destination in the GUI Library list header, in place of a text title. An Emby destination shows the Emby mark. An Audiobookshelf destination shows the Audiobookshelf mark. On the Feeds tab, the mark is the Feed platform's mark when every checked FeedSubscription shares one, and the RSS mark in every other case. Home and the Playlists screen show a text title instead. It is not the Multi-selection *Mark*.
_Avoid_: Mark (that is Multi-selection membership), badge, logo

Owner admission / Service eligibility:
The rule by which a Player owner accepts a QueueItem into its Bound queue. It tests media kind, that is audio against video. It tests whether the required Remote Service setup and credential are loaded in that owner process. It tests whether ctrl peers negotiated transport for that item kind. Audio-only owners admit only the audio subset of a mixed submission. `daemon_admits` (`crates/mbv-daemon`) owns the per-Service rule.
_Avoid_: owner capability, queue capability, supported kinds

## Playback ownership

Player owner:
The one process on a machine that holds the audio device. It holds the Bound queue and the Service playback lifecycle. Exactly one exists per user at one time. Different owner kinds admit different Services.
_Avoid_: instance, master, host

Out-of-process owner:
A Player owner outside the terminal application process. The Owner process and packaged mbvd are examples. The client reaches it over ctrl. The term names the process that holds playback. It does not name the machine. The Owner process is always on this machine and counts as on this machine. Only TCP or Unix endpoints point elsewhere (`player-target-locality`).
_Avoid_: remote owner (bare), background owner, external player

Bare mode:
Retired term. Every local terminal launch is a Client of the Owner process.
_Avoid_: foreground mode, standalone, normal mode, Bare mode

Stay-alive:
The lifetime policy for the Owner process. It decides whether the Owner process outlives its Clients. When enabled, the Owner process is a background process. It remains after the last Client closes. When disabled, no background process or service exists. The Owner process is part of the running mbv app and ends with it.
_Avoid_: daemon mode, background mode, alive mode, persistent mode

Audio-only owner:
A Player owner started with `--audio-only`. Packaged mbvd ships in this form. It plays only audio. It never holds a video item. It accepts a mixed submission without the non-audio items. It refuses a fully non-audio submission. When a Client plays a video through an eligible ctrl attachment or a controlled Emby session, mbv prompts with the owner and the selection named. Confirmation stops the owner, ends the attachment, and plays locally. Decline changes nothing. The local Owner process is never audio-only. The shipped behavior is described in `openspec/changes/archive/2026-09-16-play-locally-when-owner-cannot`.
_Avoid_: audio daemon, headless audio owner, mbvd audio mode

Playback run:
The local mpv playback loop. One run exists per mpv invocation. A Player owner owns it. It differs from Session. Session is the Emby-tracked record and exists apart from mbv. It differs from an Audiobookshelf playback session. The owner canonical queue stays authoritative. It stays authoritative whether mpv mirrors it at once or loads only the active file. Active-file projection applies once a lifecycle-backed source enters the run, for example an Audiobookshelf episode or book.
_Avoid_: session, playback session

Clocked audio output:
The inherited Playback-run output of packaged mbvd. The mpv `audio-device` property binds to a real ALSA endpoint. Hardware paces playback. It differs from legacy PCM pipe output. That output writes untimed PCM through the mpv `ao=pcm` file writer into a FIFO. An external consumer such as Snapserver reads the FIFO.
_Avoid_: ALSA mode, direct audio, hardware output

Playback output:
The one place where a Player owner plays its active slot. It is local playback, one Cast receiver, or one Emby Session. It differs from *Clocked audio output*. *Clocked audio output* is the audio device of a Playback run. *Playback output* is where the active slot plays. When the output is a Cast receiver, *Cast attachment* names the relation of the Owner to that receiver. When the output is an Emby Session, *Session output* names the relation of the Owner to that Session.
_Avoid_: output target, active player, sink, enqueue, cast queue, load (bare)

Session output:
The relation of a Player owner to the Emby Session that is its *Playback output*. The Owner keys it by the Emby device identity and never by the Session identity. It observes the Session by polling the Emby Sessions and infers its end from the Session. A user selection makes the Session the output. A selection while local playback or a Cast receiver is the output is a hand-off of the active slot. It differs from Direct remote control and from a *Session* used as a remote-control target. Those are Client relations to another device. The Session output is an Owner output relation.
_Avoid_: session watch, attach (bare), session attach, monitor, remote session (bare), tracked session, tracking, Queue handoff

Output switch:
The user's own selection of a new *Playback output* that hands nothing off. The new output starts with no active slot. A switch away from a *Cast attachment* or *Session output* releases that device: the Owner sends it no stop and tears down no receiver app, the device keeps playing, and the Owner stops tracking it. A switch away from local playback still stops the local run, because the Owner hosts it. It is one of the two user-answered output sends (`SwitchPlaybackOutput`, beside the hand-off fork's `SelectPlaybackOutput`), the answer to the continue prompt when the local Owner advertises the output-switch capability. It is never a side effect of a sever. It differs from a *Session output* or *Cast attachment* selection with hand-off, which stops the old output because it moves the active slot to the new output.
_Avoid_: Queue handoff, Take, detach (bare)

mpv script set:
The entry script `mbv.lua` and its sibling Lua fragments. They build the mpv on-screen control overlay (OSC) and the Next-Up prompt. Exactly one copy is live per playback run. It is the copy of the running build. It is never a leftover from the removed installer, a prior version, or another build. It differs from mpv configuration and user scripts. mbv never reads or edits those.
_Avoid_: OSC bundle, overlay bundle, Lua scripts (bare), script folder

Resolved script path:
The one script-set path handed to mpv. One rule selects it. Use the checkout copy of the running build (`<checkout>/scripts/mbv.lua`) when it exists. Use the installed copy at `/usr/share/mbv/scripts/mbv.lua` otherwise. The removed installer user-directory path is never a candidate. An unused copy there appears by name in a startup warning. It is left untouched. The font directory follows the same rule. Scripts and fonts always come from the same source. Startup reports the resolved path.
_Avoid_: script source (bare), active script, script lookup

## Processes

Owner program:
The `mbv-owner` program that hosts the Owner process. It is a separate program installed beside `mbv` and `mbv-tui`. It carries no Client: its dependency graph holds no terminal UI library and no GUI toolkit. A Client that finds no Owner process starts it from beside its own program, else the `mbv-owner` name on `PATH`. For Pin and Open, it launches the sibling `mbv` (GUI Client) program of its own build; it holds that file open from start, so a package upgrade cannot change the build it launches (ADR 0044). It differs from `mbvd`, which is a separately packaged daemon.
_Avoid_: owner binary, the Owner in `mbv`, local daemon program, hidden daemon flag

Owner process:
The part of the mbv app that is the Player owner for every terminal UI on this machine. It runs only from the *Owner program*, `mbv-owner`. Every such UI is a Client. The Owner process stays the local playback authority across route switches. With Stay-alive disabled, it is part of the running app. It is not a background process or service. With Stay-alive enabled, it is a background process. It survives its last Client.
_Avoid_: local daemon, home daemon, daemon, session, background service, relay, backend, server

mpv child process:
The `mpv` program that the Player owner starts as a child process, one per Playback run. The Player owner controls it over mpv's IPC socket. The child exits when its run ends. It never outlives the Owner process. mpv is never loaded into the Owner process address space.
_Avoid_: embedded mpv, libmpv handle, external player, mpv instance

Stay-alive process:
_Avoid_: Stay-alive process

mbvd:
The separately packaged headless server daemon. It runs as a system service, a systemd unit, often on a headless server with no desktop session. It has its own configuration, state, and socket. Users reach it from an already running mbv. They use the F3 Sessions sidebar. That path matches control of an Emby Session device (Direct remote control). It is never the path that starts mbv. It has no Tray, no pinned panel, and no other desktop or Client function. Its limits never limit a Local process. It is a different product surface from the Packaged Player owner. No terminal UI starts it. It starts with zero or more Services, and `mbvd --connect` administers its Services. The `packaged-daemon-service-runtime` and `ctrl-protocol` specs own its startup and ctrl authentication.
_Avoid_: system daemon, the daemon

Client:
A TUI Client or a GUI Client attached to an out-of-process Player owner over ctrl. Local Clients attach to the Owner process. Attachment establishes no Service identity. Any number can attach when Stay-alive is enabled. With it disabled, admission is exclusive.
_Avoid_: thin client, terminal client, viewer, attachment

TUI Client:
The Client kind that presents the full terminal UI. It is the `mbv-tui` program. It attaches to an out-of-process Player owner over ctrl like every Client. It hosts the TuiRealm Interactive Components, translates its raw key and pointer events into neutral events, and paints with ratatui. It presents the focus that the *Client core* derives.
_Avoid_: terminal client, thin client, viewer

GUI Client:
The Client kind that presents a native window. It is the `mbv` program and the default app. It attaches to an out-of-process Player owner over ctrl like every Client. It never touches mpv; video plays in mpv's own window. The design canvas is its reference, not the TUI Client. For the surfaces that both Clients present (the player panel and the Status bar) it shares the *Client core* with the TUI Client: the same Surface state, focus stack, neutral events, and Keyboard Router. Its *GUI Library panel* is its own (ADR 0036). It paints with its own painters, which are Dioxus Native components rendered by Blitz in the same process as the core (ADR 0039), and translates its raw input into neutral events.
_Avoid_: windowed client, desktop client, GUI (bare, for the app)

Client core:
The crate `mbv-client-core`. It holds the state and behaviour that the TUI Client and the GUI Client share: each of their interaction rules one time — `App`, dispatch, the neutral state and events, Surface state, the focus stack, the one Keyboard Router, list capacity, and the semantic hit map — together with the Client tick and the Client-side Owner find, start, and attach. It names no terminal library, no terminal UI framework, and no GUI toolkit, and no Client crate names another Client (ADR 0043). For the surfaces both Clients present a Client owns only three things: painting, its own geometry, and the translation of raw input into neutral events, and it never reimplements an interaction rule. A surface that one Client presents alone, such as the *GUI Library panel*, keeps its rules in that Client.
_Avoid_: core (bare), shared UI layer, interaction layer (bare)

Client capability:
One thing a Client presents that the *Client core* reads as a neutral fact instead of a Client kind. The four values are TerminalPanelRules (one panel only and the hidden empty Queue column), VisualSlotControls (the visualizer and the visual-slot hide control), ShownQueueEntries (the shown entry the *Queue chooser* picks), and TransportChipKeys (the transport chips, the seek controls, the playback-target chooser, and queue rows moved by key). Each Client builds its own `ClientCapabilities` value and attaches with it; the attach step stores it, and the core reads it from the first frame. The core never names a Client and holds no flag that says which Client attached.
_Avoid_: client kind, the deleted kind flag and GUI-fact field the capabilities replace (ADR 0042), gui client (one word)

Surface state:
The interaction state of one interactive surface, held one time where both Clients share it. Cursor, selection, marks, viewport counted in items, local focus, and drafts are examples. It depends on no terminal library, no terminal UI framework, and no GUI toolkit. A Client's adapter forwards neutral events to it and paints from it. The adapter holds no copy of its values.
_Avoid_: widget state, UI state (bare), duplicate state

Local process:
Any mbv process on the user machine. It runs one of the three programs `mbv`, `mbv-tui`, or `mbv-owner`. It is a Client or the Owner process. Control of mbvd or another device from F3 happens inside an already running Local process. Its Owner process and Tray keep running. Desktop features belong to Local processes and never to mbvd. The Tray and the pinned panel are examples.
_Avoid_: client side (of mbvd), frontend, desktop daemon

Tray:
The desktop status icon shown by a Local process. It gives playback controls and a stop action while no Client is on screen. It carries one Pin or Unpin item. Unpin unpins a pinned GUI window. Pin pins an unpinned GUI window, and with no GUI window it opens one that starts pinned. A pinned TUI panel is not a Tray target. The Tray never launches `mbv-tui` for a GUI window. It also carries an Open item. Open shows only while no local Client is attached. It sits directly above the Pin item. Show/Hide shows while a pinned GUI window or a pinned TUI panel is attached, and it sends the same request as a left click. Its label reads Show while the pinned GUI window reports its panel hidden, Hide while it reports the panel shown, and Show/Hide for a pinned TUI panel, whose hidden state the Owner does not know. A left click on the icon asks the Owner process to toggle the newest attached Pinned surface, while a pinned Client is attached. It is never the property of mbvd. mbvd is headless. For the local Owner process, it appears while Stay-alive is enabled or the `Show systray icon` preference is on. It follows those settings live.
_Avoid_: systray, status icon, indicator, mbvd tray

Pin swap:
The Owner action behind the Tray's one Pin or Unpin item, and the `--swap-panel` flag that runs it. It pins or unpins the GUI window (add-gui-pin-window design D13). With no GUI window attached, Pin opens one that starts pinned. The TUI Pin swap, which moved a session between a pinned TUI panel and a terminal, is removed: no Client is replaced. The term keeps its name for the Tray action and the wire name `swap-panel`.
_Avoid_: pin toggle, repin, re-home, TUI swap, panel swap

Owner action:
A user action the Owner process runs on request. The request comes from the Tray or from the one CLI flag of that action. The request is not a Client. It attaches to no queue and holds no playback. Pin swap is the first Owner action. Open is the second (code `OwnerAction::Open`, CLI flag `mbv-tui --open`): it starts a GUI Client window.
_Avoid_: owner command, daemon action, admin action

Player endpoint:
The address used to reach a Player owner control socket. Local means the Owner process on this machine. A network address points at a remote owner. A remote owner is another machine Player owner or an mbvd. The user reaches it from the F3 Sessions sidebar or a Library route of a running mbv. mbvd is a daemon. The Owner process is not a daemon, on this machine or any other.
_Avoid_: daemon endpoint, connection string, remote address, socket path

## Continuity

Playback continuity:
The guarantee that enabled Stay-alive gives. What plays, the queue, and position survive every Client close and reopen.
_Avoid_: persistence, session continuity

Session continuity:
Preservation of on-screen client state across close and reopen. Cursor, scroll, open overlays, and search are examples. mbv deliberately does not offer it. Only playback continuity exists.
_Avoid_: terminal continuity, UI state

TUI launch state:
The one exit snapshot that a completed TUI session leaves. It is the start location for the next launch. A TUI loads the saved snapshot one time at startup. It keeps its own launch-state changes in memory while it runs. It replaces the saved snapshot only as part of orderly exit. A UI-state reset clears it outside exit. Cursor, tab, pill, item, focus, refresh, and rendering activity never write it while open. When two TUIs diverge in memory and exit in sequence, the last completed exit wins. No Client identity, merge, or daemon synchronization applies. An attached Client restores the same bounded snapshot. The snapshot holds exactly four things. They are the selected tab and the selected main Selector pill for that tab. They are the selected library item for that pill and whether Library or Queue held Panel focus. The library item uses stable identities where the destination supplies them. It never uses presentation indices. The snapshot holds no state for unselected tabs. It holds no Queue selection and no nested Workspace selector such as a TV season. It holds no overlay or Sidebar and no search query or result. It holds no multi-selection or Visual mode, no scroll offset, and no other transient presentation state. It is a bounded launch location. It is not Session continuity. Unlike Library position, it records only the selected tab. It never records per-library state for unselected tabs.
_Avoid_: session state, saved session, launch preferences

UI-state reset:
The global F2 Settings action labelled `Reset UI State`. It returns all presentation and interaction state of the running TUI to defaults. It acts as a whole and not only on the focused Panel. Every retained destination returns to its root scope and default sort, filter, pill, selection, scroll, and expansion. Queue local cursor, marks, and scroll start again without change to slots or playback. Home is selected with default Panel mode, widths, artwork presentation, and startup focus rules. Transient overlays, Inline Search, multi-selection, Visual mode, drafts, and pending UI navigation are cleared. Media, credentials, settings, queue contents, playback, progress, and caches are untouched. The F5 data refresh is a different action. It refetches content. It is the one deliberate exception to TUI launch state as exit-only. It clears the saved launch snapshot and the per-library saved positions and presentation preferences that a launch restores. A Client started before the next orderly exit then starts from defaults.
_Avoid_: factory reset, clear cache, data reset, hard reset

Attach:
The act by which a Client establishes a ctrl connection to an existing Player owner. It is a control relation. It is not login or Service setup. Its handshake can present a Control or legacy Service credential for admission. It establishes no Client identity. Several Clients can attach at one time without displacement of each other. Connection never evicts existing clients (multi-connection model, ADR 0014).
_Avoid_: reattach, connect, resume, take over

Build identity:
The per-build marker of one mbv binary. `crates/mbv-ctrl/build.rs` computes it as `BUILD_ID`: the git short SHA, plus `-dirty` when the build tree was edited at build-script time, or `unknown` when git is unavailable. Every ctrl hello carries it. It is display-only: the F2 Settings Session version rows and the mismatch prompt show it. The Owner mismatch gate never compares it (invariant 15).
_Avoid_: commit identity, git hash, build hash, revision

Wire identity:
A short deterministic digest of one binary's ctrl wire shape (`crates/mbv-ctrl/src/wire_identity.rs`). It covers the wire shapes of the ctrl commands, events, and hello. Documentation text and the ctrl protocol version never change it. Two binaries with the same wire shape report the same value. Every ctrl hello carries the wire identity. The Owner mismatch gate compares it with the application version before the Client sends its hello or Control credential; the ctrl protocol version keeps its own check (invariant 15).
_Avoid_: schema hash, protocol hash

## Queue

Queue slot:
One separately addressable occurrence of a QueueItem in a canonical queue. Two slots can hold the same content and keep distinct slot identities. Slot identity is stable across moves. Content identity is not.
_Avoid_: queue item, content ID, playlist index

Content identity:
The Service-qualified identity of media content. It differs from the identity of each Queue slot that holds it. It is an Emby ID, a Feed guid, or an Audiobookshelf tuple (`libraryItemId` plus `episodeId`).
_Avoid_: item ID, queue ID, slot ID

Queue source:
The recorded origin of a queue. The values are Playlist (with optional id and name), Album, Series, Shuffle, Remote, Collection (with collection type), or Unknown. It survives restore. It serves UI display and save-on-consume decisions.
_Avoid_: queue origin, queue type, source type

Queue shuffle:
The one-time random reordering of the slots of a Bound queue, offered by the Shuffle entry of every Queue row. The slot that plays stays first and keeps playing. Every other slot is reordered at random. It is one queue edit, so it persists with the queue and reaches every Client in one snapshot. It is not the `Shuffle` Queue source value, which records how a queue was made. It is not the library Shuffle entry, which replaces the queue.
_Avoid_: shuffle play, shuffle mode, play order, upcoming pick

Named queue:
A durable, user-named queue that the local Owner process holds. It has a stable Owner-minted identity, a user-visible name, its own slots, its own Queue source, its own QueueLineage, and its own start slot. It persists across a restart. Exactly one Named queue is the current queue; the others rest. Packaged mbvd holds no Named queue.
_Avoid_: playlist, saved queue, named list, queue profile

Current queue:
The one Named queue that holds the playhead. It drives the Playback run, reaches the Playback outputs, consumes, and saves on consume. Every Client without the Queue chooser shows only it. Play of a resting queue makes that queue current and stops the queue that played before.
_Avoid_: active queue, live queue, playing queue

Start slot:
The one slot of a Named queue where Play starts that queue. It is the active slot while the queue plays. A stop keeps it. A natural completion moves it to the next slot. It never stores a position; the started item takes its position from its Resume source.
_Avoid_: start index, resume slot, first slot, anchor slot

Queue chooser:
The GUI-only dropdown in the queue header. It lists one entry for each Named queue of the local Owner, then one entry for each connected peer, and the user picks the shown entry in it. Choosing an entry shows it and moves no playback. It is not a Tab and not the retired Queue scope. The TUI has no Queue chooser.
_Avoid_: queue tab, tab strip, queue scope, queue switcher

Consume:
Removal of an item from the queue after it finishes playing, as in ncmpcpp. It is only a queue operation. It says nothing about the queue origin. It never edits anything on the server. Only the authoritative Player owner playback lifecycle drives it. That owner is the local Owner process or a directly controlled remote Player owner. An Emby Session output consumes through the Owner, as every output does. Consume addresses canonical slot identity. It removes only the consumed occurrence.
_Avoid_: auto-remove, playlist consume, consume-and-save, remote consume

Save on consume:
The separate opt-in behavior that writes the shortened queue back to the Emby playlist it came from. It is valid only for a queue that is a saved playlist. Consume happens with or without it.
_Avoid_: autosave, consume persistence, playlist sync

Composed:
The retired pre-owner-process stage. A client UI once held an editable queue before submission to a Player owner. Local Clients now display adopt-only queue snapshots.
_Avoid_: draft, staging queue, pending queue, unplayed queue

Bound:
The stage in which a Player owner holds a queue. Contents obey the rules of that owner. An audio-only owner does not hold items it cannot play. An owner without loaded Audiobookshelf setup does not hold Audiobookshelf items. Bound does not mean playing. A stopped owner still holds its queue. Queues can be Bound to two owners at one time while only one of them plays.
_Avoid_: active queue, live queue, running queue, attached queue

Owner-held queue and source:
The Owner process holds the only authoritative local Bound queue and Queue source and stores them. Attached Clients are readers. They display owner-accepted snapshots. They never stage, store, or seed a queue of their own. Packaged mbvd keeps its separate behavior. The Owner holds every Named queue; exactly one of them is the current queue, and each Named queue carries its own start slot.
_Avoid_: client-owned queue, thin-client seeding, staged local queue

QueueLineage:
An owner-minted identity with an accepted queue state. A source-only update (Save As) applies only to the lineage the owner held when requested. Clients echo owner-minted lineage and never authorize it themselves.
_Avoid_: generation stamp, client lineage, fence token

Queue epoch:
A Client-local counter (`QueueEpoch`). It advances on each Client-side queue replace, clear, or attach. It fences async completions against queue changes this Client made. Playlist saves and queue edits are examples. It is never sent over ctrl. It is captured with the owner lineage as a `QueueOrigin` when a request is made. The fence value shape then follows the owner.
_Avoid_: remote queue lineage, client lineage

Unplayable item:
An item that a Player owner lacks the capability to play. Cause can be media kind, required Service availability, or playback support. It never enters the queue of that owner. A controlling Client strips it before submission. The owner discards any that reach it in all cases. A fully non-audio submission to an audio-only owner produces a structured rejection.
_Avoid_: rejected item, filtered item, invalid item, blocked item

EmbyItem:
The Emby-side item type of the queue. It is the serialized record of an Emby library item. It was renamed from MediaItem. The rename is invisible on the wire because serde field names are unchanged. Positions for EmbyItems report to the Emby API.
_Avoid_: MediaItem, media item, emby entry

QueueItem:
The media snapshot of the queue. It is an EmbyItem, a FeedEntry, an AudiobookshelfItem (`Episode(AudiobookshelfQueueItem)` or `Book(AudiobookshelfBookQueueItem)`), or a TwitchItem. Generic queue operations use shared presentation and identity behavior. Service admission, source preparation, lifecycle, progress, and cleanup stay as explicit boundaries. Stored data round-trips tagged QueueItem values. Legacy untagged Emby-only payloads stay readable.
_Avoid_: queue entry, playable, mixed item

Twitch item:
A QueueItem that holds a pasted Twitch URL and the title derived from that URL. Only mpv plays it: mpv and its yt-dlp hook resolve the stream, and mbv never resolves, rewrites, or selects it. It keeps no playback state: no resume position and no played state. A Cast output and an Emby Session output refuse it.
_Avoid_: Twitch entry, stream item, live item

Transport command:
The command to the Player owner for transport control. `Step(Direction)` asks for an owner-resolved relative queue move. `Player(PlayerCommand)` carries a playback command such as pause or seek. `Stop` stops playback and clears the owner's slot-jump state; it is not a `PlayerCommand`, and it works while no run exists. A step is not a `PlayerCommand`. It resolves against the owner canonical queue.
_Avoid_: playback command, navigation command, transport action

Relative step:
A request to move to the next or previous Queue slot. The Player owner resolves it from its latest requested or observed target with `relative_step_target`. Unlike a jump that names a slot, a relative step derives its target at handling time. Same-direction requests can combine while a step transition is unsettled.
_Avoid_: next command, previous command, relative navigation

Playback resume:
The rule that decides whether a prior watched entry resumes or starts over. When position passes 1 percent of runtime, resume starts from that position. When runtime is unknown and position is above zero, resume also starts from that position. Otherwise it starts from zero. It applies to Emby items, Feed entries, and Audiobookshelf episodes and books with the same threshold. Music is fire-and-forget and never resumes. Tracks, albums, and artists are examples. `EmbyItem::is_music` and `QueueItem::is_music` items skip this rule in full. `MediaSemanticState::from_emby` and `from_queue_item` always derive `Ordinary` for them without regard to stored played or position facts. A finished or partly played track never dims and never shows a resume percentage. A row shows Active exactly when this rule would resume the item, and a finished Audiobookshelf item restarts.
_Avoid_: continue threshold, resume percent, watched threshold

Resume source:
The authority that a QueueItem kind reads its start position from, decided in one place by `resume_source` in `crates/mbv-player/src/resume.rs`. The values are Server, Session, Local, Handoff, and Beginning. An Emby video reads the position Emby reports when the start is decided. Audiobookshelf reads the position of the opened playback session. A Feed entry keeps its locally recorded position. Emby audio always starts from the beginning. Handoff is the one-time start position that a *Queue handoff* or *Take* carries from the source Player owner for its start slot. It is not derived by `resume_source`. Every resume decision matches on the source and never on the item kind, and a new kind must name its source. The Playback resume rule gates the position of each source.
_Avoid_: progress source, position source

Playhead:
The one reconciled answer of the shell to where playback is. It names the Player owner that plays. It names the active slot in that owner's queue. It tells whether that slot is confirmed by the Player owner or is an optimistic prediction not yet acknowledged. A prediction records its reason. A queue edit moved the still-playing item, or a different item was selected to play. Reconciliation happens in one tick-phase step against owner status. It never happens during paint. Playback position itself stays a live read.
_Avoid_: pending active index, cursor push, now-playing index, active_idx

## Browsing and tabs

MediaList:
The shared provider-neutral owner for one logical media-row flow. It owns rows, stable-target selection, cursor and scroll, row-local behavior, and retained geometry. It is embedded in the destination `LibraryPanel` slot. It is never mounted, focused, subscribed, or given a ComponentId. The Library panel owns the skeleton and slot. The destination keeps Service content and typed translation.
_Avoid_: generic list, generic media list, two-column list

Row flow:
The one ordered row sequence that a list presents, in paint order. Row position, viewport offset, and point resolution all address this same sequence. List order is the order in which its rows paint. The shared list seam owns it: `crates/mbv-surfaces/src/list/` holds cursor, viewport, row flow, and marks, and `crates/mbv-components/src/list/` holds retained paint geometry. Cursor movement, viewport resolution, retained paint geometry, and multi-selection each have one shared implementation over it.
_Avoid_: item list, row list, flat list

Viewport anchor:
The list state that decides whether the viewport follows the selection. `FollowSelection` keeps the selected row visible on every resolve. `Free` is set by a wheel scroll: the offset stays where the user left it, and only the flow bounds clamp it. A keyboard move, a page, a select, an activate, a restore, or a shell re-anchor sets `FollowSelection` again. It is a field on the shared list owner beside the offset, and the painter resolves it through the one `resolved_viewport_offset`. It is never a per-surface flag.
_Avoid_: scroll lock, detached viewport, manual scroll mode, free-scroll flag

Wheel step:
The one fixed wheel movement: three rows or three text lines, toward the preceding rows for `ScrollUp` and the following rows for `ScrollDown`, clamped at the flow bounds. The gesture recognizer emits `Scroll { delta: ±3 }`, and every surface applies that signed value through the shared viewport scroll. A wheel never moves, selects, or extends a selection. No surface has its own step, multiplier, or page-sized wheel movement.
_Avoid_: notch, wheel increment, wheel multiplier, page scroll

Viewport reach:
The paging position that a wheel scroll reports for a lazily paged library list. It is the item index of the last selectable row painted in the viewport, in the same index space that list's cursor report uses. It differs from the selection: a reach report never moves the selection. The shell arms the next-page fetch when the reach is within the prefetch distance of the loaded edge, with no navigation-idle gate. The request is `ShellRequest::LibraryViewportReach`.
_Avoid_: page cursor, load trigger, prefetch index, request cursor

Structural row:
A row that holds a position in a Row flow but carries no stable target. It can never be the selection. A Group heading or a Spacer is an example. The cursor moves between selectable rows and never rests on a structural row.
_Avoid_: non-selectable row (bare), filler row, separator row

Multi-selection:
The set of rows that a user picked in one MediaList for a bulk action. The user builds it with Ctrl plus Click, Shift plus Click, or keyboard Visual mode (`V`). It is keyed by stable targets. The MediaList holds it beside its cursor. A non-empty multi-selection is Visual mode. Selection alone still means the cursor row.
_Avoid_: marked rows, selection (for the set), checked items

Mark:
Membership of one stable target in a Multi-selection. The seam `MarkSelection` carrier owns the ordered marks of a list. Add, remove, toggle, and clear of marks are the operations on that carrier. A mark is multi-selection membership. It is not a row highlight. Selection alone continues to mean the cursor row.
_Avoid_: marked rows (for the membership), mark (for the cursor row)

Region mark:
The claim one painted GUI element makes on its stable target in its surface's layout report. One region set serves a surface instance: it holds that surface's report keys and its one report task. The surface owner makes a base mark with the set's `mark` verb, an overlay mark with `mark_over`, and a measured list's mark with `mark_list`, each of which returns a `MarkHandler` that the owner passes to the child component that owns the element as a prop. Marks run only in the owner's own render, and mark order is report order. An overlay's marks merge after the surface's base marks, in overlay index order, and an overlay with no marks retracts, so its next open pushes at the end again. It is not the Multi-selection *Mark*.
_Avoid_: hit region, row handle, painted target

WideMediaList:
The provider-neutral one-column fixed-row TuiRealm Component over a `MediaList<Target>`. It is the canonical control for Library browser rails, Workspace lists, and Queue rows in every Panel mode. It never selects a Service or destination. The Library panel owns placement and supplies the current row flow rectangle. The destination keeps Service content and typed translation.
_Avoid_: generic list, two-column list, Inline Search

TreeBrowser:
The one complete shared nesting browser Interactive Component (`crates/mbv-components/src/list/tree_browser/`). It is the nesting counterpart to the flat MediaList. Destinations supply only plain `TreeNode<Target>` values plus the closed per-node `TreeMarkPolicy`. They translate emitted stable-target intents. They supply no tree behavior of their own. Like MediaList it is embedded. It is never mounted, focused, subscribed, or given a ComponentId on its own. Its `Component::view` is the only interactive view entry point. It delegates painting to one shared destination-neutral Render Component under `crates/mbv-render/src/components/tree_browser.rs`.

TV show tree:
The show-mode TV browser. It is one shared TreeBrowser. It projects shows as selectable expandable roots, seasons as expandable children, and loaded episodes as leaf children. It uses the established show group headings and between-group spacers as structural rows. Show modes (`All` and the alphabet ranges) use it in every Panel mode. `Latest`, `Upcoming`, Inline Search, and the Hero season pills and episode Workspace stay flat and outside it. Inline tree episodes deliberately duplicate Workspace episode rows. Row identity is a closed `TvTreeTarget` that scopes seasons and episodes to their show and season. A season loads its children only when its branch expands.
_Avoid_: show browser (bare), series list, nested TV list

Upcoming premiere:
An Emby announcement of a future episode. It shows in TV `Upcoming`. It is not a media item. It cannot play, enqueue, or show a Hero. Its only action opens its series.
_Avoid_: upcoming episode, placeholder episode

Favourite:
The Emby per-user favourite flag on one item. The flag lives on the Emby server (`UserData.IsFavorite`), set and cleared through the user's favourite endpoints, and mbv mirrors it on every copy it holds. It is never an mbv-owned list, rating, or bookmark, and a library's Favourites view lists only that library's favourites.
_Avoid_: star, like, bookmark

Media-list row:
The one painted fixed-height row of a `MediaList` flow in every Panel mode. Its left-aligned metadata slot carries a progress badge in the FOAM role. Its right-aligned gutter has one closed metadata role. It is a date or year in the green `STATUS_AVAILABLE` role, or a green duration on Queue rows.
_Avoid_: wide media row, wide_media_row, left-aligned year slot

Group heading:
The non-selectable Heading row that labels a group of media-list Item rows. Artist, feed age bucket, letter or surname bucket, and season are examples. It paints bold in the FOAM metadata role. Unlike a media-list Item row, it keeps the surface fill and never paints the selected-row bar. It is a visual label. It is never a selection or action target. It takes its own place in the zebra order.
_Avoid_: artist header, group title, section label

Artist root:
The selectable tree root row for one artist in the Grouped Music browser (`grouped-music-tree-browser`). It is focusable and expandable. It carries stable Service artist identity or a deterministic fallback. It is the source for artist detail, that is Hero and Workspace, artwork, and artist tracks. It is never played as a target itself. Actions on it walk its settled album leaves. It differs from Group heading. Group heading is a non-selectable visual label elsewhere in the canonical lists. Do not conflate the two. Do not call the artist root a group, heading, or section.
_Avoid_: artist heading, artist group, artist header, group heading (for the root)

Inline Search:
A library-scoped search capability inside the selected searchable Emby destination. The destination owns the local search control, session, query, result selection, painting, and keyboard and mouse interpretation. The shell owns full-library fetches, recursive album indexing, stale-completion guards, navigation effects, and activation effects. EmbyLibraryContent, MusicContent, or TvContent is the sole owner and painter for the current presentation. TV moves one snapshot between Narrow and Wide. An ordinary tab change ends search. It differs from the cross-library Search sidebar.
_Avoid_: global search, Search sidebar, search overlay

Tab selection:
The one selected destination in the left panel. It is Home, EmbyLibrary(index), AudiobookshelfLibrary(index), or Feeds. Tab positions are count-aware. Home is 0, Emby N libraries take 1 through N, Audiobookshelf M libraries follow, and Feeds is always last. This prevents Emby and Audiobookshelf from sharing the same numeric position. The Queue chooser is not a Tab and does not change Tab selection.
_Avoid_: library tab, browse tab, panel tab

Service browse dispatch / Browse target:
The complete boundary that maps each left-panel action to exactly one of Home, Emby, Audiobookshelf, or Feeds. Keys, mouse, refresh, rendering, help, and context menu are examples. Emby-only handlers receive an explicitly selected Emby library and never infer one. No fall-through treats all other tabs as Emby. Provider browse models stay separate and meet only at QueueItem construction and owner admission (ADR 0018).
_Avoid_: library routing (for this), provider dispatch, generic browse

Browse level:
One level in an Emby library navigation stack. It holds parent ID, title, items, total count, cursor, scroll, optional item-type filter, unplayed flag, sort criteria, optional letter-range pill, and optional music grouping. Levels stack when the user drills into folders, seasons, or shows.
_Avoid_: library level, folder level, nav level

Surname bucket:
One fixed alphabetical range of author surnames as a selectable pill in an Audiobookshelf book browser, for example A-C or V-Z. Empty ranges are omitted from the pill row.
_Avoid_: author group (the bucket is a range, not one author)

Home view:
The Home destination content, with the tab labelled `Continue`. It is one flat list with the group headers `Continue watching` and `Recently added`, plus the hero. The headers use the style of the TV and Feeds group headers and are not selectable. Home has no roots, branches, or collapse. It has no Latest pills or rows and no Selector row or pill bar. Latest lives at each eligible destination. The list keeps its own cursor and scroll.
_Avoid_: home screen, dashboard, landing, Home tab label (the tab reads `Continue`)

Recently added:
The second group header of the Home view. It combines the Latest content of every Latest-bearing destination, newest first. It holds only items dated within 14 days before now, shown as one flat list with no age sub-headings. Age does not depend on the previous launch. It is data of the Home view only. A Destination Latest mode never reads it.
_Avoid_: Home Latest, Home new content, home feed

Destination Latest mode:
The `Latest` pill and content mode at an eligible destination. Every visible Emby library except Music libraries, each Audiobookshelf podcast library, and the Feeds tab are eligible. It shows the newest additions of that destination from its own source. Emby and Audiobookshelf load it lazily, only when the mode is selected and on refresh while it is selected. Feeds derives it from the entries already loaded for the Feeds tab. It follows `destination-latest-modes`.
_Avoid_: Home Latest, Latest section (for the destination mode)

Launch cutoff / launch window:
The pair of client-launch times that bound new content. The prior client-launch time is the launch cutoff. It is read and atomically replaced at startup. The current launch time is the other bound. An item is new in a destination Latest mode under two conditions. Its provider time falls strictly after the prior launch. Its provider time falls no later than the current launch. The first launch sets the baseline and marks nothing.
_Avoid_: session start, boot time, last-seen timestamp

New-content marker:
The Iris `•` after a destination Latest pill label. It appears when its source holds an item new in the launch window. Selection of the pill acknowledges the source of that destination. It clears the marker for the rest of the client run. Prior selection also clears it.
_Avoid_: unread dot, badge, unread count

Library position:
The stored per-library drill depth, focused item, cursor index, sort, letter filter, and for feed-view libraries selected group and video cursor and scroll. It is restored across restarts. It is sticky across launches.
_Avoid_: browse position, library state, saved position

Idle feed:
An optional RSS feed URL. Its current item title displays in the playback panel when idle and that panel is rendered. In queue-only idle, the playback panel is hidden, so the title does not display. It moves through items on a configured interval.
_Avoid_: idle ticker, RSS ticker, background feed, screensaver feed

Idle collapse:
The Queue-visible behavior of the shell when fully idle. It removes the card from the queue visual slot so the Queue list takes those rows. In queue-only mode it also removes the in-queue playback panel. Paused playback stays visible. A connected but not playing remote session or cast keeps its playback panel.
_Avoid_: idle hide, collapsed queue, empty player

Playback target:
The place where explicit playback actions go. It is the *Playback output* of the local Owner process, that is local playback, one Cast receiver, or one Emby Session, or a directly controlled remote Player owner through ctrl. It resolves per action from the shown Player owner, active route, and attachment. Only a Player owner target carries queue authority.
_Avoid_: play target, output target, active player

Kind-qualified target:
The stable identity that a Sessions-sidebar activation names. It is Emby(id) or Cast(id). It resolves against the current target snapshot of the shell at dispatch time. Independent Emby and Cast discovery refreshes then cannot move an outstanding selection to a replacement at the old position. An absent key is a no-op. It differs from a display index or row number.
_Avoid_: display index, row number, session index

Three-line flat list:
The reusable embedded flat presentation over the shared ordered Row flow. It paints one selectable item as one three-line unit. A flow position denotes an item, not a terminal line. Visible capacity derives from `stride = 3 + separator gap`. Only fully visible items publish hit geometry. All three lines form one stripe and selected-row-bar unit. Separator lines keep the surrounding surface fill, carry no target, and never resolve clicks. It stays embedded in its mounted parent. The parent keeps gesture recognition, chrome, and translation of target-bearing intents. The F3 Sessions sidebar is its first consumer.
_Avoid_: session card, three-line card, card list, index-based card list

## Panels and surfaces

Breakpoint class:
The class a Client derives from its own width alone: `Mini`, `Narrow`, or `Wide`, through the shared `classify` in `mbv-surfaces`. Each Client uses its own thresholds: the TUI keeps its own width thresholds in terminal columns and does not call `classify` yet. The GUI Client derives no breakpoint class: it picks its panel state from the panel container's measured size. In the same class, both Clients apply the same layout behaviour. It is distinct from Panel mode, which also includes the explicit `x` toggle into Mini; that toggle stays TUI state and no GUI key reaches it.
_Avoid_: breakpoint mode, layout mode

Panel:
A root-composed region with its own placement, surface fill, layout, and Interactive Component. Panels are Tab, Library, Library playback, Queue, Queue playback, Status bar, and the pane boundaries. Panel focus means which of Library or Queue receives navigation keys in the TUI Client. The GUI Client has no Panel focus; its keys go to the *Pointer target*. It is independent of Panel mode.
_Avoid_: active panel, focused panel, pane focus

Panel mode:
The app-wide layout state. It is one of Mini, Narrow, or Wide. The three values are:

1. Mini names a state where only one of Library or Queue is visible. In the TUI Client, Panel focus sets it. An explicit `x` toggle at any terminal width reaches it. A terminal width below the mini-view threshold forces it. Both paths are the same state. Mini names that only one panel shows, not the reason it shows. The GUI Client has no Panel focus: its Mini shows the Queue panel or the *GUI Library panel*, and a press on the global header's destination control switches between them (ADR 0040).
2. Narrow names a state where both panels are visible. A hero-bearing Library panel uses the standard fixed-row browser. It opens a Library Hero overlay on demand.
3. Wide names a state where both panels are visible. A hero-bearing Library panel uses Wide hero when the shared width and minimum-height conditions hold.
_Avoid_: layout mode, view mode, panel state, responsive mode, breakpoint mode

Pinned panel:
The Wayland layer-shell surface that pinwin shows beside tiled windows. pinwin hosts the Pin terminal in it, and that terminal runs the mbv TUI. It is the TUI's surface; the GUI Client docks its own Pinned window in-process instead (ADR 0045). It is a desktop window made only by a pinned launch. It is not one of the in-TUI Panel regions, that is Tab, Library, Queue, and the rest. A plain terminal launch draws the same TUI with no pinned panel. At most one panel named `mbv` runs per Wayland display. It can be hidden and shown with `mbv-tui --toggle` or with a left click on the Tray while mbv keeps running, and a second `--pin` shows it.
_Avoid_: panel (bare — reserved for the in-TUI regions), layer-shell panel, dock, sidebar, tray

Pinned panel width:
The active saved width of the Pinned panel. Collapsed (`width`) and expanded (`width_expanded`) are the two values, in logical pixels. Every pinned launch starts at the collapsed width. The active width is never stored. The running panel switches between the two values on `x`, the F2 Panel width rows, and the collapse after a user play from the expanded width. `x` sets the Panel mode with the width it requests. Expanded is Library-only. Collapsed is Queue-only. A resize that mbv did not request changes neither value. The F2 Panel page edits the two saved values.
_Avoid_: panel mode, expand mode, panel size

Pointer target:
The thing under the pointer that receives a GUI key. It is one of a Library row, the Library column, or the Queue list box. The GUI window resolves it from the hovered DOM node after each window event and each frame, so a scroll under a still pointer moves it. Every GUI key goes to its pointer target. A press, a Tab key, and a pointer crossing store no focus. With no pointer target, only the global chords act. Keys over the Queue list box act on the Queue's active row, not on the hovered row. It is a GUI concept. The TUI Client keeps Panel focus.
_Avoid_: focus, hover focus

Focus accent:
A stroke around the Pinned panel window while it holds keyboard focus. It draws in the `[panel]` `accent_color` at `accent_width` pixels unless `accent` is false. It is fixed at launch because pinwin has no runtime accent API.
_Avoid_: focus ring, strip, highlight

Panel covering:
The covering rule of the Pinned panel. The collapsed panel pushes when `[panel]` `reserve` is on, the default: the compositor reserves a strip beside it and tiled windows move aside. It covers when `reserve` is off: it draws over the tiled windows and no strip is reserved. The expanded panel always covers: it draws over the tiled windows and holds the strip already reserved, so expanding and collapsing move no tiled window. A `reserve` change while the panel is expanded applies on the next collapse. A strip the panel already holds is released only on the next `mbv-tui --pin` launch. The F2 `Reserve space` row or `config.toml` edits `reserve`.
_Avoid_: cover mode, overlay, always on top

Pinned launch:
A launch that runs the mbv TUI in the Pinned panel instead of the current terminal. Only the `--pin` flag selects it. It runs `pinwin run`, which docks the Pin terminal as the panel, and that terminal runs mbv. The launcher waits until the panel's terminal ends and exits with that status. It selects where the TUI draws, not who owns the Player. No configuration setting starts one. When the panel cannot start before pinwin is run, mbv reports the reason, then falls back to the current terminal or exits with a non-zero status. When pinwin was run and ends with a failure status, mbv reports it and exits with that status without a terminal fallback.
_Avoid_: pin mode, desktop mode, Panel mode (reserved for the in-TUI layout state)

Pin terminal:
The argv prefix for the terminal that hosts the mbv TUI in the Pinned panel. It is the `[panel] pin_terminal` value when set, otherwise the `TERMINAL` environment variable followed by `-e`. There is no other fallback. The terminal must open its window in the process that pinwin starts, so it is separate from the Unpin `[panel]` `terminal` prefix.
_Avoid_: panel terminal, terminal command, fallback terminal

`--pin`:
The launch flag that requests a Pinned launch. It runs `pinwin run` as a separate program and waits for it. One panel named `mbv` exists per Wayland display: the first `--pin` opens it, and a later `--pin` shows the running panel through `pinwin run --show-existing`, opens no second panel, and exits with status 0. The panel closes when mbv in it exits.
_Avoid_: `--desktop`, pin setting, pinning option

Panel gutter:
One of the four `[panel]` margins. They are `gutter_top`, `gutter_bottom`, `gutter_left`, and `gutter_right`. They use pixels and can be negative. They offset the Pinned panel from the screen edges. The F2 Panel page or `config.toml` edits them. While pinned, a layout that the panel rejects leaves both the panel and the stored value unchanged. It differs from the in-TUI Library layout gutters and the Selected-row bar gutter treatment.
_Avoid_: gutter (bare), margin, padding, inset, spacing

Pinned window:
The GUI Client's window while its Panel host docks it as a layer-shell panel. The Panel host runs pinwin's proxy on one thread in the `mbv` process, so the window is mbv's own toplevel and a Pin or Unpin press moves it without a restart. It has two views, the Queue view and the Full view. It is the GUI's counterpart of the Pinned panel, which stays the TUI's surface (ADR 0045). It is not one of the in-TUI Panel regions.
_Avoid_: pinned panel (reserved for the TUI's surface), GUI panel, layer-shell panel, dock, sidebar

Pinned surface:
The shared abstraction over the two pinned Client windows: the TUI's Pinned panel or a pinned GUI Pinned window. Each Client owns its own surface: the Pinned panel is the Wayland surface pinwin shows, and the Pinned window is the Panel host's docked toplevel. The Owner's pinned-surface toggle acts on the newest attached one of either kind, and with none attached it refuses. `mbv --toggle` and a Tray left click reach that Owner action; `mbv-tui --toggle` reaches the Pinned panel's own hide and show. It names no width, view, or mode.
_Avoid_: pinned window (bare — reserved for the GUI's surface), pinned panel (reserved for the TUI's surface), pinned area, panel toggle

Queue view:
The collapsed pinned state of the Pinned window. It shows the Queue column alone and follows the Queue column width; the collapse control shrinks the window to the 72 px rail inside it. With `[panel]` `reserve` on it pushes the tiled windows aside, and with it off it covers them. A play from the Library and a keyboard focus loss return to it from the Full view. It is GUI pinned state, not the TUI's Pinned panel width and not Panel mode.
_Avoid_: collapsed view, collapsed panel, queue mode, Panel mode (reserved for the in-TUI layout state)

Full view:
The expanded pinned state of the Pinned window. It shows the Library and the Queue column, starts at the natural Wide width, and remembers the last width the user dragged on the window. It always covers the tiled windows, so a view change moves none. A destination press on the active destination and a play from the Library return to the Queue view.
_Avoid_: expanded view, wide view, library view, Panel mode (reserved for the in-TUI layout state)

Panel host:
The GUI Client's in-process panel host: pinwin's proxy, linked through pinwin's `embed` library, running on one thread in the `mbv` process (ADR 0045). It docks the Pinned window and applies its width, edge, gutters, reserve mode, and focus accent. It is not the external `pinwin` program, which the TUI runs.
_Avoid_: pinwin (bare — the external program), proxy (bare), panel daemon, panel server

Zebra stripe:
The alternating-row secondary background on Wide media lists. Grouping Heading rows and Spacer rows keep the surface fill outside the sequence. Member rows of each group alternate from the secondary fill at the first member of the group. A stripe then follows row position in its group and not the screen row it lands on. A Spacer row between groups sits outside the sequence and keeps the surface fill. A list with no Heading above a row counts from its first row, which is unstriped. A selected row paints the selected-row bar instead of its stripe.
_Avoid_: alternating row, striped background, row banding

Selected-row bar:
The fixed selected-row treatment of every canonical media list. While the list holds focus, the whole row paints the `#2d353b` bar fill across its full width. It overrides its zebra stripe, its two-column gutters, and its owning surface. Every span keeps the ordinary unselected foreground role. No title is bold and none takes an accent color. A multi-selected row paints the bar too, including while the list is unfocused. An unfocused list paints no bar for its cursor row.
_Avoid_: gutter accent, gutter-selected style, selection marker

Title reveal:
The closed title-reveal policy of one media list. `Always` paints the full title on every row and is the default. `OnSelection` paints only primary context text on a row outside the selection of the list. It paints the full context-and-title text on the selected row, marqueed while the list is focused. The destination that composes the list declares it one time. The shared row painter applies it. No destination paints or branches its own rows. The podcast episode browser is the only `OnSelection` list today. The list reads as its parent podcasts at rest. It reveals the episode name where the user looks.
_Avoid_: hidden title, hover title, selected-only title, marquee mode

Tab panel:
The root-composed Panel that paints tab selection and overflow controls for the Library column. It owns their hit geometry.
_Avoid_: tab bar

Status bar panel:
The root-composed Panel that paints the status row. It paints volume, mute, and remote controls when the Library column is visible.
_Avoid_: status bar

Library panel:
The root-composed Panel that owns the shared Wide and Narrow library skeleton. Destinations supply typed Selector row, list, Hero header, and Workspace content. They do not place or paint those slots. It also owns the Library Hero overlay lifecycle and its Library-confined placement and hit geometry.
_Avoid_: destination panel, library screen

GUI Library panel:
The GUI Client's Library panel, beside its Queue panel. The design canvas specifies it, not the TUI's *Library panel*. The GUI front end holds its interaction state (hover, scroll, open tree nodes, filter text). It holds no cursor and no focus inside the panel. Its keys go to the *Pointer target*, not by Panel focus (ADR 0040). The Client core holds its data selection (destination, selected collections, the Hero's item), its Service data, and its actions (ADR 0036).
_Avoid_: GUI library screen, Library panel (bare, for the GUI's)

Settings screen:
The GUI Client's one Settings screen: the full-window arrangement that replaces the player panel and the *Library panel* while it is open, with a sidebar of sections (Services, labelled Sources, Playback, Display, Session, Library, Queue, Mpv, Feeds, Actions, Keys, Sessions, Playlists) and the selected section's content. The GUI front end holds its interaction state (sidebar cursor, keyboard position, form drafts, choice marks, capture state); the *Client core* holds the open section, the section's data, and the actions (ADR 0037). The rebindable function-key open actions reach it through the core's Keyboard Router. It is not the TUI's *Settings sidebar*, and it is not the *Services view* the TUI sidebar presents.
_Avoid_: Settings sidebar (for the GUI's), settings overlay, F2 screen, settings page

Aggregate destination:
A *GUI Library panel* destination that presents two or more visible libraries of one Emby collection type as one tab. It holds a lead member and the other *Member libraries*. Its label is the type's `aggregate_name`, and its tab takes the position of its first member. A type aggregates only when `aggregate_libraries` is on and two or more eligible libraries are visible: a library in `hidden_libraries` or `feed_view_libraries`, and a library with no collection type, never joins. The GUI computes it from the core's library catalog and changes no core tab count or position. The TUI Client has none.
_Avoid_: merged library, combined tab, library group, group tab

Member library:
One library in an *Aggregate destination*. The *Collection dropdown* lists the member libraries in place of groups, and the destination's list is the union of the checked members' content. Each member keeps its own core library tab and saved *Library position*, keyed by its library ID. Only the lead presents a GUI destination tab: a non-lead member has no tab in the GUI tab strip. It is not a *Mark*, and not a member row of a group.
_Avoid_: aggregated library, child library, sub-library, member (bare)

Collection dropdown:
A *GUI Library panel* dropdown that narrows the list to one or more content sets that the Service holds: Music groups, Podcast shows, Feeds subscriptions, or Emby feed-group folders. In an *Aggregate destination* the content sets are its *Member libraries*, which take the group role there. Its selection is All or a set of checked collections. The list is the de-duplicated union of them.
_Avoid_: multi-pill, filter pill, collection pill

Letter rail:
The A to Z column beside a *GUI Library panel* list. It shows while the list's *List sort* is a name sort, Title or Author; a date sort shows no rail. A press jumps the list to the first row of that letter. A letter with no rows is disabled.
_Avoid_: alphabet bar, jump bar

Library Status bar:
The *GUI Library panel*'s bottom bar: the canvas key hints on the left and the location on the right: the destination, `All` or the names of the checked collections, and the picked item. The shared prefix state replaces the hints while active. The bar shows no toast: toasts show as floating cards from the `Toasts` section, painted by `toast_stack.rs`. It is not the TUI's *Status bar panel*.
_Avoid_: footer (for this bar), breadcrumb bar

Library Hero overlay:
A Library-panel-local detail surface for a selected hero-bearing browser row in non-Wide geometry. It is centered in and confined to 90 percent of the visible Library pane. In non-Wide geometry that pane is the inset list box of the browser. The Selector row and the spacer band below it stay outside both the overlay frame and its dimmed backdrop. It reuses the shared Hero header, overview (including cast and crew), artwork, and optional Workspace content. Its provider-link row stays plain text. It leaves a visible Queue independently operable. Library focus can end it with Esc or a click on the dimmed Library remainder. Change of destination ends it. It differs from application popups and from the four anchored Sidebars.
_Avoid_: application popup, Sidebar, full-window overlay, separate detail block

Library playback panel:
The root-composed Panel that paints the playback transport in the Library column when the Queue column is hidden.
_Avoid_: player strip

List sort:
The single-choice order of a flat *GUI Library panel* list: Title, Author on Audiobooks, Newest, or Oldest. Exactly one is active per destination, and it is sticky per destination.
_Avoid_: date order (for the control), sort pill

Queue playback panel:
The root-composed Panel in the Queue column. It owns the visual slot and transport when the Queue column is visible; the TUI also owns the header row above the artwork: the playback-target indicator and the right-aligned status word, with the now-playing title between them. The GUI paints no header row: the artwork is the panel's topmost content, directly under the window's global header (the Library top bar, mounted in app.rs), and the playback-target control, the collapse control, and the target chooser live in the Queue footer band; no GUI surface paints the now-playing status word. It remains while idle, when the visual slot and transport collapse.
_Avoid_: now-playing panel

Now-playing title site:
The one shell-projected location that carries the active item title. It is `Header` while the header row carries it. It is `Artwork` only after the composed title on the queue artwork painted in fact. The header says `Now Playing` while `Artwork` is the site. Uncertainty keeps the site at `Header`.
_Avoid_: title location, title host, overlay site

Queue artwork title overlay:
The static title and optional context composed onto the queue card artwork for the active item. It differs from the plain cached artwork. It holds no time-varying playback information. It carries the title only after its composed artwork painted, as shown by the Now-playing title site.
_Avoid_: overlay (bare), artwork label, logo

Resize drag hold:
The rule that no image composes or re-encodes on the sync thread while a pointer drag moves panel geometry. The two drags are the queue-column boundary drag and the Library wide-split drag. The Interactive Component that owns each gesture holds the live bit (`is_resizing`); the shell never mirrors it. The shell resolves the two bits into one hold flag (`refresh_resize_drag_hold`) and passes it to every image projection keyed on panel geometry. While the hold is on, a changed artwork box shows the loading placeholder and builds nothing. The settle window (150 ms) debounces the re-encode: it runs once, after the drag has been quiet, at the settled box. Invariant 20 owns the rule and names the tests.
_Avoid_: debounce (names the settle window only, not the rule), throttle, freeze, drag lock, image pause

Selector row:
The Library panel slot for one browse pill bar. A letter range, group, bucket, section, or the Feeds watched-filter pills followed by feed groups are examples.
_Avoid_: selector bar

Fact pill (GUI):
A short Hero fact in a pill in the Hero's header band, such as a year, a genre, a runtime, or a count. A pill may link to a provider page. The Hero's longer facts sit in fact rows of the detail block instead.
_Avoid_: chip, tag, badge

Branch swatch (GUI):
The flat colour square on a branch row of a *GUI Library panel* tree that tells it apart from its siblings. It carries no meaning and no artwork.
_Avoid_: chip, colour chip, tag

Leaf well (GUI):
The recessed block that holds the leaf rows of one open parent in a *GUI Library panel* tree.
_Avoid_: tray (the *Tray* is the desktop status icon), card

Hero backdrop (GUI):
The Hero's own art, heavily blurred into soft colour fields, behind the header and the detail block at the full width of the Hero pane, fading into the pane's background towards the bottom. The core bakes it as one opaque JPEG on the `backdrop/` art path, so the window uses no opacity, gradient, or filter. It is not a glow: no halo, shadow, or tint. It differs from the dimmed scrim of the Library Hero overlay and from a CSS blur filter.
_Avoid_: glow, background image

Hero header:
The Wide Library panel slot for selected-item facts and artwork. Its closed content-derived shapes are Landscape (artwork above text), Portrait and Square (text beside artwork). The panel derives the shape from the artwork policy. A destination never selects an arm.
_Avoid_: hero variant

Workspace:
The optional Wide Hero pane slot for one optional header row, one optional Selector row, and one constituent-item list. Tracks, episodes, or chapters are examples. The Library panel owns its box, surface, and placement.
_Avoid_: detail workspace

Wide hero:
The sole Wide arrangement for hero-bearing browse surfaces. The selected-item hero or provider-owned detail workspace takes the *Hero pane* on the left. The one-column Library browser and its pills take the browser rail on the right. It applies only when the shared width breakpoint and minimum-height guard hold. Otherwise the standard fixed-row browser stays active and detail opens through the Library Hero overlay.
_Avoid_: separate detail block, split, side-by-side, hero-on-side, hero-on-left, hero-on-right

Artist page:
The *GUI Library panel*'s Music Hero state for a picked artist. A press on an artist row makes that artist the Hero's subject. The Hero then paints the artist's facts, the albums of the artist in the union's order with their cached tracklists, and Play and Enqueue actions on the albums. It is session state: the core keeps the picked artist's key per Music library for the session and saves nothing, so a restart shows an album again. It differs from the TUI's *Artist root*: the Artist root is the TUI's selectable tree row, not this Hero state.
_Avoid_: artist detail page, artist screen, artist hero

Hero pane:
The fixed `#1e2326` slot `BgDim` dark sheet of the Wide hero pane that holds the hero. It is the container surface itself, apart from what paints inside it. The sheet is fixed in both focus states. It does not lighten with the focus bit of the panel. It is the same dark chrome that the Library Hero overlay paints when it shows the same hero over a non-Wide browser.
_Avoid_: recessed box, hero panel, detail panel

Main content box:
The `#272e33` `Surface::MainContentBox` resting slot `Bg0` inset in a Hero pane or Library Hero overlay. It holds kind-dependent body content at one shared padding value. It holds overview text and, for a Movie in the Wide Hero pane, the Cast and crew table in the same box. It differs from the fixed dark Hero pane sheet it sits in. The pane is the outer container fill. The box is the inner content inset.
_Avoid_: overview box, recessed box

Provider-link row:
The Movie metadata row that joins the names of its declared provider links. It renders after the release-date, runtime, and genre rows. Each name is plain text unless the terminal declares hyperlink support and its URL is an `http` or `https` URL with no control bytes. Eligible names use an OSC 8 hyperlink and stay in the same row. The row stays plain text in the Library Hero overlay.
_Avoid_: external-links row, link list, clickable links

Cast and crew table:
The Wide Hero pane table of Movie people in the Main content box. It has one name column and one shared role column, right-aligned at the right edge of the box. It has no header or separator. It lists every person that the server reports. Every Director comes first in provider order. Then every remaining person follows in provider order without regard to type. Nothing is capped. An empty role falls back to the provider type of the person. A blank row and then a line of block characters in sage green separate the overview text from the first row of the table. The table starts at the first content row of the box when no overview exists. The box scrolls when content exceeds its height.
_Avoid_: credits list, cast list, detail table

Render Component:
A `crates/mbv-render/src/components/` unit. It takes a typed content model plus a `Rect` and, for Ratatui, a `&mut Buffer` or `Frame`. It paints and computes its own geometry in that `Rect`. Components consume semantic theme roles or component style policies. They never take arbitrary `Color` or `Style` passed in from a screen.
_Avoid_: component (bare), interactive component, screen, arrangement

Interactive Component:
A TuiRealm `AppComponent` under `crates/mbv-components/src/`. It owns the local presentation state, input interpretation, updates, rendering, and geometry of one separately routed surface. It returns typed requests for work outside its authority.
_Avoid_: component (bare), controller, render component, widget

Keyboard Router:
The one keyboard routing authority, in the `UiRoot` Interactive Component (ADR 0023). It observes every chord without regard to focus. It resolves each chord against ordered policy to one of the ADR 0002 outcomes. They are `Command`, `Swallow`, `FallThrough`, or a `Deferred` context-sensitive candidate. `FallThrough` lets the typed request of the focused Interactive Component stand. Exactly one exists.
_Avoid_: input handler, dispatcher, context stack, key policy (the policy is data the router evaluates, not a second router)

Arbitration fold:
The one central pure combination (`arbitrate_key`, ADR 0023 amendment). It combines the Keyboard Router outcome and the leaf disposition of the focused component for the same tick. It produces a final disposition and the requests to dispatch. It owns no policy and resolves no chord. It is not a second Keyboard Router. It is the only place where a local claim suppresses a context-sensitive candidate.
_Avoid_: second router, dispatcher, message filter

Global chord:
A key combination with meaning that does not depend on the focused surface. The Keyboard Router therefore claims it and no Interactive Component interprets it. A selection-dependent chord (`.` for the context menu) is not global, even though every destination binds it.
_Avoid_: global key, hotkey, shortcut (bare — a shortcut can be leaf-local)

UI command:
The nested command the TUI resolves a key chord into. A UI command has two levels. The outer level says who owns it: `Shell(ShellCommand)` for the shell `Model` and `App(AppCommand)` for the `App`. The inner level groups the `App` commands by domain, and each domain carries one typed intent enum. They are `VisualIntent`, `PlaybackIntent`, `NavigationIntent`, and `PanelIntent`. The Keyboard Router produces one, and `App::dispatch` has one arm per domain. It stays inside the terminal application and never crosses the ctrl protocol. It differs from *Transport command*, which is the Player-owner protocol concept.
_Avoid_: transport command, playback command, navigation command, command (bare)

`component` state:
The middle interactive-surface ledger state. An Interactive Component paints the surface in it. The shell still mirrors `App` state or legacy input still forwards, or both. `App` teardown stays pending as group 5.
_Avoid_: migrated (until the mirror and legacy handler are removed)

Arrangement:
A `crates/mbv-render/src/arrangements/` unit. It takes a typed content model plus a `Rect`. It places one or more components. It owns breakpoints and rect splitting. Arrangements sit between screens and components in the render order (`screens -> arrangements -> components`).
_Avoid_: layout (bare), component, screen

Variant:
A centrally owned closed visual form. Its arm derives from content or state open to every caller. A caller-selected arm with only one user is a defect, not an endorsed pattern. Conform that caller or broaden the shared content type. The Hero header derives Landscape, Portrait, or Square from artwork policy. The Library panel derives its Wide Hero arrangement from shared geometry.
_Avoid_: mode (reserved for Panel mode), option

Policy:
A centrally owned rule. It derives a closed style or behavior choice from shared content or state. It is not a caller-selected escape hatch. A policy value with one caller or one user is a defect to remove, not approved vocabulary. Policies own their geometry and painting results.
_Avoid_: config, options, flags (bare)

Bespoke surface:
A named Interactive or Render Component needed only after the shared Panel, slot, arrangement, and content vocabulary truly cannot express a surface. It records the reason and has buffer coverage. It is not a caller-selected variant arm, exemption, or second composition path.
_Avoid_: one-off, special case, exception

Sidebar:
An anchored full-height destination rendered at a fixed width from one edge of the window (code: `render_panel_shell_at`, whose rect is literally named `sidebar`). It differs from a popup, a centered dimmed-backdrop overlay (code: `render_modal_frame`). The Feeds-management, multiselect, library-routes, save-playlist, and confirm dialogs are examples. The four sidebars are Search sidebar, Settings sidebar, Sessions sidebar, and Help sidebar. Feeds management is a popup nested in the Settings sidebar, not a sidebar itself. It exists only while Settings is open.
_Avoid_: panel (reserved for Library/Queue), screen, overlay (bare), full-window destination

Search sidebar:
The global cross-library search surface. It filters to navigable media types (Series, Episode, Season, Movie, Audio, MusicAlbum, MusicArtist). It has an optional type filter pill and per-query result deduplication.
_Avoid_: library search, global search (bare), omnibox

Watched filter:
The All, Played, and Unplayed selector in the Feeds tab (`w` key). It filters feed entries by their played flag. Audiobookshelf podcast browsing has a matching All, Played, and Unplayed episode filter.
_Avoid_: played filter, hide watched, unwatched filter

## GUI window data

Window section:
One named part of what the GUI window paints. The *Client core* sends it with its own revision, and the window keeps it in its own store. A batch that carries a section replaces the window's value at the carried revision; a batch that omits it leaves the window's value alone. The section names the one fact or projection the window paints from it, so the Client core and the window never mirror a section's value in a second shape.
_Avoid_: frame section, slice

Section batch:
The one update that carries the window sections that changed in one tick. The *Client core* sends at most one batch per tick, on the one `mbv://sections` event. The full batch that answers `sync` carries every present section at its current revision; it is the one form that may be called a snapshot.
_Avoid_: frame, snapshot (except for the full batch that answers `sync`)

Playhead anchor:
The position, runtime, paused state, and active slot that the *Client core* sends on a discontinuity. The window stamps the anchor when it receives it and predicts the position from it between anchors. A new reported sample that leaves the prediction past the tolerance re-anchors; a report without a new sample never moves the prediction.
_Avoid_: progress tick, position update

## GUI components

List base:
The GUI component level that owns every list mechanic once: the viewport and its virtual window, the rows and their roles, hover and the context menu, press and activate, the notices, and the optional capabilities. It is generic over a source that gives a key type and a level-owned extra type, so a Library row carries no Queue data. Its children are the *Library list*, the *Queue list*, and the *Workspace list*. The levels are `crates/mbv-gui/src/window/components/list.rs` and `list/`.
_Avoid_: list component, list widget, row list

Library list:
The *List base* level for the *GUI Library panel*'s lists. It adds the row art scope, the filter and sort hookup, the letter headings and the *Letter rail*, the list header *Bar base*, and the Library key map. Its children are the *Flat list* and the *Tree list*. It is a list level, not the panel itself.
_Avoid_: library list component, destination list, browse list

Flat list:
The *Library list* level that paints top-level rows only. Home, Emby (Favourites included), Audiobooks, Podcasts, Feeds, Search, and the Shows New and Upcoming views use it.
_Avoid_: flat row list, single-level list, simple list

Tree list:
The *Library list* level that adds expand and collapse, the `Field` row for a rename draft, and child loads on open. Music, the Shows All view, and Playlists use it. It paints the child rows of an open parent as one group: the group carries a rail at its left edge, the group's branch rows carry the *Branch swatch*, and the group's leaf rows sit in the *Leaf well*.
_Avoid_: nested list, hierarchy list, tree widget

Queue list:
The *List base* level for the Queue panel and the folded queue. It keys rows by `QueueSlotId`, and it adds the ordinal, the progress ring, the now-playing and marked fills, `reorder`, and `active_row`.
_Avoid_: queue panel, queue rows component, queue widget

Workspace list:
The *List base* level for every Hero list band and the Music artist page. It adds the column grid, the header row, the playing bars in the number cell, and the `Heading` rows of a grouped body.
_Avoid_: workspace table, detail table, track table

Hero base:
The GUI component level that paints one `GuiHeroFrame`: the header band, the detail block, the artwork, the overview, the cast, the actions, the favourite heart, the backdrop, and the optional *Workspace list* body. A Hero carries data only, never an `Element` or a child slot. It is `crates/mbv-gui/src/window/components/hero.rs` and `hero/`.
_Avoid_: hero component, hero painter, hero frame (the frame is the data)

Control base:
The GUI component level that owns one press, hover, focus, and disabled look for a button, icon button, text button, tab, pill, switch, checkbox, pick button, and hover action. A consumer passes the control's data and its intent sink, never its own `button` markup.
_Avoid_: button component, control widget, control kit

Field base:
The GUI component level that owns a text input, its draft, its clear control, its commit and cancel keys, and its focus while open. A consumer passes the field's data and its intent sink, never its own `input` markup.
_Avoid_: input component, text field widget, textbox

Popup base:
The GUI component level that owns an anchored card, its open and close, and the outside press that dismisses it. Its children are *Menu* and *Dialog*. It paints above the window's other content.
_Avoid_: overlay, popover component, modal widget

Bar base:
The GUI component level that paints one horizontal band from data: a lead slot, a title slot, and trail slots, at the bar's height and through its tokens. A consumer passes the slots as data, never its own bar markup.
_Avoid_: header component, footer component, bar widget

Settings row:
The GUI component level that paints one Settings row: its label, its detail, and exactly one *Control base* control or *Field base* field. A Settings row is not a list row and holds no list mechanics.
_Avoid_: settings row component, settings item, option row

Panel base:
The GUI component level that owns a framed region's frame, divider, fold, and collapse. It is not the TUI's *Panel*, which is a root-composed region; the GUI's use of it is a component level. The player panel and the collapsed rail and compact strip use it.
_Avoid_: Panel (reserved for the TUI's root regions), pane, panel widget

List intent:
The window's neutral request over a list: a `GuiListIntent` pairs the list's opaque `GuiListId` with a `GuiListAct` keyed by the row's stable `GuiRowKey`, and the *Client core* resolves it to the destination's own behaviour. A `GuiHeroIntent` carries the Hero's list and a `GuiHeroAct` the same way. A `GuiPointerAct` carries the semantic `RegionTarget` and the gesture. The window names no destination in any of them.
_Avoid_: list command, row command, pointer point

## Audiobookshelf

Podcast:
An Audiobookshelf podcast show or one of its downloaded episodes. The word never means an Emby library. Emby has no podcast feature. A Channel or `podcasts` collection library from an Emby addon receives only generic Emby handling with no podcast behavior.
_Avoid_: Emby podcast, Emby channel, podcast library (bare), podcast channel

Audiobookshelf library:
One Audiobookshelf library shown as a peer tab. It resolves one time into a podcast kind or a book kind at tab selection. Book and Audiobookshelf podcast libraries interleave as peer tabs in the server `/api/libraries` order, exactly as Emby libraries do. No type partition or reorder applies. Identity is Service kind plus library ID.
_Avoid_: ABS library, audiobookshelf collection, podcast library (as kind)

Downloaded podcast episode:
An Audiobookshelf podcast episode stored as downloaded media. It is identified by its `libraryItemId` and `episodeId`. It differs from an RSS FeedEntry and from a remote podcast episode that Audiobookshelf did not download.
_Avoid_: feed episode, podcast item, track

Audiobookshelf show:
One podcast show (series) in an Audiobookshelf podcast library. It is identified by Service kind plus `libraryItemId`. It holds title, author, cover path, and a paged list of downloaded episodes.
_Avoid_: podcast, show item, ABS show

Audiobookshelf book:
One audiobook in an Audiobookshelf book library. It is identified by Service kind plus `libraryItemId` only. Books have no episode identity. It carries title and cover path. It carries the raw author credit (`author_display`) and its first-listed-author surname sort key (`author_sort_key`, through `human_name`, with fallback to the raw credit). It carries book-relative `chapters[]` and `audioFiles` detail. Queueing projects the whole book as one item and one continuous mpv timeline across its audio files. Chapter rows seek in absolute terms against that merged timeline.
_Avoid_: audiobook item, book episode, track

Audiobook chapter:
One book-relative seekable range `{start, end}` in seconds across the whole book timeline, as Audiobookshelf `chapters[]` reports it (it can span audio files). mbv renders each as a first-class row and issues one absolute seek to `start` on the merged timeline on activation.
_Avoid_: track, segment, file part

AudiobookshelfItem:
The nested Audiobookshelf shape of a QueueItem. It is `Episode(AudiobookshelfQueueItem)` or `Book(AudiobookshelfBookQueueItem)`. Ownership follows the QueueItem variant. Shape questions follow the inner variant.
_Avoid_: ABS item, episode-or-book

AudiobookshelfBookQueueItem:
The QueueItem snapshot of a book. It holds content identity, presentation, progress, completion, and Service-scoped artwork identity keyed by `libraryItemId` only. It is a sibling of `AudiobookshelfQueueItem`, never an `episode_id` option. It carries no credential, server URL, playback-session ID, resolved source, or request headers. It matches the redaction boundary of the episode item.
_Avoid_: ABS book item, audiobook episode, book queue entry

AudiobookshelfQueueItem:
The QueueItem snapshot of a downloaded podcast episode. It carries content identity, presentation, progress, completion, and Service-scoped artwork identity. It carries no credential, server URL, playback-session ID, resolved source, or request headers. It is eligible only for Player owners (Owner process, packaged mbvd) with Audiobookshelf setup and credential.
_Avoid_: Audiobookshelf episode, ABS item, feed entry

Audiobookshelf playback session:
Short-lived Audiobookshelf lifecycle state. It opens to resolve and play one episode or one book and to synchronize its progress. It is neither an Emby Session nor an mbv Playback run. It is made just in time for the active slot. Close is bounded and finalized before the next session opens. Monotonic wall-clock listening time accrues only while not paused. Episode sessions use `libraryItemId` plus `episodeId` as key. Book sessions use `libraryItemId` only.
_Avoid_: session, playback run, Emby session

## Feeds

Feeds Service / Feeds tab:
The built-in Feeds Service of mbv and its Feeds tab. They manage RSS and Atom FeedSubscriptions and their FeedEntries. This differs from an Emby homevideos feed view.
_Avoid_: feed view, Emby feed, homevideos feed

Emby homevideos feed view:
The grouped feed-like browse surface of an Emby homevideos library, for example a configured YouTube tab. It differs from the Feeds Service and tab. `restore-feed-group-inline-expansion` concerns this Emby homevideos feed view, not the Feeds Service tab.
_Avoid_: Feeds tab, Feeds Service, RSS subscription

FeedSubscription:
A user subscription to one RSS or Atom feed. It holds display name, URL, and FeedKind. It is stored per user in local `config.toml` as `[[feeds]]`. Fetched entries and fetch metadata are not stored. Edit never changes the URL. A changed URL is a new subscription. YouTube channel URLs are normalized to RSS on subscribe.
_Avoid_: feed config, channel, subscription config

FeedKind:
The Audio or Video classification of a FeedSubscription. It is inferred from enclosure MIME types when present (mixed or absent defaults to Video). The user can edit it. It governs queue admission for entries that carry no MIME type of their own.
_Avoid_: feed type, media type, category

Feed platform:
The known service that serves a FeedSubscription. mbv reads it from the subscription's URL alone, with no network request. The known platforms are YouTube, SoundCloud, Spreaker, Audioboom, Patreon, Substack, Spotify (the Spotify for Creators feed host), Odysee, PeerTube, and Internet Archive. Nine show by their host. PeerTube shows by its feed path and filter parameter, because every PeerTube instance has its own host. A generic feed has no Feed platform. It differs from the *Emby homevideos feed view*, which always shows the Emby mark.
_Avoid_: feed source, feed provider, platform (unqualified)

FeedEntry:
One parsed item from a subscribed feed. Identity is guid, else enclosure-URL hash, else title plus pub-date hash. It carries enclosure URL, link, mime type, pub_date, duration in Emby ticks, description, and the normalized subscription URL as `feed_id`. That URL is the stable identity used by local feed-entry state. Each entry carries local `position_ticks` and `played` playback state. It is restored from the local state directory and updated on playback lifecycle events (stop, pause, seek, EOF). Entries never report progress to Emby. Queued FeedEntries are owned snapshots. Deletion of the subscription leaves them playable for the life of the Bound queue.
_Avoid_: episode, post, feed item, rss item

## Remote sessions

A client can also reach playback on another device. It is found through Emby and not through the Owner process. The Owner process is never a remote session. This relation differs from Attach above, even though both involve one process that reaches a Player owner over a socket.

Session:
An Emby-tracked record that some device plays something. It exists apart from mbv, including for non-mbv devices. It is what the Sessions sidebar lists. Emby Sessions can advertise a private-LAN control port in `supported_commands` (`mbv-direct-tcp-port`).
_Avoid_: connection, stream, remote instance

Session watch:
Retired term. An Emby Session without a direct endpoint becomes a *Session output* of the Owner when the user selects it. No Client watches the Session of another device.
_Avoid_: Session watch

Direct remote control:
A client with its own control-socket connection to the Player owner of another device. Connect moves only control: the client sees and edits the queue of the connected Player owner, and the music stays where it plays. Disconnect returns the queue panel to the local Owner queue and leaves the peer playing. It gives the same queue management as local playback, that is reorder, remove, and all of it. The device stays the connected row in the Sessions sidebar. Attachment does not erase that. The Owner process is never Direct remote control. Copying a queue between Player owners is *Queue handoff* or *Take*, never connect.
_Avoid_: green pill, remote takeover, queue management (alone)

Queue handoff:
The Client action that copies the local Owner queue and its position to a directly reachable peer Player owner, starts the copy there, and stops local playback. It needs playback on the local Owner. It asks for confirmation before it replaces a populated peer queue. It never stops the source until the peer plays. It stays connected to the peer when it succeeds. It differs from *hand-off*, which moves the active slot between the *Playback outputs* of one Player owner. The reverse action is *Take*. Both actions are the user-facing faces of *Queue transfer*.
_Avoid_: hand-off, push queue, copy on connect

Take:
The reverse of *Queue handoff*. The Client action that copies the queue and its position of a directly reachable peer Player owner to the local Owner, starts the copy here, and stops the peer. It works from a Sessions-sidebar row with or without a connection. It needs playback on the peer. It asks for confirmation before it replaces a populated local queue. It never stops the peer until the local Owner plays. It disconnects from the peer when it succeeds from a connection.
_Avoid_: queue handoff (for the reverse), pull queue, control takeover

Queue transfer:
The code-facing name (`queue_transfer`, `PendingQueueTransfer`) for the pending copy machinery that *Queue handoff* and *Take* share: one Player owner's queue and its position are staged while the confirm prompt is up, sent to the target, and settled in the tick phase that observes the start slot. The user-facing actions for its two directions remain *Queue handoff* and *Take*.
_Avoid_: queue sync, queue move

Queue scope:
Retired term. Each Player owner keeps its own queue. The queue panel shows the queue of the connected Player owner, or the local Owner queue when no peer is connected. Connect moves control only; *Queue handoff* and *Take* copy a queue. In the GUI the Queue chooser now picks the shown entry; it is not a Queue scope.
_Avoid_: split view, pill state, Local scope, Remote scope, scope pill, scope switching, Queue scope

Library route:
A stored per-library assignment that sends playback of that library to a selected device. It is set from the library-routing picker and not from the Sessions sidebar. It is stored as `lowercased name -> tcp://host:port` endpoint (device name is transient in the picker and resolves at once to an endpoint before storage). It is independent of Session output and Direct remote control. Connection through the Sessions sidebar tears down an active route first. F2 Settings manages routes. Hand edit of `config.toml` is supported. Malformed non-`tcp://` values are logged and skipped.
_Avoid_: routing, daemon route

## Cast

Cast receiver:
A Google Cast device found on the LAN through mDNS. It appears as a row in the F3 target panel with Emby sessions. It is identified durably by its advertised identifier across address changes and not by a stored host or port. It is called a cast target once mbv attaches to it. That is the receiver in its role as the *Playback output* of the Owner.
_Avoid_: chromecast device, TV, cast device

Cast attachment:
The relation of a Player owner to the Cast receiver that is its *Playback output*. Selection of one makes that receiver the output of the Owner. A receiver becomes the output only by explicit user selection. The Owner never selects a receiver at start. When local playback is active, the Owner hands it over. It connects to the receiver first. Only after the connect succeeds does it stop the old output. It then loads the active slot on the receiver at its position. Playback targets are mutually exclusive. A cast output, an Emby Session output, a direct remote, and a library route cannot be active at one time. A Session selection while a receiver is the output is a hand-off. When the user selects a Direct remote while a receiver is the output, the Owner stops the receiver and returns to local playback. While the output is a receiver, the Owner reconnects after a dropped connection. It joins the running receiver app and does not launch it again. It differs from Attach above. It is not a ctrl connection and makes no Client relation, even though both name one process that reaches a playback target.
_Avoid_: attach (bare, without "cast"), cast session, cast connection, Queue handoff

Dispatch:
Retired term. The receiver holds no queue of its own. The Owner loads the active slot on it and advances through the canonical queue. Use *Playback output* and *Cast attachment*.
_Avoid_: Dispatch, dispatched queue

Uncastable:
An item that the mbv queue holds and that cannot go to a cast receiver. It has no retrievable media URL. It has a credential that lives only in a request header. For Audiobookshelf, it can be a multi-file book whose position has no form on a receiver without harm to its stored resume point. It is reported to the user by name and reason and not replaced or dropped in silence. It differs from Unplayable item, which never enters the queue of a Player owner at all.
_Avoid_: unplayable (cast), unsupported item, skip reason

TV content mode:
One selectable mode of the top-level pill row of a TV library. It is `Latest`, `Upcoming`, an alphabet range (`A-I`, `J-R`, or `S-Z`), or `All` (small libraries only). The row appears only at the top browse level while not searching. `Latest` is a flat episode list that plays directly. `Upcoming` is a flat list of *Upcoming premieres* that open their series. The selected mode is part of the sticky library position. It follows `tv-library-content-modes`.
_Avoid_: TV pill (for the mode), TV range (for the whole row), TV tab (for the mode)

TV letter range:
The TV-only set of alphabet range pills. They are `A-I`, `J-R`, and `S-Z`. `A-I` sorts names before `J` and includes non-letter names under a `#` in-list header. `J-R` spans from `J` up to but not including `S`. `S-Z` spans from `S` onward. They are offered above the pill threshold instead of the movie library ranges. They follow `tv-library-content-modes`.
_Avoid_: TV alphabet (bare), letter pill (for the set), movie range (for TV)
