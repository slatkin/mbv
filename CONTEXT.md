# mbv

mbv is a media client for Emby, Audiobookshelf, and Feeds. It browses catalogs and plays media through its GUI window. Every local launch attaches to the per-user Owner process. That process is the only local Player-owner host. Stay-alive controls whether that process outlives its Clients.

## Services

### Service
One of the singleton media integrations in mbv. The seven kinds are Emby, Audiobookshelf, Subsonic, Filesystem, OPDS, Feeds, and Snapcast. Each kind exists at most one time in mbv. Feeds is always present, even with no subscriptions, and Filesystem is always present, even with no folder. A Snapcast Service is a *Management Service*, not a Remote Service.
_Avoid_: account, provider, backend, source, Source

### Remote Service
An Emby, Audiobookshelf, Subsonic, or OPDS Service at a configured server. It uses its own Service credential for authorization.
_Avoid_: account, remote provider, backend

### Subsonic Service
The Remote Service that connects mbv to one Subsonic server for browsing and playing music. It is a singleton Service beside Emby and Audiobookshelf. Its setup is a server URL, a username, and a password. The password is its Service credential, carried on each request as the token that hashes the password with a fresh salt. Each of its music folders is a Music library destination of its own kind.
_Avoid_: gonic, Navidrome, Airsonic (brand names; write Subsonic server), Subsonic provider, Subsonic backend

### Filesystem Service
The singleton Service that turns folders on this machine into Music libraries. It is the seventh Service kind, and it sits directly after Subsonic. It has no server, no Service credential, and no test against a remote system. It is always present, also with no folder, and its failure changes no other Service. Its folder list is `[filesystem] folders`, with a `[filesystem] revision` that every add and every remove raises and that the local Owner follows, and the layout of its libraries is `[filesystem.music]`. Its Service state is Not configured with no folder, Disabled while the Service is off, Ready when one added folder can be read, and Unavailable when no added folder can be read. It is never Connecting and never Needs authentication. Its Settings page is the folder list with Add and Remove and the Library layout pick, and it carries no connection form and no Save. Removing a folder deletes no file on disk and keeps its tracks in the queue.
_Avoid_: local filesystem service, folder provider, local media service

### Filesystem library
One added Filesystem folder. Its library identity is a Music library reference of the Filesystem kind, where the id is that folder's absolute path as text, exactly as the configuration saved it, so a folder's id never matches a Subsonic id. Its group, album, and track ids are paths relative to the folder root, with `/` as the separator. Its `[filesystem.music]` levels shape it into Music rows of its own kind, as a Subsonic folder is shaped. A folder that the configuration reads with a relative path, or with an entry that is not text, is logged by name and skipped, so it is no library.
_Avoid_: local library, music folder (a folder is a library only after it is added), folder tab

### Shared track
A Filesystem track that the local Owner process serves over HTTP to a remote Player owner or a Cast receiver, for playback only. The Owner mints one 32-hex-character token for the track and keeps it in memory only: the share URL `http://<address>:<port>/fs/<token>` is the whole authorization, and the queue item carries it in place of the file. The listener answers `GET` and `HEAD` on `/fs/<token>` with the file's bytes, its content type from the file extension, and one byte range. It binds no listener until the first share, and a token ends when its folder leaves the list, when the Service is disabled, or when the Owner exits. A second share of one path returns the same URL, and a share request answers every track or none. Packaged mbvd shares nothing and plays the share URL that it holds. No log line and no `Debug` form carries a token.
_Avoid_: local file, share link, shared file

### OPDS Service
The singleton Remote Service that browses and downloads ebooks from one OPDS 1.2 catalog server. It is a `mbv_config::Service` beside Emby, Audiobookshelf, Subsonic, and Feeds, and it is driven from `mbv-client-core`, which links `mbv-opds` for the Atom XML client. Its password is its *Service credential*, kept in the `0600` secret file `opds.json` and never in `config.toml`. It holds no playback coupling: it never names `mbv_queue::ServiceKind`, never makes a QueueItem, and never touches `mbv-owner`, `mbvd`, `mbv-ctrl`, or `mbv-daemon`. It differs from a *Management Service*, which holds no media at all, and from the *Snapcast Service*, which manages playback devices.
_Avoid_: OPDS player, OPDS queue (OPDS has no playback or queue coupling)

### KOSync
The reading-progress synchronization protocol that an OPDS server may expose at `/kosync/`, as Calibre-Web-Automated serves it (KOReader sync). It authenticates with HTTP Basic Auth under the OPDS *Service credential*, and it identifies a book by the KOReader partial-MD5 document checksum, so progress follows the file and not the catalog entry. mbv probes `/kosync/users/auth` when the OPDS Service connects: a 2xx answer enables two-way sync, and a 404 or 503 answer turns sync off without failing the OPDS Service. It is a capability of that Service and not a Service of its own.
_Avoid_: KOSync service (KOSync is a capability of the OPDS Service, not a separate Service)

### Service setup
The act that establishes a Remote Service. It validates the server and the Service credential with success. mbv starts without Service setup.
_Avoid_: app login, account creation, onboarding

### Service-independent startup
The guarantee that mbv shows its GUI window before any Remote Service authenticates. Each configured Remote Service starts on its own after the first frame. Failure of one Service does not delay another Service. Feeds needs no Remote Service.
_Avoid_: no-auth mode, offline mode, provider mode

### Services view
The *Settings screen*'s Services group: the non-selectable Services heading and the seven Service pages beneath it (Emby, Audiobookshelf, Subsonic, Filesystem, OPDS, Feeds, Snapcast), one page per Service, each page carrying its Service's state and Enable toggle. mbv opens the screen on it at start when no enabled Remote Service is configured and the Feeds Service has no subscriptions, at the group's first page (Emby).
_Avoid_: login screen, setup wizard, authentication gate, Sources, Services section (for the heading alone)

### Service state
The current availability of a Remote Service. The six values are Not configured, Disabled, Connecting, Ready, Needs authentication, and Unavailable. Disabled and Unavailable keep stored credentials. Needs authentication means the Remote Service rejected the credentials.
_Avoid_: login state, account state, online status

### Service replacement
The change of a Remote Service to a different server. It invalidates queued and stored state that belongs only to the prior setup. It preserves unrelated state in mixed queues, for example Feed entries and items of another Service.
_Avoid_: reconnect, migration, account switch

### Service removal
The deletion of a Remote Service setup, credential, and local state. The Service returns to Not configured. Only state owned by that Service is purged. Queued and stored media of other Services remain.
_Avoid_: logout, disconnect, disable

### Service credential
A secret from Emby, Audiobookshelf, Subsonic, or OPDS that authorizes mbv to that Service. It belongs only to that Service. The Local Owner stores it in a per-Service secret file with mode 0600. It never lives in `config.toml`. Packaged mbvd takes it from its queue as a Queue credential, and holds it in memory only.
_Avoid_: account credential, mbv token, control token

### Queue credential
The Service credential that a Client sends with a queue edit to packaged mbvd. It belongs to one Service kind: the Audiobookshelf API key, or the Subsonic username with one token and salt pair. Emby is not a Queue credential; packaged mbvd keeps its own Emby setup ([ADR 0049](docs/adr/0049-packaged-mbvd-keeps-its-own-emby-setup.md)). The Client builds it from the Service setup that it holds. Packaged mbvd holds at most one Queue credential for each Service kind, in memory, for its current queue only, and it writes it to no file. A queue replacement installs the set it carries. An add with the same account refreshes the secret, and an add with a different account is rejected with a reason that names the kind. A credential leaves with the last slot of its kind, and a restart drops every credential. [ADR 0048](docs/adr/0048-packaged-mbvd-takes-service-credentials-from-its-queue.md) holds the decision.
_Avoid_: queue token, owner credential, connection credential, attached secret

### Control credential
A secret owned by mbv. The Owner process uses it to admit Clients. It works apart from all Service credentials. It grants control access. It grants no identity and no login. Packaged mbvd does not use it. Unix-socket filesystem permissions and trusted-LAN reachability are its access boundaries ([`ctrl-protocol`](openspec/specs/ctrl-protocol/spec.md) spec).
_Avoid_: Emby token, API key, login token

### Service-owned state
Local state with a remote-native identity that is valid only for one Remote Service setup. Repair of authentication preserves it. Replacement or removal of the Service invalidates only state owned by that Service. It preserves unrelated Services and Feeds.
_Avoid_: provider cache, account state

### Setup generation
A per-Service counter that rises in order. It guards late async setup completions. Every replace, retry, and setup attempt raises it. A completion applies only when its generation matches the current run.
_Avoid_: setup version, auth generation, connection ID

### Service mark
The brand mark that names a Service destination in the GUI Library list header, in place of a text title. An Emby destination shows the Emby mark. An Audiobookshelf destination shows the Audiobookshelf mark. A Subsonic destination shows the Subsonic mark. On the Feeds tab, the mark is the Feed platform's mark when every checked FeedSubscription shares one, and the RSS mark in every other case. Home and the Playlists screen show a text title instead. It is not the Multi-selection *Mark*.
_Avoid_: Mark (that is Multi-selection membership), badge, logo

### Owner admission / Service eligibility
The rule by which a Player owner accepts a QueueItem into its Bound queue. It tests media kind, that is audio against video. It tests whether the required Service credential is available to that owner process. The Local Owner tests whether the Remote Service setup and credential are loaded. Packaged mbvd admits an Emby item when its stored Emby runtime is loaded, and an Audiobookshelf or Subsonic item when the queue holds, or the edit carries, a Queue credential for that item's kind. It tests whether ctrl peers negotiated transport for that item kind. A Filesystem item is admitted when the owner can play it: the file at its own path on the machine that holds it, when an added Filesystem folder contains that file and it is audio, or the item's share URL in every other case. Packaged mbvd admits a shared Filesystem item with no Queue credential, and it rejects an unshared one from another machine with a reason that names Filesystem. Audio-only owners admit only the audio subset of a mixed submission. `daemon_admits` (`crates/mbv-daemon`) owns the per-Service rule.
_Avoid_: owner capability, queue capability, supported kinds

### Management Service
A Service that manages playback devices rather than providing media. It holds no media, makes no QueueItem, and takes no part in Owner admission, Service browse dispatch, or a Bound queue.
_Avoid_: control service, device service

### Snapcast Service
The Management Service that connects mbv to one Snapserver for multi-room audio control.
_Avoid_: sync service, snap server (write Snapserver)

### Snapcast screen
The GUI Client screen that shows the Snapserver's groups, Snapclients, and streams and carries their controls. It takes the Library panel's slot, with the Queue still visible. The top bar's Snapcast icon opens and closes it on a right-click; a left-click on the icon toggles this machine's connection (the Connect-to-Snapserver shortcut). The Service's own settings sit on its page under the Services heading of the Settings screen.
_Avoid_: Snapcast section, Snapcast tab, Snapcast list screen

### Snapcast group
A Snapserver group of Snapclients playing one stream together. Volume follows the group's members proportionally.
_Avoid_: room group (the mockups may say room; the domain term is group)

### Snapclient
One playback client registered on a Snapserver, including this machine when *Play here* is on.
_Avoid_: Client — Client always means an mbv Client such as the GUI window

### Snapcast stream
A Snapserver audio source with a status, metadata, and optional art. mbv never adds or removes one.
_Avoid_: input, source

### Play here
The Snapcast setup preference that makes the per-user Owner process run a `snapclient` child so this machine plays.
_Avoid_: local playback (that means mpv), snapcast playback

### mbv Snapclient
The `snapclient` process the Owner process supervises under the host id `mbv-<hostname>`.
_Avoid_: local snapclient instance

### Snapclient player
The audio backend the mbv Snapclient drives, Pulse (the default) or ALSA. It is the `snapclient --player` value and a per-machine preference; only the ALSA player applies the soundcard and the latency, so the Settings screen paints those two fields under it alone.
_Avoid_: audio backend, output driver, playback backend; a bare Player names the process that holds the audio device (see *Player owner*), never this setting

## Playback ownership

### Player owner
The one process on a machine that holds the audio device. It holds the Bound queue and the Service playback lifecycle. Exactly one exists per user at one time. Different owner kinds admit different Services.
_Avoid_: instance, master, host

### Out-of-process owner
A Player owner outside the Client process. The Owner process and packaged mbvd are examples. The client reaches it over ctrl. The term names the process that holds playback. It does not name the machine. The Owner process is always on this machine and counts as on this machine. Only TCP or Unix endpoints point elsewhere ([`player-target-locality`](openspec/specs/player-target-locality/spec.md)).
_Avoid_: remote owner (bare), background owner, external player

### Bare mode
Retired term. Every local launch is a Client of the Owner process.
_Avoid_: foreground mode, standalone, normal mode, Bare mode

### Stay-alive
The lifetime policy for the Owner process. It decides whether the Owner process outlives its Clients. When enabled, the Owner process is a background process. It remains after the last Client closes. When disabled, no background process or service exists. The Owner process is part of the running mbv app and ends with it.
_Avoid_: daemon mode, background mode, alive mode, persistent mode

### Audio-only owner
A Player owner started with `--audio-only`. Packaged mbvd ships in this form. It plays only audio. It never holds a video item. It accepts a mixed submission without the non-audio items. It refuses a fully non-audio submission. When a Client plays a video through an eligible ctrl attachment or a controlled Emby session, mbv prompts with the owner and the selection named. Confirmation stops the owner, ends the attachment, and plays locally. Decline changes nothing. The local Owner process is never audio-only. The [`non-audio-fall-through`](openspec/specs/non-audio-fall-through/spec.md) spec owns this behavior.
_Avoid_: audio daemon, headless audio owner, mbvd audio mode

### Playback run
The local mpv playback loop. One run exists per mpv invocation. A Player owner owns it. It differs from Session. Session is the Emby-tracked record and exists apart from mbv. It differs from an Audiobookshelf playback session. The owner canonical queue stays authoritative. It stays authoritative whether mpv mirrors it at once or loads only the active file. Active-file projection applies once a source the Owner builds at the active slot enters the run: a lifecycle-backed source, for example an Audiobookshelf episode or book, or a Subsonic track, which carries no lifecycle of its own.
_Avoid_: session, playback session

### Clocked audio output
The inherited Playback-run output of packaged mbvd. The mpv `audio-device` property binds to a real ALSA endpoint. Hardware paces playback. It differs from legacy PCM pipe output. That output writes untimed PCM through the mpv `ao=pcm` file writer into a FIFO. An external consumer such as Snapserver reads the FIFO.
_Avoid_: ALSA mode, direct audio, hardware output

### Playback output
The one place where a Player owner plays its active slot. It is local playback, one Cast receiver, or one Emby Session. It differs from *Clocked audio output*. *Clocked audio output* is the audio device of a Playback run. *Playback output* is where the active slot plays. When the output is a Cast receiver, *Cast attachment* names the relation of the Owner to that receiver. When the output is an Emby Session, *Session output* names the relation of the Owner to that Session.
_Avoid_: output target, active player, sink, enqueue, cast queue, load (bare)

### Window video route
The GUI window's hosting of a local Playback run. The Owner starts one mpv core per run in the GUI process, and the core ends with its run. It is a run host, never a *Playback output*: the output of the run stays local playback, a Cast receiver, or an Emby Session, and the Owner keeps the queue, the active slot, and the run lifecycle ([ADR 0050](docs/adr/0050-the-gui-window-can-host-a-video-playback-run.md)).
_Avoid_: inline player, embedded output, GUI output, video output

### Session output
The relation of a Player owner to the Emby Session that is its *Playback output*. The Owner keys it by the Emby device identity and never by the Session identity. It observes the Session by polling the Emby Sessions and infers its end from the Session. A user selection makes the Session the output. A selection while local playback or a Cast receiver is the output is a hand-off of the active slot. It differs from Direct remote control and from a *Session* used as a remote-control target. Those are Client relations to another device. The Session output is an Owner output relation.
_Avoid_: session watch, attach (bare), session attach, monitor, remote session (bare), tracked session, tracking, Queue handoff

### Output switch
The user's own selection of a new *Playback output* that hands nothing off. The new output starts with no active slot. A switch away from a *Cast attachment* or *Session output* releases that device: the Owner sends it no stop and tears down no receiver app, the device keeps playing, and the Owner stops tracking it. A switch away from local playback still stops the local run, because the Owner hosts it. It is one of the two user-answered output sends (`SwitchPlaybackOutput`, beside the hand-off fork's `SelectPlaybackOutput`), the answer to the continue prompt when the local Owner advertises the output-switch capability. It is never a side effect of a sever. It differs from a *Session output* or *Cast attachment* selection with hand-off, which stops the old output because it moves the active slot to the new output.
_Avoid_: Queue handoff, Take, detach (bare)

### Output priority
The ranked, saved list of this machine's *Output device* entries. The list order is the rank. The Owner applies it at four events: a ranked *Output device* connects, the current one disconnects, the ranking changes, and the Owner starts. It moves mbv's audio to the highest-ranked device that is present, else to the system default. It overrides a manual pick, which lasts only until the next of these events. It has one writer, the local Owner, so it acts with no GUI window open ([ADR 0052](docs/adr/0052-the-owner-holds-the-output-worker.md)). It differs from *Output switch*, which is the user's own selection of a new *Playback output*.
_Avoid_: device preference, preferred device, autoswitch, priority list (bare)

### mpv script set
The entry script `mbv.lua` and its sibling Lua fragments. They build the mpv on-screen control overlay (OSC) and the Next-Up prompt. Exactly one copy is live per playback run. It is the copy of the running build. It is never a leftover from the removed installer, a prior version, or another build. It differs from mpv configuration and user scripts. mbv never reads or edits those.
_Avoid_: OSC bundle, overlay bundle, Lua scripts (bare), script folder

### Resolved script path
The one script-set path handed to mpv. One rule selects it. Use the checkout copy of the running build (`<checkout>/scripts/mbv.lua`) when it exists. Use the installed copy at `/usr/share/mbv/scripts/mbv.lua` otherwise. The removed installer user-directory path is never a candidate. An unused copy there appears by name in a startup warning. It is left untouched. The font directory follows the same rule. Scripts and fonts always come from the same source. Startup reports the resolved path.
_Avoid_: script source (bare), active script, script lookup

## Processes

### Owner program
The `mbv-owner` program that hosts the Owner process. It is a separate program installed beside `mbv`. It carries no Client: its dependency graph holds no GUI toolkit. A Client that finds no Owner process starts it from beside its own program, else the `mbv-owner` name on `PATH`. For Pin and Open, it launches the sibling `mbv` (GUI Client) program of its own build; it holds that file open from start, so a package upgrade cannot change the build it launches ([ADR 0044](docs/adr/0044-the-owner-runs-from-its-own-program.md)). It differs from `mbvd`, which is a separately packaged daemon.
_Avoid_: owner binary, the Owner in `mbv`, local daemon program, hidden daemon flag

### Owner process
The part of the mbv app that is the Player owner for every local Client on this machine. It runs only from the *Owner program*, `mbv-owner`. The Owner process stays the local playback authority across route switches. With Stay-alive disabled, it is part of the running app. It is not a background process or service. With Stay-alive enabled, it is a background process. It survives its last Client.
_Avoid_: local daemon, home daemon, daemon, session, background service, relay, backend, server

### mpv child process
The `mpv` program that the Player owner starts as a child process, one per Playback run. The Player owner controls it over mpv's IPC socket. The child exits when its run ends. It never outlives the Owner process. mpv is never loaded into the Owner process address space.
_Avoid_: embedded mpv, libmpv handle, external player, mpv instance

### Stay-alive process
_Avoid_: Stay-alive process

### mbvd
The separately packaged headless server daemon. It runs as a system service, a systemd unit, often on a headless server with no desktop session. It has its own configuration, state, and socket. Users reach it from an already running mbv, through the playback-target chooser. That path matches control of an Emby Session device (Direct remote control). It is never the path that starts mbv. It has no Tray and no other desktop or Client function. Its limits never limit a Local process. It is a different product surface from the Packaged Player owner. The app never starts it. It keeps its own stored Emby setup and secret. `mbvd --connect emby`, run as the `mbvd` user, writes them, and the daemon loads them at startup. For Audiobookshelf and Subsonic it takes the Service credentials it plays with from its queue: each queue edit that adds items of those kinds carries a Queue credential, and the daemon holds it in memory for that queue. Its only Service administration option is `mbvd --connect emby`. The [`packaged-daemon-service-runtime`](openspec/specs/packaged-daemon-service-runtime/spec.md) and [`ctrl-protocol`](openspec/specs/ctrl-protocol/spec.md) specs own its startup and ctrl authentication. [ADR 0049](docs/adr/0049-packaged-mbvd-keeps-its-own-emby-setup.md) holds why it keeps its own Emby setup, and [ADR 0048](docs/adr/0048-packaged-mbvd-takes-service-credentials-from-its-queue.md) holds why the other credentials come from the queue.
_Avoid_: system daemon, the daemon

### Snapclient process
The Snapcast client that mbvd for Android runs as a child process of its foreground service. It plays the Snapcast server's stream only. It is not a Player owner, not an Output projection, and never queue authority. Its audio is independent of `mbvd` playback.
_Avoid_: Snapcast output, Snapcast receiver, cast target

### Client
A GUI Client attached to an out-of-process Player owner over ctrl. Local Clients attach to the Owner process. Attachment establishes no Service identity. Any number can attach when Stay-alive is enabled. With it disabled, admission is exclusive.
_Avoid_: thin client, terminal client, viewer, attachment

### GUI Client
The Client kind that presents a native window. It is the `mbv` program and the default app. It attaches to an out-of-process Player owner over ctrl like every Client. The Owner owns each *Playback run*; video plays in mpv's own window, or in this window on the *Window video route*. The design canvas is its reference. It shares the *Client core*'s Surface state, focus stack, neutral events, and Keyboard Router for the player panel and the Status bar. Its *GUI Library panel* is its own ([ADR 0036](docs/adr/0036-gui-library-panel-owns-its-interaction-state.md)). It paints with its own painters, which are Dioxus Native components rendered by Blitz in the same process as the core ([ADR 0039](docs/adr/0039-gui-client-renders-with-dioxus-native-on-blitz.md)), and translates its raw input into neutral events.
_Avoid_: windowed client, desktop client, GUI (bare, for the app)

### Client core
The crate `mbv-client-core`. It holds the state and behaviour the GUI Client shares with it: each interaction rule one time — `App`, dispatch, the neutral state and events, Surface state, the focus stack, the one Keyboard Router, list capacity, and the semantic hit map — together with the step the Client's loop runs (`App::next_deadline`, `App::run_owner_phase`, `App::run_worker_phase`, `App::run_due_deadlines`, and `App::finish_step`) and the Client-side Owner find, start, and attach. It names no GUI toolkit, and no Client crate names another Client ([ADR 0043](docs/adr/0043-clients-are-separate-crates-over-one-client-core.md)). A Client owns only three things: painting, its own geometry, and the translation of raw input into neutral events, and it never reimplements an interaction rule. A surface the Client presents alone, such as the *GUI Library panel*, keeps its rules in that Client.
_Avoid_: core (bare), shared UI layer, interaction layer (bare)

### Client capability
One thing a Client presents that the *Client core* reads as a neutral fact instead of a Client kind. The GUI Client claims six: ShownQueueEntries (the shown entry the *Queue chooser* picks), TransportChipKeys (the transport chips, the seek controls, the playback-target chooser, and queue rows moved by key), PinnedWindow (the pinned-window report and toggle), WindowVideoRoute (the window can host a video run), SingleGuiWindow (one window per Owner), and OutputDevices (this machine's output devices). No Client claims TerminalPanelRules or VisualSlotControls. Each Client builds its own `ClientCapabilities` value and attaches with it; the attach step stores it, and the core reads it from the first frame. The core never names a Client and holds no flag that says which Client attached.
_Avoid_: client kind, the deleted kind flag and GUI-fact field the capabilities replace ([ADR 0042](docs/adr/0042-the-client-core-names-no-client.md)), gui client (one word)

### Surface state
The interaction state of one interactive surface, held one time in the shared crates. Cursor, selection, marks, viewport counted in items, local focus, and drafts are examples. It depends on no terminal library, no terminal UI framework, and no GUI toolkit. A Client's adapter forwards neutral events to it and paints from it. The adapter holds no copy of its values.
_Avoid_: widget state, UI state (bare), duplicate state

### Local process
Any mbv process on the user machine. It runs one of the two programs `mbv` or `mbv-owner`. It is a Client or the Owner process. Control of mbvd or another device happens inside an already running Local process. Its Owner process and Tray keep running. Desktop features belong to Local processes and never to mbvd. The Tray and the Pinned window are examples.
_Avoid_: client side (of mbvd), frontend, desktop daemon

### Tray
The desktop status icon shown by a Local process. It gives playback controls and a stop action while no Client is on screen. It carries one Pin or Unpin item. Unpin unpins a pinned GUI window. Pin pins an unpinned GUI window, and with no GUI window it opens one that starts pinned. It also carries an Open item. Open shows only while no local Client is attached. It sits directly above the Pin item. Show/Hide shows while a pinned GUI window is attached, and it sends the same request as a left click. Its label reads Show while the pinned GUI window reports its panel hidden and Hide while it reports the panel shown. A left click on the icon asks the Owner process to toggle the newest attached Pinned surface, while a pinned Client is attached. It is never the property of mbvd. mbvd is headless. For the local Owner process, it appears while Stay-alive is enabled or the `Show systray icon` preference is on. It follows those settings live.
_Avoid_: systray, status icon, indicator, mbvd tray

### Owner action
A user action the Owner process runs on request. The request comes from the Tray or from a CLI flag of a Local program, for example `mbv --toggle`. The request is not a Client. It attaches to no queue and holds no playback. Pin or Unpin is the first Owner action (code `OwnerAction::SwapPanel`, wire name `swap-panel`). Open is the second (code `OwnerAction::Open`): with no GUI Client attached it starts a GUI Client window; with one attached it brings the attached window forward instead — it sends the window's ctrl link a focus request and starts no program. Show or hide the newest pinned surface is the third (code `OwnerAction::TogglePanel`, CLI flag `mbv --toggle`).
_Avoid_: owner command, daemon action, admin action

### Player endpoint
The address used to reach a Player owner control socket. Local means the Owner process on this machine. A network address points at a remote owner. A remote owner is another machine Player owner or an mbvd. The user reaches it from the playback-target chooser or a Library route of a running mbv. mbvd is a daemon. The Owner process is not a daemon, on this machine or any other.
_Avoid_: daemon endpoint, connection string, remote address, socket path

## Continuity

### Playback continuity
The guarantee that enabled Stay-alive gives. What plays, the queue, and position survive every Client close and reopen.
_Avoid_: persistence, session continuity

### Session continuity
Preservation of on-screen client state across close and reopen. Cursor, scroll, open overlays, and search are examples. mbv deliberately does not offer it. Only playback continuity exists.
_Avoid_: terminal continuity, UI state

### Attach
The act by which a Client establishes a ctrl connection to an existing Player owner. It is a control relation. It is not login or Service setup. Its handshake can present a Control or legacy Service credential for admission. It establishes no Client identity. Several Clients can attach at one time without displacement of each other. Connection never evicts existing clients (multi-connection model, [ADR 0014](docs/adr/0014-multi-connection-model.md)).
_Avoid_: reattach, connect, resume, take over

### Build identity
The per-build marker of one mbv binary. `crates/mbv-ctrl/build.rs` computes it as `BUILD_ID`: the git short SHA, plus `-dirty` when the build tree was edited at build-script time, or `unknown` when git is unavailable. Every ctrl hello carries it. It is display-only: the F2 Settings Session version rows show it. No attach check compares it.
_Avoid_: commit identity, git hash, build hash, revision

### Wire identity
A short deterministic digest of one binary's ctrl wire shape (`crates/mbv-ctrl/src/wire_identity.rs`). It covers the wire shapes of the ctrl commands, events, and hello. Documentation text and the ctrl protocol version never change it. Two binaries with the same wire shape report the same value. Every ctrl hello carries the wire identity. It is display-only: the F2 Settings Session version rows show it. No attach check compares it; the ctrl protocol version keeps its own check.
_Avoid_: schema hash, protocol hash

## Queue

### Queue slot
One separately addressable occurrence of a QueueItem in a canonical queue. Two slots can hold the same content and keep distinct slot identities. Slot identity is stable across moves. Content identity is not.
_Avoid_: queue item, content ID, playlist index

### Content identity
The Service-qualified identity of media content. It differs from the identity of each Queue slot that holds it. It is an Emby ID, a Feed guid, an Audiobookshelf tuple (`libraryItemId` plus `episodeId`), or a Filesystem tuple (the origin machine id, the library folder, and the track's path relative to that folder).
_Avoid_: item ID, queue ID, slot ID

### Queue source
The recorded origin of a queue. The values are Playlist (with optional id and name), Album, Series, Shuffle, Remote, Collection (with collection type), or Unknown. It survives restore. It serves UI display and save-on-consume decisions.
_Avoid_: queue origin, queue type, source type

### Queue shuffle
The one-time random reordering of the slots of a Bound queue, offered by the Shuffle entry of every Queue row. The slot that plays stays first and keeps playing. Every other slot is reordered at random. It is one queue edit, so it persists with the queue and reaches every Client in one snapshot. It is not the `Shuffle` Queue source value, which records how a queue was made. It is not the library Shuffle entry, which replaces the queue.
_Avoid_: shuffle play, shuffle mode, play order, upcoming pick

### Named queue
A durable, user-named queue that the local Owner process holds. It has a stable Owner-minted identity, a user-visible name, its own slots, its own Queue source, its own QueueLineage, and its own start slot. It persists across a restart. Exactly one Named queue is the current queue; the others rest. Packaged mbvd holds no Named queue.
_Avoid_: playlist, saved queue, named list, queue profile

### Current queue
The one Named queue that holds the playhead. It drives the Playback run, reaches the Playback outputs, consumes, and saves on consume. Every Client without the Queue chooser shows only it. Play of a resting queue makes that queue current and stops the queue that played before.
_Avoid_: active queue, live queue, playing queue

### Start slot
The one slot of a Named queue where Play starts that queue. It is the active slot while the queue plays. A stop keeps it. A natural completion moves it to the next slot. It never stores a position; the started item takes its position from its Resume source.
_Avoid_: start index, resume slot, first slot, anchor slot

### Queue chooser
The GUI-only dropdown in the queue header. It lists one entry for each Named queue of the local Owner, then one entry for each connected peer, and the user picks the shown entry in it. Choosing an entry shows it and moves no playback. It is not a Tab and not the retired Queue scope.
_Avoid_: queue tab, tab strip, queue scope, queue switcher

### Consume
Removal of an item from the queue after it finishes playing, as in ncmpcpp. It is only a queue operation. It says nothing about the queue origin. It never edits anything on the server. Only the authoritative Player owner playback lifecycle drives it. That owner is the local Owner process or a directly controlled remote Player owner. An Emby Session output consumes through the Owner, as every output does. Consume addresses canonical slot identity. It removes only the consumed occurrence.
_Avoid_: auto-remove, playlist consume, consume-and-save, remote consume

### Save on consume
The separate opt-in behavior that writes the shortened queue back to the Emby playlist it came from. It is valid only for a queue that is a saved playlist. Consume happens with or without it.
_Avoid_: autosave, consume persistence, playlist sync

### Composed
The retired pre-owner-process stage. A client UI once held an editable queue before submission to a Player owner. Local Clients now display adopt-only queue snapshots.
_Avoid_: draft, staging queue, pending queue, unplayed queue

### Bound
The stage in which a Player owner holds a queue. Contents obey the rules of that owner. An audio-only owner does not hold items it cannot play. An owner without loaded Audiobookshelf setup does not hold Audiobookshelf items. Bound does not mean playing. A stopped owner still holds its queue. Queues can be Bound to two owners at one time while only one of them plays.
_Avoid_: active queue, live queue, running queue, attached queue

### Owner-held queue and source
The Owner process holds the only authoritative local Bound queue and Queue source and stores them. Attached Clients are readers. They display owner-accepted snapshots. They never stage, store, or seed a queue of their own. Packaged mbvd keeps its separate behavior. The Owner holds every Named queue; exactly one of them is the current queue, and each Named queue carries its own start slot.
_Avoid_: client-owned queue, thin-client seeding, staged local queue

### QueueLineage
An owner-minted identity with an accepted queue state. A source-only update (Save As) applies only to the lineage the owner held when requested. Clients echo owner-minted lineage and never authorize it themselves.
_Avoid_: generation stamp, client lineage, fence token

### Queue epoch
A Client-local counter (`QueueEpoch`). It advances on each Client-side queue replace, clear, or attach. It fences async completions against queue changes this Client made. Playlist saves and queue edits are examples. It is never sent over ctrl. It is captured with the owner lineage as a `QueueOrigin` when a request is made. The fence value shape then follows the owner.
_Avoid_: remote queue lineage, client lineage

### Unplayable item
An item that a Player owner lacks the capability to play. Cause can be media kind, required Service availability, or playback support. It never enters the queue of that owner. A controlling Client strips it before submission. The owner discards any that reach it in all cases. A fully non-audio submission to an audio-only owner produces a structured rejection.
_Avoid_: rejected item, filtered item, invalid item, blocked item

### EmbyItem
The Emby-side item type of the queue. It is the serialized record of an Emby library item. It was renamed from MediaItem. The rename is invisible on the wire because serde field names are unchanged. Positions for EmbyItems report to the Emby API.
_Avoid_: MediaItem, media item, emby entry

### QueueItem
The media snapshot of the queue. It is an EmbyItem, a FeedEntry, an AudiobookshelfItem (`Episode(AudiobookshelfQueueItem)` or `Book(AudiobookshelfBookQueueItem)`), a Filesystem item (`FilesystemQueueItem`), or a TwitchItem. A Filesystem item names the machine that holds its file, the library folder, and the track's path in that folder, and it carries a *Shared track* in place of the file when another machine plays it. Generic queue operations use shared presentation and identity behavior. Service admission, source preparation, lifecycle, progress, and cleanup stay as explicit boundaries. Stored data round-trips tagged QueueItem values. Legacy untagged Emby-only payloads stay readable.
_Avoid_: queue entry, playable, mixed item

### Twitch item
A QueueItem that holds a pasted Twitch URL and the title derived from that URL. Only mpv plays it: mpv and its yt-dlp hook resolve the stream, and mbv never resolves, rewrites, or selects it. It keeps no playback state: no resume position and no played state. A Cast output and an Emby Session output refuse it.
_Avoid_: Twitch entry, stream item, live item

### Transport command
The command to the Player owner for transport control. `Step(Direction)` asks for an owner-resolved relative queue move. `Player(PlayerCommand)` carries a playback command such as pause or seek. `Stop` stops playback and clears the owner's slot-jump state; it is not a `PlayerCommand`, and it works while no run exists. A step is not a `PlayerCommand`. It resolves against the owner canonical queue.
_Avoid_: playback command, navigation command, transport action

### Relative step
A request to move to the next or previous Queue slot. The Player owner resolves it from its latest requested or observed target with `relative_step_target`. Unlike a jump that names a slot, a relative step derives its target at handling time. Same-direction requests can combine while a step transition is unsettled.
_Avoid_: next command, previous command, relative navigation

### Playback resume
The rule that decides whether a prior watched entry resumes or starts over. When position passes 1 percent of runtime, resume starts from that position. When runtime is unknown and position is above zero, resume also starts from that position. Otherwise it starts from zero. It applies to Emby items, Feed entries, and Audiobookshelf episodes and books with the same threshold. Music is fire-and-forget and never resumes. Tracks, albums, and artists are examples. `EmbyItem::is_music` and `QueueItem::is_music` items skip this rule in full. `MediaSemanticState::from_emby` and `from_queue_item` always derive `Ordinary` for them without regard to stored played or position facts. A finished or partly played track never dims and never shows a resume percentage. A row shows Active exactly when this rule would resume the item, and a finished Audiobookshelf item restarts.
_Avoid_: continue threshold, resume percent, watched threshold

### Resume source
The authority that a QueueItem kind reads its start position from, decided in one place by `resume_source` in `crates/mbv-player/src/resume.rs`. The values are Server, Session, Local, Handoff, and Beginning. An Emby video reads the position Emby reports when the start is decided. Audiobookshelf reads the position of the opened playback session. A Feed entry keeps its locally recorded position. Emby audio always starts from the beginning. Handoff is the one-time start position that a *Queue handoff* or *Take* carries from the source Player owner for its start slot. It is not derived by `resume_source`. Every resume decision matches on the source and never on the item kind, and a new kind must name its source. The Playback resume rule gates the position of each source.
_Avoid_: progress source, position source

### Playhead
The one reconciled answer of the shell to where playback is. It names the Player owner that plays. It names the active slot in that owner's queue. It tells whether that slot is confirmed by the Player owner or is an optimistic prediction not yet acknowledged. A prediction records its reason. A queue edit moved the still-playing item, or a different item was selected to play. Reconciliation happens in one tick-phase step against owner status. It never happens during paint. Playback position itself stays a live read.
_Avoid_: pending active index, cursor push, now-playing index, active_idx

### Slot-run move
One canonical-queue edit that the Player owner applies. It carries one or more runs of Queue slots. Each run lands directly before its anchor slot, or at the tail when it names none. Every other slot keeps its relative order. The owner checks the move whole before anything moves. It applies the edit as one edit and publishes one snapshot. A move that names a slot the queue no longer holds is rejected whole. Its undo is one step. It returns every moved slot to the place it held before the move.
_Avoid_: batch move, multi-move, bulk reorder

## Browsing and tabs

### MediaList
The shared provider-neutral owner for one logical media-row flow. It owns rows, stable-target selection, cursor and scroll, and row-local behavior. It is embedded in the destination `LibraryPanel` slot. The Library panel owns the skeleton and slot. The destination keeps Service content and typed translation.
_Avoid_: generic list, generic media list, two-column list

### Row flow
The one ordered row sequence that a list presents, in paint order. Row position, viewport offset, and point resolution all address this same sequence. List order is the order in which its rows paint. The shared list seam owns it: `crates/mbv-surfaces/src/list/` holds cursor, viewport, row flow, and marks. Cursor movement, viewport resolution, and multi-selection each have one shared implementation over it.
_Avoid_: item list, row list, flat list

### Viewport anchor
The list state that decides whether the viewport follows the selection. `FollowSelection` keeps the selected row visible on every resolve. `Free` is set by a wheel scroll: the offset stays where the user left it, and only the flow bounds clamp it. A keyboard move, a page, a select, an activate, a restore, or a shell re-anchor sets `FollowSelection` again. It is a field on the shared list owner beside the offset, and the painter resolves it through the one `resolved_viewport_offset`. It is never a per-surface flag.
_Avoid_: scroll lock, detached viewport, manual scroll mode, free-scroll flag

### Wheel step
The one fixed wheel movement: three rows or three text lines, toward the preceding rows for `ScrollUp` and the following rows for `ScrollDown`, clamped at the flow bounds. The gesture recognizer emits `Scroll { delta: ±3 }`, and every surface applies that signed value through the shared viewport scroll. A wheel never moves, selects, or extends a selection. No surface has its own step, multiplier, or page-sized wheel movement.
_Avoid_: notch, wheel increment, wheel multiplier, page scroll

### Viewport reach
The paging position that a wheel scroll reports for a lazily paged library list. It is the item index of the last selectable row painted in the viewport, in the same index space that list's cursor report uses. It differs from the selection: a reach report never moves the selection. The shell arms the next-page fetch when the reach is within the prefetch distance of the loaded edge, with no navigation-idle gate. The request is `ShellRequest::LibraryViewportReach`.
_Avoid_: page cursor, load trigger, prefetch index, request cursor

### Structural row
A row that holds a position in a Row flow but carries no stable target. It can never be the selection. A Group heading or a Spacer is an example. The cursor moves between selectable rows and never rests on a structural row.
_Avoid_: non-selectable row (bare), filler row, separator row

### Multi-selection
The set of rows that a user picked in one MediaList for a bulk action. The user builds it with Ctrl plus Click, Shift plus Click, or keyboard Visual mode (`V`). It is keyed by stable targets. The MediaList holds it beside its cursor. A non-empty multi-selection is Visual mode. Selection alone still means the cursor row.
_Avoid_: marked rows, selection (for the set), checked items

### Mark
Membership of one stable target in a Multi-selection. The seam carrier `MarkSelection` owns the ordered marks of a list. `MarkRange` owns the anchor, the frozen set, and the range rules. A rule is a plain press, a toggle, an extension, or a box. A mark is multi-selection membership. It is not a row highlight. Selection alone continues to mean the cursor row.
_Avoid_: marked rows (for the membership), mark (for the cursor row)

### Region mark
The claim one painted GUI element makes on its stable target in its surface's layout report. One region set serves a surface instance: it holds that surface's report keys and its one report task. The surface owner makes a base mark with the set's `mark` verb, an overlay mark with `mark_over`, and a measured list's mark with `mark_list`, each of which returns a `MarkHandler` that the owner passes to the child component that owns the element as a prop. Marks run only in the owner's own render, and mark order is report order. An overlay's marks merge after the surface's base marks, in overlay index order, and an overlay with no marks retracts, so its next open pushes at the end again. It is not the Multi-selection *Mark*.
_Avoid_: hit region, row handle, painted target

### TV show tree
The show-mode TV browser. It projects shows as selectable expandable roots, seasons as expandable children, and loaded episodes as leaf children. It uses the established show group headings and between-group spacers as structural rows. Show modes (`All` and the alphabet ranges) use it. `Latest`, `Upcoming`, Inline Search, and the Hero season pills and episode Workspace stay flat and outside it. Inline tree episodes deliberately duplicate Workspace episode rows. Row identity is a closed `TvTreeTarget` that scopes seasons and episodes to their show and season. A season loads its children only when its branch expands.
_Avoid_: show browser (bare), series list, nested TV list

### Upcoming premiere
An Emby announcement of a future episode. It shows in TV `Upcoming`. It is not a media item. It cannot play, enqueue, or show a Hero. Its only action opens its series.
_Avoid_: upcoming episode, placeholder episode

### Favourite
The Emby per-user favourite flag on one item. The flag lives on the Emby server (`UserData.IsFavorite`), set and cleared through the user's favourite endpoints, and mbv mirrors it on every copy it holds. It is never an mbv-owned list, rating, or bookmark, and a library's `Favourites` tab lists only that library's favourites.
_Avoid_: star, like, bookmark

### Media-list row
The one painted fixed-height row of a `MediaList` flow. Its left-aligned metadata slot carries a progress badge in the FOAM role. Its right-aligned gutter has one closed metadata role. It is a date or year in the green `STATUS_AVAILABLE` role, or a green duration on Queue rows.
_Avoid_: wide media row, wide_media_row, left-aligned year slot

### Group heading
The non-selectable Heading row that labels a group of media-list Item rows. Artist, feed age bucket, letter or surname bucket, and season are examples. It paints bold in the FOAM metadata role. Unlike a media-list Item row, it keeps the surface fill and never paints the selected-row bar. It is a visual label. It is never a selection or action target. It takes its own place in the zebra order.
_Avoid_: artist header, group title, section label

### Artist root
The selectable artist row of the Music tree, one depth under its open *Collection row*. It is focusable and expandable. It carries stable Service artist identity or a deterministic fallback. It is the source for artist detail, that is Hero and Workspace, artwork, and artist tracks. It is never played as a target itself. Actions on it walk its settled album leaves. It differs from Group heading. Group heading is a non-selectable visual label elsewhere in the canonical lists. Do not conflate the two. Do not call the artist root a group, heading, or section.
_Avoid_: artist heading, artist group, artist header, group heading (for the root)

### Music row
One Service-neutral Music fact that the shared Music flow reads: a MusicGroup, a MusicAlbum, a MusicArtistRef, or a MusicTrack. `mbv-music-model` owns the row types and the `MusicKey` identity, the Music Service plus the id. Each Music Service maps its own items to rows at its own edge. The shared grouping, level fill, and play paths read rows only and never a Music Service's concrete item.
_Avoid_: neutral item, shared item, music item, provider row

### Music Service
A Service that supplies a Music library: Emby, Subsonic, or Filesystem. `MusicService` is the closed enum of those three kinds, and its `kind()` gives the Service kind. The identities of the shared Music flow carry it: `MusicKey` is a Music Service plus an id, and *Music library reference* is a Music Service plus that Music Service's own library id. An id is unique in its Music Service, so equal ids of two Music Services stay distinct. This term is narrower than *Service*: Audiobookshelf, OPDS, Feeds, and Snapcast supply no Music library, and a Music read, fill, or play has no arm for them.
_Avoid_: music provider, music kind, Service kind (for a Music identity), music source

### Music library reference
The identity of one Music library: `MusicLibraryRef`, the Music Service plus that Music Service's own library id. Every shared Music read, fill, and play command names one, so ids resolve only inside that Music Service's library. It differs from Tab selection, which names a destination by panel position, and from the Music destination address `MusicDestination { service, lib_idx }`, which pairs the Music Service with that Music Service's own library index.
_Avoid_: library ref (bare), library id (bare), music library tab, library index (that is the Music destination address's own index)

### Inline Search
A library-scoped search capability inside the selected searchable Emby destination. The destination owns the local search control, session, query, result selection, painting, and keyboard and mouse interpretation. The shell owns full-library fetches, recursive album indexing, stale-completion guards, navigation effects, and activation effects. EmbyLibraryContent, MusicContent, or TvContent is the sole owner and painter for the current presentation. TV moves one snapshot between Narrow and Wide. An ordinary tab change ends search. It differs from the cross-library Search sidebar.
_Avoid_: global search, Search sidebar, search overlay

### Tab selection
The one selected destination in the left panel. It is Home, a Service library destination, or Feeds. A Service library destination names its Service and that Service's own library index. Tab positions are count-aware. Home is 0, the Emby libraries take 1 through N, the Audiobookshelf libraries follow, the Subsonic library destinations follow them, and Feeds is always last. One ordered list of (Service, count) pairs holds that order, so a new Service adds a pair and never a variant. This prevents Emby and Audiobookshelf from sharing the same numeric position. The Queue chooser is not a Tab and does not change Tab selection.
_Avoid_: library tab, browse tab, panel tab

### Service browse dispatch / Browse target
The complete boundary that maps each left-panel action to exactly one of Home, Emby, Audiobookshelf, Subsonic, or Feeds. Keys, mouse, refresh, rendering, help, and context menu are examples. Emby-only handlers receive an explicitly selected Emby library and never infer one. No fall-through treats all other tabs as Emby. Provider browse models stay separate and meet only at QueueItem construction and owner admission ([ADR 0018](docs/adr/0018-service-independent-interactive-architecture.md)).
_Avoid_: library routing (for this), provider dispatch, generic browse

### Browse level
One level in an Emby library navigation stack. It holds parent ID, title, items, total count, cursor, scroll, optional item-type filter, unplayed flag, sort criteria, optional letter-range pill, and optional music grouping. Levels stack when the user drills into folders, seasons, or shows.
_Avoid_: library level, folder level, nav level

### Surname bucket
One fixed alphabetical range of author surnames as a selectable pill in an Audiobookshelf book browser, for example A-C or V-Z. Empty ranges are omitted from the pill row.
_Avoid_: author group (the bucket is a range, not one author)

### Home view
The Home destination content, with the tab labelled `Continue`. It is one flat list with the group headers `Continue watching` and `Recently added`, plus the hero. The headers use the style of the TV and Feeds group headers and are not selectable. Home has no roots, branches, or collapse. It has no Latest pills or rows and no Selector row or pill bar. Latest lives at each eligible destination. The list keeps its own cursor and scroll.
_Avoid_: home screen, dashboard, landing, Home tab label (the tab reads `Continue`)

### Recently added
The second group header of the Home view. It combines the Latest content of every Latest-bearing destination, newest first. It holds only items dated within 14 days before now, shown as one flat list with no age sub-headings. Age does not depend on the previous launch. It is data of the Home view only. A Destination Latest mode never reads it.
_Avoid_: Home Latest, Home new content, home feed

### Date added
The instant a Service added an item to its library: Emby's `DateCreated` and Audiobookshelf's `addedAt`. A *Library summary panel* card paints it on its second line, on the art, as the one short `day month` date the list rows use. A *Podcast* card paints the episode's publish date there instead, because a podcast dates an episode by when it was published. Date added differs from an item's publish, air, or premiere date, which no other card paints in its place. An item whose model holds no date added shows none; no surface derives one.
_Avoid_: added date, dateAdded, created date, added on

### Destination Latest mode
The `Latest` pill and content mode at an eligible destination. Every visible Emby library except Music libraries, each Audiobookshelf podcast library, and the Feeds tab are eligible. It shows the newest additions of that destination from its own source. Emby and Audiobookshelf load it lazily, only when the mode is selected and on refresh while it is selected. Feeds derives it from the entries already loaded for the Feeds tab. It follows [`destination-latest-modes`](openspec/specs/destination-latest-modes/spec.md).
_Avoid_: Home Latest, Latest section (for the destination mode)

### Launch cutoff / launch window
The pair of client-launch times that bound new content. The prior client-launch time is the launch cutoff. It is read and atomically replaced at startup. The current launch time is the other bound. An item is new in a destination Latest mode under two conditions. Its provider time falls strictly after the prior launch. Its provider time falls no later than the current launch. The first launch sets the baseline and marks nothing.
_Avoid_: session start, boot time, last-seen timestamp

### New-content marker
The Iris `•` after a destination Latest pill label. It appears when its source holds an item new in the launch window. Selection of the pill acknowledges the source of that destination. It clears the marker for the rest of the client run. Prior selection also clears it.
_Avoid_: unread dot, badge, unread count

### Library position
The stored per-library drill depth, focused item, cursor index, sort, letter filter, and for feed-view libraries selected group and video cursor and scroll. It is restored across restarts. It is sticky across launches.
_Avoid_: browse position, library state, saved position

### Idle feed
An optional RSS feed URL whose items the *Client core* fetches while the Feeds Service is on. The window does not show it.
_Avoid_: idle ticker, RSS ticker, background feed, screensaver feed

### Playback target
The place where explicit playback actions go. It is the *Playback output* of the local Owner process, that is local playback, one Cast receiver, or one Emby Session, or a directly controlled remote Player owner through ctrl. It resolves per action from the shown Player owner, active route, and attachment. Only a Player owner target carries queue authority.
_Avoid_: play target, output target, active player

### Kind-qualified target
The stable identity that a playback-target chooser activation names. It is Emby(id) or Cast(id). It resolves against the current target snapshot of the shell at dispatch time. Independent Emby and Cast discovery refreshes then cannot move an outstanding selection to a replacement at the old position. An absent key is a no-op. It differs from a display index or row number.
_Avoid_: display index, row number, session index

## Panels and surfaces

### Breakpoint class
The class a Client derives from its own width alone: `Mini`, `Narrow`, or `Wide`, through the shared `classify` in `mbv-surfaces`. Each Client supplies its own thresholds in its own width unit. No Client derives one today: the GUI Client picks its panel state from the panel container's measured size. The core owns what each class allows, so a classifying Client gives the same class the same layout behaviour.
_Avoid_: breakpoint mode, layout mode

### Panel
A root-composed region with its own placement, surface fill, layout, and component. Panels are Tab, Library, Library playback, Queue, Queue playback, Status bar, and the pane boundaries. GUI keys go to the *Pointer target*, never by panel focus.
_Avoid_: active panel, focused panel, pane focus

### Pointer target
The thing under the pointer that receives a GUI key. It is one of a Library row, the Library column, or the Queue list box. The GUI window resolves it from the hovered DOM node after each window event and each frame, so a scroll under a still pointer moves it. Every GUI key goes to its pointer target. A press, a Tab key, and a pointer crossing store no focus. With no pointer target, only the global chords act. Keys over the Queue list box act on the Queue's active row, not on the hovered row. It is a GUI concept.
_Avoid_: focus, hover focus

### Focus accent
A stroke around the Pinned window while it holds keyboard focus. It draws in the `[panel]` `accent_color` at `accent_width` pixels unless `accent` is false. It is fixed at launch because pinwin has no runtime accent API.
_Avoid_: focus ring, strip, highlight

### Panel covering
The covering rule of the Pinned window. The Queue view pushes when `[panel]` `reserve` is on, the default: the compositor reserves a strip beside it and tiled windows move aside. When `reserve` is off, both views draw over the tiled windows and hold no reserved strip, releasing any strip an earlier push held. With `reserve` on, the Full view covers: it draws over the tiled windows and holds the strip already reserved, so expanding and collapsing move no tiled window. Enabling `reserve` while in the Full view applies at the next Queue view; disabling `reserve` releases any held strip immediately in either view. `config.toml` edits `reserve`.
_Avoid_: cover mode, overlay, always on top

`--pin`:
The launch flag that starts the GUI window pinned. It hands the window to the Panel host, which docks it as the layer-shell panel. The panel closes when mbv in it exits.
_Avoid_: `--desktop`, pin setting, pinning option

### Pinned window
The GUI Client's window while its Panel host docks it as a layer-shell panel. The Panel host runs pinwin's proxy on one thread in the `mbv` process, so the window is mbv's own toplevel and a Pin or Unpin press moves it without a restart. It has two views, the Queue view and the Full view. It is the only pinned surface ([ADR 0045](docs/adr/0045-the-gui-hosts-pinwin-in-its-own-process.md)). It is not one of the root-composed Panel regions.
_Avoid_: pinned surface (reserved for the toggle abstraction), GUI panel, layer-shell panel, dock, sidebar

### Pinned surface
The pinned Client window abstraction: the GUI Client's *Pinned window* while the *Panel host* docks it as the layer-shell panel. The Owner's pinned-surface toggle acts on the newest attached one, and with none attached it refuses. `mbv --toggle` and a Tray left click reach that Owner action. It names no width, view, or mode.
_Avoid_: pinned window (bare — reserved for the GUI's surface), pinned area, panel toggle

### Queue view
The collapsed pinned state of the Pinned window. It shows the Queue column alone, or the *Mini browse* in its place, and it follows the Queue column width; the collapse control shrinks the window to the 72 px rail inside it. With `[panel]` `reserve` on it pushes the tiled windows aside, and with it off it covers them. It keeps its pick, the Queue or the Mini browse, while the Full view or the rail shows. A *Navigation rail* section press or a Home icon press in it browses in place. An accepted play and a keyboard focus loss return to it from the Full view. It is GUI pinned state, not the Full view.
_Avoid_: collapsed view, collapsed panel, queue mode, panel mode

### Full view
The expanded pinned state of the Pinned window. It shows the Library and the Queue column, starts at the natural Wide width, and remembers the last width the user dragged on the window. It always covers the tiled windows, so a view change moves none. A drag of the inner edge past the Queue view's maximum width opens it, and no header press opens it. A drag in past its minimum width, an accepted play, a collapse, a press outside the window, and a press on the active destination's tab return to the Queue view. A press outside the window is the keyboard focus loss.
_Avoid_: expanded view, wide view, library view, panel mode

### Mini browse
The Queue view's other pick. In the Queue view a *Navigation rail* section press shows that destination's list in the Queue panel's place, at the Queue view's width. It paints no Library summary panel and no Hero, and a row pick only selects the row. The rail's Queue section, a second press on the same destination, and an accepted play show the Queue again. Enqueue, a refused play, a remote-control Play, and a press outside the window keep the list. The pick holds while the Full view or the collapsed rail shows. It is GUI pinned state, not the Full view.
_Avoid_: library view, mini library, mini mode, browse view

### Navigation rail
The vertical column of icon buttons at the left of the shown panel, in the Mini arrangement and in the pinned *Queue view*. It shows beside the Queue box, beside the *Mini browse* list, or beside the compact strip at its full height. It shows in no other place: not in the Narrow or Wide arrangements, not in the Full view, not on the Settings screen, and not while the panel is collapsed to its own rail. Its sections are the Queue, then each presented destination in tab order, then Playlists. A press shows the section. A right press pins the section, or unpins it. A pinned section leads the rail in the order the user pinned it, and a pin survives a restart: the GUI launch file holds the pins, and a Reset UI State clears them. A section that does not fit waits in a rotating set behind an overflow button, and a pin that does not fit leads the rotating group. Each button carries the section's full name as its accessible name and as its tooltip, and a press opens no menu, panel, or list outside the rail. Each button paints the icon of its section. The user can choose another icon for one library in the Library section of the *Settings screen*, and the rail and the tab bar paint it at once. It is saved in `config.toml` under `[library_icons]`, and a Reset UI State does not clear it. An aggregate destination takes one choice, saved under the identity of its lead library. It takes 52 px of the column at all times, so no press on it changes the Queue's size. It is not a *Panel*, and it is not the Queue panel's 72 px collapsed rail or the *Letter rail*.
_Avoid_: rail (bare — the Queue panel's collapsed rail, or the *Letter rail*), nav bar, navigation bar, sidebar, section menu

### Panel host
The GUI Client's in-process panel host: pinwin's proxy, linked through pinwin's `embed` library, running on one thread in the `mbv` process ([ADR 0045](docs/adr/0045-the-gui-hosts-pinwin-in-its-own-process.md)). It docks the Pinned window and applies its width, edge, gutters, reserve mode, and focus accent. It is not the external `pinwin` program.
_Avoid_: pinwin (bare — the external program), proxy (bare), panel daemon, panel server

### Zebra stripe
The alternating-row secondary background on Wide media lists. Grouping Heading rows and Spacer rows keep the surface fill outside the sequence. Member rows of each group alternate from the secondary fill at the first member of the group. A stripe then follows row position in its group and not the screen row it lands on. A Spacer row between groups sits outside the sequence and keeps the surface fill. A list with no Heading above a row counts from its first row, which is unstriped. A selected row paints the selected-row bar instead of its stripe.
_Avoid_: alternating row, striped background, row banding

### Selected-row bar
The fixed selected-row treatment of every canonical media list. While the list holds focus, the whole row paints the `#2d353b` bar fill across its full width. It overrides its zebra stripe, its two-column gutters, and its owning surface. Every span keeps the ordinary unselected foreground role. No title is bold and none takes an accent color. A multi-selected row paints the bar too, including while the list is unfocused. An unfocused list paints no bar for its cursor row.
_Avoid_: gutter accent, gutter-selected style, selection marker

### Title reveal
The closed title-reveal policy of one media list. `Always` paints the full title on every row and is the default. `OnSelection` paints only primary context text on a row outside the selection of the list. It paints the full context-and-title text on the selected row, marqueed while the list is focused. The destination that composes the list declares it one time. The shared row painter applies it. No destination paints or branches its own rows. The podcast episode browser is the only `OnSelection` list today. The list reads as its parent podcasts at rest. It reveals the episode name where the user looks.
_Avoid_: hidden title, hover title, selected-only title, marquee mode

### Tab panel
The root-composed Panel that paints tab selection and overflow controls for the Library column. It owns their hit geometry.
_Avoid_: tab bar

### Status bar panel
The root-composed Panel that paints the status row.
_Avoid_: status bar

### Speaker control
The GUI Client's control for the player volume, the mute, and the *Output device* of mbv's audio. It paints as an icon-only dropdown trigger (Lucide `speaker` icon and trailing chevron, sharing the window's dropdown style) at the leading edge of the Queue footer bar, first before the inline video toggle, so it carries no text. It carries a concise short tooltip through the GUI tooltip framework. A press opens its dropdown above the control, left-aligned, and a second press or Esc closes it. The dropdown carries a volume slider with its percentage, a mute toggle, and, while the audio is local, the "System default" row and one row per *Output device* of this machine. Its rows and its current choice come from the local Owner, which holds the *Output device* state. The row of a device that the *Output priority* chose carries an automatic "Auto" mark; a manual pick and the "System default" row carry none. The volume and the mute go to the shown Player owner over the ctrl `SetVolume` and `SetMute` commands, so they work alike with the local Owner and a remote Player owner. Its dropdown is the Client's blocking overlay: the *Client core* holds the open fact, the cursor, and its key rules. It changes no *Playback output*, and it writes no choice to `config.toml`. It differs from the playback-target chooser, which names where the audio plays.
_Avoid_: mixer, sound menu, output target

### Output device
An audio endpoint of this machine that mbv's own audio streams can play through. PipeWire names each one as an `Audio/Sink` node: its description is the name the *Speaker control* paints, and its `node.name` is the identity mbv holds, because that name survives a reconnect. A Bluetooth device keeps its identity through a profile change, because the identity is its Bluetooth address, which mbv reads from the sink's `node.name`; a profile change alters the name's suffix only. The system default sink is named apart, as its own "System default" row. The local Owner holds the choice. Choosing one changes the `target.object` routing metadata of mbv's streams only: it changes no other application's stream and no system default sink. A manual pick lasts until the next *Output priority* event and is never saved. It differs from *Playback output*, which is the one place where a Player owner plays its active slot.
_Avoid_: mixer, sound menu, output target

### Library panel
The root-composed Panel that owns the shared Wide and Narrow library skeleton. Destinations supply typed Selector row, list, Hero header, and Workspace content. They do not place or paint those slots. It also owns the Library Hero overlay lifecycle and its Library-confined placement and hit geometry.
_Avoid_: destination panel, library screen

### GUI Library panel
The GUI Client's Library panel, beside its Queue panel. The design canvas specifies it. The GUI front end holds its interaction state (hover, scroll, open tree nodes, filter text). It holds no cursor and no focus inside the panel. Its keys go to the *Pointer target* ([ADR 0040](docs/adr/0040-gui-key-target-follows-the-pointer.md)). The Client core holds its data selection (destination, selected collections, each Music destination's open collection and kept Hero album, the Hero's item), its Service data, and its actions ([ADR 0036](docs/adr/0036-gui-library-panel-owns-its-interaction-state.md)).
_Avoid_: GUI library screen, Library panel (bare, for the GUI's)

### Library summary panel
The fixed-height tabbed panel a *GUI Library panel* mounts between its list header and its main list or tree: a 32 px band-styled tab bar over a body whose height the mode alone fixes (220 px in List mode, shorter in Carousel mode), always open, and never scrolled away by the list under it. Its tabs hold the destination's newest items (`Recent`; under a rolling `7d`, `14d`, or `30d` window on an *Emby homevideos feed view* and on an Audiobookshelf Podcasts library), a Shows destination's premieres (`Upcoming`, display-only), and its favourites (`Favourites`, while the destination holds one, and an unfavourite that empties it returns the panel to `Recent`). A Podcasts library holds `Recent` alone: its downloaded episodes newest first by publish date, with no undated episode, filled when the library opens so they paint with every show closed, and no `Favourites` or `Upcoming` tab. The tab bar also carries the window switch where the tab offers one, a Hide played toggle wherever the tab holds played rows, and the Carousel / List mode switch. Carousel mode paints one strip of shape-sized cards, three or more at a time and more as the column widens, and its `<` and `>` controls and the mouse wheel step one item at a time and select it into the Hero. List mode paints five 44 px rows in its 220 px body, with the marks, menu, and drag every list row carries. A Movies library and a plain Emby library cap `Recent` at the 20 newest dated items, and a plain Emby library lists collections first in `Favourites`. The mode, Hide played, and the rolling window persist per library; the active tab is per destination and starts on `Recent` ([ADR 0036](docs/adr/0036-gui-library-panel-owns-its-interaction-state.md)). Emby Shows, Emby Movies in Grouped and Flat mode, an *Emby homevideos feed view*, an Audiobookshelf Podcasts library, and a plain Emby library paint it; Home, Music, Audiobooks, Feeds, Search, and Playlists paint none, and the list header's `/` filter leaves it unchanged. It differs from the *List layout*, which sizes a flat list's rows, and from a *Collection row*, which opens below it in the tree.
_Avoid_: summary band, Recent band, Incoming band, summary strip, Favourites view

### Collection row
The expandable top-level row of a *Tree list*: it names one collection of a Music destination, one folder of an *Emby homevideos feed view*, or one show of a Podcasts library. An open one shows that collection's artist rows or that show's episode rows one depth deeper under it. A press on it picks nothing and opens no menu: only the toggle opens and closes it.

### Shows section row
An expandable top-level row of the Shows *Tree list*: one three-letter series group (`A-C` through `Y-Z`, with `#` last). It behaves as a *Collection row* does. Recent, Upcoming, and Favourites are the *Library summary panel*'s tabs, so the tree holds no row for them. At most one group shows open, and all start closed when no open group is saved.
_Avoid_: view, category, Shows mode (for the GUI)

### Movies section row
An expandable top-level row of a Movies library's grouped *Tree list*: one three-letter group. It behaves as a *Collection row* does. Recent and Favourites are the *Library summary panel*'s tabs, so the grouped tree holds only groups. At most one shows open without a filter, and all start closed when no open section is saved.
_Avoid_: view, category, Movies mode (for the GUI)

### Pinned row
One row of the overlay band at the top of a *Tree list*'s viewport: a letter heading or an open node's row. Each one sticks when it reaches the rows already pinned, and the band stacks them outermost first, painted as the list paints them. A pinned node row takes a press and no other gesture: the press closes its node, picks nothing, and changes no Hero. A pinned letter heading takes no press. It takes no layout space, so it changes no scroll range.
_Avoid_: pinned surface (reserved for the toggle abstraction)

### Settings screen
The GUI Client's one Settings screen: the full-window arrangement that replaces the player panel and the *Library panel* while it is open, with a sidebar of sections (the *Services view*, Playback, Display, Session, Library, Queue, Mpv, Actions, Keys, Playlists) and the selected section's content. The GUI front end holds its interaction state (sidebar cursor, keyboard position, form drafts, choice marks, capture state); the *Client core* holds the open section, the section's data, and the actions ([ADR 0037](docs/adr/0037-gui-settings-screen-owns-its-interaction-state.md)). The rebindable function-key open actions reach it through the core's Keyboard Router.
_Avoid_: Settings sidebar (for the GUI's), settings overlay, F2 screen, settings page, Sources

### Aggregate destination
A *GUI Library panel* destination that presents two or more visible libraries of one Emby collection type as one tab. It holds a lead member and the other *Member libraries*. Its label is the type's `aggregate_name`, and its tab takes the position of its first member. A type aggregates only when `aggregate_libraries` is on and two or more eligible libraries are visible: a library in `hidden_libraries` or `feed_view_libraries`, and a library with no collection type, never joins. The GUI computes it from the core's library catalog and changes no core tab count or position.
_Avoid_: merged library, combined tab, library group, group tab

### Member library
One library in an *Aggregate destination*. The *Collection dropdown* lists the member libraries in place of groups, and the destination's list is the union of the checked members' content. In a Music aggregate destination each member's rows paint under its own *Collection row*. Each member keeps its own core library tab and saved *Library position*, keyed by its library ID. Only the lead presents a GUI destination tab: a non-lead member has no tab in the GUI tab strip. It is not a *Mark*, and not a member row of a group.
_Avoid_: aggregated library, child library, sub-library, member (bare)

### Collection dropdown
A *GUI Library panel* dropdown that narrows the list to one or more content sets that the Service holds: Feeds subscriptions. A Music destination, an Emby homevideos feed view, and a Podcasts library paint no dropdown; their *Collection row*s narrow the tree. In an *Aggregate destination* the content sets are its *Member libraries*, which take the group role there. Its selection is All or a set of checked collections. The list is the de-duplicated union of them.
_Avoid_: multi-pill, filter pill, collection pill

### Letter rail
The A to Z column beside a *GUI Library panel* list. It shows while the list's *List sort* is a name sort, Title or Author; a date sort shows no rail. In a *Tree list* with *Collection row*s, the rail shows while a collection is open, and its letters cover only that collection's artist rows. A press jumps the list to the first row of that letter. In the Shows tree the letters name *Shows section row*s, and a press opens that row and scrolls to it. A letter with no rows is not shown.
_Avoid_: alphabet bar, jump bar

### Library Status bar
Retired. The GUI Client paints no Library Status bar. The footer line carries the shared prefix-armed state, and the *Collection dropdown* names the checked collections.

### Library Hero overlay
The surface that shows the Hero over the Library panel while the arrangement has no Hero pane. It shows the same Hero as the pane. The window content holds its open state.
_Avoid_: application popup, full-window overlay, separate detail block

### Library playback panel
The root-composed Panel that paints the playback transport when the Queue column is hidden, in the position the Queue column paints it: first in the window, above the toolbar and the rail.
_Avoid_: player strip

### Ebook Reader
The GUI Client's reading surface, `SlotScreen::Reader`, which shows one EPUB, PDF, or CBZ book inside the window. It mounts in the *Library panel* slot beside the Queue column, as the *Snapcast screen* does, and it carries a Focus toggle that collapses the Queue column so the reader fills the window and restores the two-column layout when the toggle goes off or the reader closes. It serves the book's own resources, that is EPUB images, CBZ image pages, and rasterized PDF page images, through the `mbv-book://localhost/...` route of `MbvNetProvider`. Its font size, theme, and page fit are reader preferences in `config.toml`, saved apart from the book, so a Service replacement or removal keeps them. It holds no playback and no queue authority, and it is no *Panel*.
_Avoid_: ebook player, reader queue (the reader has no playback or queue coupling)

### Library layout
The pick on the Emby and Subsonic pages' setup forms that sets `[emby.music]` or `[subsonic.music]` `levels`: groups, then albums (`["group", "album"]`), or albums only (`["album"]`). A choice changes only the form until its Save writes it, and that Service's Music libraries then show the new layout with no restart; a disabled page shows it read-only. It decides the Music tree's shape, not the *List layout* of a flat list.
_Avoid_: library mode, view mode, folder view

### List layout
The arrangement of a flat *GUI Library panel* list: Compact list, Large list, or Thumbnails. It is core state of the destination, kept beside the *List sort* and saved with it, so two libraries of the same kind keep separate layouts and a launch location without one opens every destination in Compact list. Home, a plain non-movie Emby library, a Movies library in Flat mode, Audiobooks, and Feeds offer it. The Music, Shows, Movies Grouped, Emby homevideos feed-view, and Podcasts tree lists, Search, a Hero list band, and the Playlists screen offer none. It decides the row image size and the Hero's artwork, and the list header's title line carries its one segmented switch. It differs from the *List sort*, which orders the rows, from the window's Mini, Narrow, or Wide arrangement, which follows the window's width, and from the *Library summary panel*'s Carousel and List modes, which lay out that panel's own body and move nothing of the list.
_Avoid_: view mode, display mode, list mode

### Fact column
A typed, aligned column of item fact text beside the title on a flat *GUI Library panel* row in the Compact list and Large list layouts. Each destination names its columns in priority order: year, runtime, and genre on a plain Emby library; duration, narrator, and genre on Audiobooks. The list shows a column only while its own measured width holds the title's minimum width and every column of higher priority, and a list that narrows drops the highest priority number first. A fact that a column holds leaves the row's subtitle and trailing text, and an item with no value leaves its cell empty. The played mark keeps its place after the last column and never drops. A tree list has none unless its rows carry Fact columns, as a Movies library in Grouped mode does. The Large list paints the item's description on a line under the title, so the Description column does not show there.
_Avoid_: extra column, metadata column

### List sort
The single-choice order of a flat *GUI Library panel* list: Title, Author on Audiobooks, Newest, or Oldest. Exactly one is active per destination, and it is sticky per destination.
_Avoid_: date order (for the control), sort pill

### Queue playback panel
The root-composed Panel in the Queue column. It owns the visual slot and transport when the Queue column is visible. It paints no header row: the artwork is the panel's topmost content, directly under the window's global header (the Library top bar, mounted in app.rs), and the playback-target control, the collapse control, and the target chooser live in the Queue footer band; no surface paints the now-playing status word. It remains while idle, when the visual slot and transport collapse.
_Avoid_: now-playing panel

### Now-playing title site
The one core-projected decision that says where the active item title lives. It is `Header` while the composed title stays off the queue card artwork. It is `Artwork` only after the composed title on the queue artwork painted in fact. Uncertainty keeps the site at `Header`.
_Avoid_: title location, title host, overlay site

### Selector row
The Library panel slot for one browse pill bar. A letter range, group, bucket, section, or the Feeds watched-filter pills followed by feed groups are examples.
_Avoid_: selector bar

### Hero meta line
The line of short Hero facts under the title. When the item belongs to a larger unit, that unit's name starts the line; short facts follow. A meta entry may be an external link, and a Home larger-unit entry may be the library-place link. Longer facts that need labels stay in fact rows.
_Avoid_: chip, tag, badge, fact pill (the retired name)

### Branch swatch (GUI)
The flat colour square on a branch row of a *GUI Library panel* tree that tells it apart from its siblings. The colour follows the row's position among all the branch rows under its parent, counted before any filter, so a filter does not change it. A Music album's colour also names the album on the *Artist page*: the album's *Album header* paints in the same colour. It carries no meaning and no artwork.
_Avoid_: chip, colour chip, tag

### Leaf well (GUI)
The recessed block under an open top-level row of a *GUI Library panel* tree. It holds that row's branch rows and its leaf rows, so a season and the season's episodes sit in one block. It starts at the left edge the open row's own content starts at, and it ends under the block's last row.
_Avoid_: tray (the *Tray* is the desktop status icon), card

### Hero header
The Hero's top: the artwork and the title, one above the other and never beside each other. The artwork box takes the shape the artwork policy declares — Landscape, Portrait, or Square — and the panel derives it; a destination never selects an arm. In the GUI Library panel the header is pinned above the Hero's one scrolling body, so the meta line, the actions, the overview, the fact rows, the cast, and the list band scroll under it while the artwork and the title stay.
_Avoid_: hero variant

### Workspace
The optional Wide Hero pane slot for one optional header row, one optional Selector row, and one constituent-item list. Tracks, episodes, or chapters are examples. The Library panel owns its box, surface, and placement.
_Avoid_: detail workspace

### Wide hero
The sole Wide arrangement for hero-bearing browse surfaces. The one-column Library browser and its pills take the browser rail on the left. The selected-item hero or provider-owned detail workspace takes the *Hero pane* on the right. It applies only when the shared width breakpoint and minimum-height guard hold. Otherwise the standard fixed-row browser stays active and detail opens through the Library Hero overlay.
_Avoid_: separate detail block, split, side-by-side, hero-on-side, hero-on-left, hero-on-right

### Artist page
The *GUI Library panel*'s Music Hero state for a picked artist. A press on an artist row makes that artist the Hero's subject. The Hero then paints the artist's facts, the albums of the artist in the union's order as accordion sections — each album is one section that holds its *Album header* and the album's cached tracklist — and Play and Enqueue actions on the albums. At most one section is open at a time. It is session state: the core keeps the picked artist's key per Music library for the session and saves nothing, so a restart shows an album again.
_Avoid_: artist detail page, artist screen, artist hero

### Album header
The artist page's header for one album section. It paints the album's name, then its year, then the section's open state, in the album's *Branch swatch* colour. A press on it opens or closes its section. It is a section control, not a media-list row: it sends no list act, shows no hover controls, and takes no menu.
_Avoid_: album label, album chip, album row

### Hero pane
The fixed `#1e2326` slot `BgDim` dark sheet that holds the hero. In Wide it is the pane at the right edge of the Library panel, after the list. It is the container surface itself, apart from what paints inside it. The sheet is fixed in both focus states. It does not lighten with the focus bit of the panel. It is the same dark chrome that the Library Hero overlay paints when it shows the same hero over a non-Wide browser.
_Avoid_: recessed box, hero panel, detail panel

### Main content box
The `#272e33` `Surface::MainContentBox` resting slot `Bg0` inset in a Hero pane or Library Hero overlay. It holds kind-dependent body content at one shared padding value. It holds overview text and, for a Movie in the Wide Hero pane, the Cast and crew table in the same box. It differs from the fixed dark Hero pane sheet it sits in. The pane is the outer container fill. The box is the inner content inset.
_Avoid_: overview box, recessed box

### Provider-link row
The Movie metadata row that joins the names of its declared provider links. It renders after the release-date, runtime, and genre rows. A press on a name opens its URL in the browser. Only an `http` or `https` URL with no control bytes opens.
_Avoid_: external-links row, link list, clickable links

### Cast and crew table
The Wide Hero pane table of Movie people in the Main content box. It has one name column and one shared role column, right-aligned at the right edge of the box. It has no header or separator. It lists every person that the server reports. Every Director comes first in provider order. Then every remaining person follows in provider order without regard to type. Nothing is capped. An empty role falls back to the provider type of the person. A blank row and then a line of block characters in sage green separate the overview text from the first row of the table. The table starts at the first content row of the box when no overview exists. The box scrolls when content exceeds its height.
_Avoid_: credits list, cast list, detail table

### Keyboard Router
The one keyboard routing authority, in the Client core ([ADR 0023](docs/adr/0023-one-central-keyboard-router.md)). It observes every chord without regard to focus. It resolves each chord against ordered policy to one of the [ADR 0002](docs/adr/0002-centralized-input-handling.md) outcomes. They are `Command`, `Swallow`, `FallThrough`, or a `Deferred` context-sensitive candidate. `FallThrough` lets the typed request of the focused surface stand. Exactly one exists.
_Avoid_: input handler, dispatcher, context stack, key policy (the policy is data the router evaluates, not a second router)

### Arbitration fold
The one central pure combination (`arbitrate_key`, [ADR 0023](docs/adr/0023-one-central-keyboard-router.md) amendment). It combines the Keyboard Router outcome and the leaf disposition of the focused component for the same tick. It produces a final disposition and the requests to dispatch. It owns no policy and resolves no chord. It is not a second Keyboard Router. It is the only place where a local claim suppresses a context-sensitive candidate.
_Avoid_: second router, dispatcher, message filter

### Global chord
A key combination with meaning that does not depend on the focused surface. The Keyboard Router therefore claims it and no focused surface interprets it. A selection-dependent chord (`.` for the context menu) is not global, even though every destination binds it.
_Avoid_: global key, hotkey, shortcut (bare — a shortcut can be leaf-local)

### UI command
The nested command the Client resolves a key chord into. A UI command has two levels. The outer level says who owns it: `Shell(ShellCommand)` for the shell `Model` and `App(AppCommand)` for the `App`. The inner level groups the `App` commands by domain, and each domain carries one typed intent enum. They are `VisualIntent`, `PlaybackIntent`, `NavigationIntent`, and `PanelIntent`. The Keyboard Router produces one, and `App::dispatch` has one arm per domain. It stays inside the Client application and never crosses the ctrl protocol. It differs from *Transport command*, which is the Player-owner protocol concept.
_Avoid_: transport command, playback command, navigation command, command (bare)

### Variant
A centrally owned closed visual form. Its arm derives from content or state open to every caller. A caller-selected arm with only one user is a defect, not an endorsed pattern. Conform that caller or broaden the shared content type. The Hero header derives Landscape, Portrait, or Square from artwork policy. The Library panel derives its Wide Hero arrangement from shared geometry.
_Avoid_: mode (reserved for the panel state), option

### Policy
A centrally owned rule. It derives a closed style or behavior choice from shared content or state. It is not a caller-selected escape hatch. A policy value with one caller or one user is a defect to remove, not approved vocabulary. Policies own their geometry and painting results.
_Avoid_: config, options, flags (bare)

### Search sidebar
The global cross-library search surface: the Search field in the top bar and its results. It shows only item types that have a Library destination.
_Avoid_: library search, global search (bare), omnibox

### Watched filter
The All, Played, and Unplayed selector in the Feeds tab (`w` key). It filters feed entries by their played flag. Audiobookshelf podcast browsing has a matching All, Played, and Unplayed episode filter.
_Avoid_: played filter, hide watched, unwatched filter

## GUI window data

### Window section
One named part of what the GUI window paints. The *Client core* sends it with its own revision, and the window keeps it in its own store. A batch that carries a section replaces the window's value at the carried revision; a batch that omits it leaves the window's value alone. The section names the one fact or projection the window paints from it, so the Client core and the window never mirror a section's value in a second shape.
_Avoid_: frame section, slice

### Section batch
The one update that carries the window sections that changed in one step. The *Client core* sends at most one batch per step, as one `WindowEvent::Batch`. The full batch that answers `sync` carries every present section at its current revision; it is the one form that may be called a snapshot.
_Avoid_: frame, snapshot (except for the full batch that answers `sync`)

### Playhead anchor
The position, runtime, paused state, and active slot that the *Client core* sends on a discontinuity. The window stamps the anchor when it receives it and predicts the position from it between anchors. A new reported sample that leaves the prediction past the tolerance re-anchors; a report without a new sample never moves the prediction.
_Avoid_: progress tick, position update

## GUI components

### List base
The GUI component level that owns every list mechanic once: the viewport and its virtual window, the rows and their roles, hover and the context menu, press and activate, the notices, and the optional capabilities. It is generic over a source that gives a key type and a level-owned extra type, so a Library row carries no Queue data. Its children are the *Library list*, the *Queue list*, and the *Workspace list*. The levels are `crates/mbv-gui/src/window/components/list.rs` and `list/`.
_Avoid_: list component, list widget, row list

### Library list
The *List base* level for the *GUI Library panel*'s lists. It adds the row art scope, the filter and sort hookup, the letter headings and the *Letter rail*, the list header *Bar base*, and the Library key map. Its children are the *Flat list* and the *Tree list*. It is a list level, not the panel itself.
_Avoid_: library list component, destination list, browse list

### Flat list
The *Library list* level that paints top-level rows only. Home, Emby (Favourites included), Audiobooks, Feeds, and Search use it. Its rows take the *Tree list*'s level-1 row style: the same inset, rest and selected fills, and trailing meta, and no row divider. Only its *List layout* sets a row's height, art box, description line, and *Fact column*s.
_Avoid_: flat row list, single-level list, simple list

### Tree list
The *Library list* level that adds expand and collapse, the `Field` row for a rename draft, and child loads on open. Music, Shows, and Playlists use it. An open write closes the row's open siblings, so one open path runs per tree level. Depth reads from surface and indent alone: a top-level row paints as a raised band, a row one level under it as a flat row, and the rows under an open top-level row sit in the *Leaf well*, where the well's branch rows carry the *Branch swatch*. It paints no rail and no row divider. A parent with one child paints as that child's own row, with that child's count, and opens straight to the child's rows.
_Avoid_: nested list, hierarchy list, tree widget

### Queue list
The *List base* level for the Queue panel and the folded queue. It keys rows by `QueueSlotId`, and it adds the ordinal, the progress ring, the now-playing and marked fills, and `active_row`. A Queue row moves by a *List drag*.
_Avoid_: queue panel, queue rows component, queue widget

### Workspace list
The *List base* level for every Hero list band and the Music artist page. It adds the column grid, the header row, the playing bars in the number cell, and the `Heading` rows of a grouped body.
_Avoid_: workspace table, detail table, track table

### Hero base
The GUI component level that paints one `GuiHeroFrame` as one stacked column: the artwork, the title, the *Hero meta line*, the actions with the favourite heart, the overview, the fact rows, the cast, and the optional *Workspace list* body. A Hero carries data only, never an `Element` or a child slot. It is `crates/mbv-gui/src/window/components/hero.rs` and `hero/`.
_Avoid_: hero component, hero painter, hero frame (the frame is the data)

### Control base
The GUI component level that owns one press, hover, focus, and disabled look for a button, icon button, text button, tab, pill, switch, checkbox, pick button, and hover action. A consumer passes the control's data and its intent sink, never its own `button` markup.
_Avoid_: button component, control widget, control kit

### Field base
The GUI component level that owns a text input, its draft, its clear control, its commit and cancel keys, and its focus while open. A consumer passes the field's data and its intent sink, never its own `input` markup.
_Avoid_: input component, text field widget, textbox

### Popup base
The GUI component level that owns an anchored card, its open and close, and the outside press that dismisses it. Its children are *Menu* and *Dialog*. It paints above the window's other content.
_Avoid_: overlay, popover component, modal widget

### Bar base
The GUI component level that paints one horizontal band from data: a lead slot, a title slot, and trail slots, at the bar's height and through its tokens. A consumer passes the slots as data, never its own bar markup.
_Avoid_: header component, footer component, bar widget

### Settings row
The GUI component level that paints one Settings row: its label, its detail, and exactly one *Control base* control or *Field base* field. A Settings row is not a list row and holds no list mechanics.
_Avoid_: settings row component, settings item, option row

### Panel base
The GUI component level that owns a framed region's frame, divider, fold, and collapse. The player panel and the collapsed rail and compact strip use it.
_Avoid_: Panel (reserved for the root-composed regions), pane, panel widget

### List intent
The window's neutral request over a list: a `GuiListIntent` pairs the list's opaque `GuiListId` with a `GuiListAct` keyed by the row's stable `GuiRowKey`, and the *Client core* resolves it to the destination's own behaviour. A `GuiHeroIntent` carries the Hero's list and a `GuiHeroAct` the same way. A `GuiPointerAct` carries the semantic `RegionTarget` and the gesture. The window names no destination in any of them.
_Avoid_: list command, row command, pointer point

### List drag
The window's one drag of list rows. A press on a row, then motion past the threshold, starts it. The drag carries the source list, the carried rows, the pointer, and the grab point. The window root captures the pointer. A preview card follows the pointer above every panel. A release over a *Drop target* drops. A release anywhere else, Esc, or a new press cancels. The sources are the Library rows and the Workspace rows that offer Enqueue, the Queue rows, and the Snapcast Snapclient rows.
_Avoid_: ghost, drag ghost, DnD

### Drop target
A list that takes a *List drag*'s drop. The *Queue list* takes a drop between its rows, at the *Insertion position*. The Snapcast list takes a drop onto a group. A target shows nothing at a position where a release would change nothing.
_Avoid_: drop zone

### Insertion position
The place between two Queue rows, or at either end, where a release puts the dragged rows or items. The position changes only when the pointer moves clearly past a boundary. The *Queue list* shows the position as one line.
_Avoid_: insertion line (the line is only how the position paints)

## Audiobookshelf

### Podcast
An Audiobookshelf podcast show or one of its downloaded episodes. The word never means an Emby library. Emby has no podcast feature. A Channel or `podcasts` collection library from an Emby addon receives only generic Emby handling with no podcast behavior.
_Avoid_: Emby podcast, Emby channel, podcast library (bare), podcast channel

### Audiobookshelf library
One Audiobookshelf library shown as a peer tab. It resolves one time into a podcast kind or a book kind at tab selection. Book and Audiobookshelf podcast libraries interleave as peer tabs in the server `/api/libraries` order, exactly as Emby libraries do. No type partition or reorder applies. Identity is Service kind plus library ID.
_Avoid_: ABS library, audiobookshelf collection, podcast library (as kind)

### Downloaded podcast episode
An Audiobookshelf podcast episode stored as downloaded media. It is identified by its `libraryItemId` and `episodeId`. It differs from an RSS FeedEntry and from a remote podcast episode that Audiobookshelf did not download.
_Avoid_: feed episode, podcast item, track

### Audiobookshelf show
One podcast show (series) in an Audiobookshelf podcast library. It is identified by Service kind plus `libraryItemId`. It holds title, author, cover path, and a paged list of downloaded episodes.
_Avoid_: podcast, show item, ABS show

### Audiobookshelf book
One audiobook in an Audiobookshelf book library. It is identified by Service kind plus `libraryItemId` only. Books have no episode identity. It carries title and cover path. It carries the raw author credit (`author_display`) and its first-listed-author surname sort key (`author_sort_key`, through `human_name`, with fallback to the raw credit). It carries book-relative `chapters[]` and `audioFiles` detail. Queueing projects the whole book as one item and one continuous mpv timeline across its audio files. Chapter rows seek in absolute terms against that merged timeline.
_Avoid_: audiobook item, book episode, track

### Audiobook chapter
One book-relative seekable range `{start, end}` in seconds across the whole book timeline, as Audiobookshelf `chapters[]` reports it (it can span audio files). mbv renders each as a first-class row and issues one absolute seek to `start` on the merged timeline on activation.
_Avoid_: track, segment, file part

### AudiobookshelfItem
The nested Audiobookshelf shape of a QueueItem. It is `Episode(AudiobookshelfQueueItem)` or `Book(AudiobookshelfBookQueueItem)`. Ownership follows the QueueItem variant. Shape questions follow the inner variant.
_Avoid_: ABS item, episode-or-book

### AudiobookshelfBookQueueItem
The QueueItem snapshot of a book. It holds content identity, presentation, progress, completion, and Service-scoped artwork identity keyed by `libraryItemId` only. It is a sibling of `AudiobookshelfQueueItem`, never an `episode_id` option. It carries no credential, server URL, playback-session ID, resolved source, or request headers. It matches the redaction boundary of the episode item.
_Avoid_: ABS book item, audiobook episode, book queue entry

### AudiobookshelfQueueItem
The QueueItem snapshot of a downloaded podcast episode. It carries content identity, presentation, progress, completion, and Service-scoped artwork identity. It carries no credential, server URL, playback-session ID, resolved source, or request headers. It is eligible only for Player owners (Owner process, packaged mbvd) with Audiobookshelf setup and credential.
_Avoid_: Audiobookshelf episode, ABS item, feed entry

### Audiobookshelf playback session
Short-lived Audiobookshelf lifecycle state. It opens to resolve and play one episode or one book and to synchronize its progress. It is neither an Emby Session nor an mbv Playback run. It is made just in time for the active slot. Close is bounded and finalized before the next session opens. Monotonic wall-clock listening time accrues only while not paused. Episode sessions use `libraryItemId` plus `episodeId` as key. Book sessions use `libraryItemId` only.
_Avoid_: session, playback run, Emby session

## Feeds

### Feeds Service / Feeds tab
The built-in Feeds Service of mbv and its Feeds tab. They manage RSS and Atom FeedSubscriptions and their FeedEntries. This differs from an Emby homevideos feed view.
_Avoid_: feed view, Emby feed, homevideos feed

### Emby homevideos feed view
The grouped browse surface of an Emby homevideos library, for example a configured YouTube tab. It is a *Tree list* whose top-level *Collection row*s are one per non-empty root folder. Its newest videos and its favourites paint above that tree instead: the *Library summary panel* holds them as its `Recent` tab, the rolling 7, 14, or 30 day window of the newest videos, and its `Favourites` tab. It differs from the Feeds Service and tab. `restore-feed-group-inline-expansion` concerns this Emby homevideos feed view, not the Feeds Service tab.
_Avoid_: Feeds tab, Feeds Service, RSS subscription

### FeedSubscription
A user subscription to one RSS or Atom feed. It holds display name, URL, and FeedKind. It is stored per user in local `config.toml` as `[[feeds]]`. Fetched entries and fetch metadata are not stored. Edit never changes the URL. A changed URL is a new subscription. YouTube channel URLs are normalized to RSS on subscribe.
_Avoid_: feed config, channel, subscription config

### FeedKind
The Audio or Video classification of a FeedSubscription. It is inferred from enclosure MIME types when present (mixed or absent defaults to Video). The user can edit it. It governs queue admission for entries that carry no MIME type of their own.
_Avoid_: feed type, media type, category

### Feed platform
The known service that serves a FeedSubscription. mbv reads it from the subscription's URL alone, with no network request. The known platforms are YouTube, SoundCloud, Spreaker, Audioboom, Patreon, Substack, Spotify (the Spotify for Creators feed host), Odysee, PeerTube, and Internet Archive. Nine show by their host. PeerTube shows by its feed path and filter parameter, because every PeerTube instance has its own host. A generic feed has no Feed platform. It differs from the *Emby homevideos feed view*, which always shows the Emby mark.
_Avoid_: feed source, feed provider, platform (unqualified)

### FeedEntry
One parsed item from a subscribed feed. Identity is guid, else enclosure-URL hash, else title plus pub-date hash. It carries enclosure URL, link, mime type, pub_date, duration in Emby ticks, description, and the normalized subscription URL as `feed_id`. That URL is the stable identity used by local feed-entry state. Each entry carries local `position_ticks` and `played` playback state. It is restored from the local state directory and updated on playback lifecycle events (stop, pause, seek, EOF). Entries never report progress to Emby. Queued FeedEntries are owned snapshots. Deletion of the subscription leaves them playable for the life of the Bound queue.
_Avoid_: episode, post, feed item, rss item

## Remote sessions

A client can also reach playback on another device. It is found through Emby and not through the Owner process. The Owner process is never a remote session. This relation differs from Attach above, even though both involve one process that reaches a Player owner over a socket.

### Session
An Emby-tracked record that some device plays something. It exists apart from mbv, including for non-mbv devices. It is what the playback-target chooser lists. Emby Sessions can advertise a private-LAN control port in `supported_commands` (`mbv-direct-tcp-port`).
_Avoid_: connection, stream, remote instance

### Session watch
Retired term. An Emby Session without a direct endpoint becomes a *Session output* of the Owner when the user selects it. No Client watches the Session of another device.
_Avoid_: Session watch

### Direct remote control
A client with its own control-socket connection to the Player owner of another device. Connect moves only control: the client sees and edits the queue of the connected Player owner, and the music stays where it plays. Disconnect returns the queue panel to the local Owner queue and leaves the peer playing. It gives the same queue management as local playback, that is reorder, remove, and all of it. The device stays the connected row in the playback-target chooser. Attachment does not erase that. The Owner process is never Direct remote control. Copying a queue between Player owners is *Queue handoff* or *Take*, never connect. The local Owner follows the connected Player owner for MPRIS only: it publishes that device's playback on a second MPRIS bus name, with art taken from the local user's own Service setups, and it changes nothing on the device apart from the transport commands of that publisher. The Client publishes no MPRIS itself.
_Avoid_: green pill, remote takeover, queue management (alone)

### Followed owner
The Player owner of another device that this Client controls by *Direct remote control*, named by its endpoint. The local Owner follows it: while the Client holds the attachment, the local Owner publishes that owner's playback on a second MPRIS bus name, so a desktop media widget shows the device's music and sends it transport commands. The art it publishes comes from the local user's own Service setups, so the device receives no request for art. Another endpoint moves the follow, and the user leaving the device ends it ([invariant 50](docs/invariants/50-only-a-user-leave-drops-the-followed-owner.md)). A lost connection does not end it, and neither does the close of the window that follows it. Only a TCP endpoint is followed. Only the local Owner follows: no Client publishes MPRIS, and packaged mbvd follows nothing.
_Avoid_: remote owner (bare), followed device, mirrored owner, MPRIS device, now-playing mirror

### Follower
A ctrl connection admitted for one narrow purpose. It reports one Player owner's transport and sends transport commands to that owner, and it does nothing else. Its Hello claims `playback-follower`. It sends no queue edit, takes no `Ctrl` authority, and claims no window, so the owner still reports the last *Client* exit while a Follower stays. It counts as a status reader, so the owner keeps broadcasting status while a Follower is the only one attached. The local Owner's link to a *Followed owner* is a Follower connection, and the transport commands of that owner's MPRIS publisher travel on it.
_Avoid_: second Client, dummy Client, MPRIS connection, media-widget connection, monitor client

### Queue handoff
The Client action that copies the local Owner queue and its position to a directly reachable peer Player owner, starts the copy there, and stops local playback. It needs playback on the local Owner. It replaces the peer queue without a confirmation prompt. It never stops the source until the peer plays. It stays connected to the peer when it succeeds. It differs from *hand-off*, which moves the active slot between the *Playback outputs* of one Player owner. The reverse action is *Take*. Both actions are the user-facing faces of *Queue transfer*.
_Avoid_: hand-off, push queue, copy on connect

### Take
The reverse of *Queue handoff*. The Client action that copies the queue and its position of a directly reachable peer Player owner to the local Owner, starts the copy here, and stops the peer. It works from a playback-target chooser row with or without a connection. It needs playback on the peer. It replaces the local queue without a confirmation prompt. It never stops the peer until the local Owner plays. It disconnects from the peer when it succeeds from a connection.
_Avoid_: queue handoff (for the reverse), pull queue, control takeover

### Queue transfer
The code-facing name (`queue_transfer`, `PendingQueueTransfer`) for the pending copy machinery that *Queue handoff* and *Take* share: one Player owner's queue and its position are copied to the target and settled in the tick phase that observes the start slot. The user-facing actions for its two directions remain *Queue handoff* and *Take*.
_Avoid_: queue sync, queue move

### Queue scope
Retired term. Each Player owner keeps its own queue. The queue panel shows the queue of the connected Player owner, or the local Owner queue when no peer is connected. Connect moves control only; *Queue handoff* and *Take* copy a queue. In the GUI the Queue chooser now picks the shown entry; it is not a Queue scope.
_Avoid_: split view, pill state, Local scope, Remote scope, scope pill, scope switching, Queue scope

### Library route
A stored per-library assignment that sends playback of that library to a selected device. It is set from the library-routing picker and not from the playback-target chooser. It is stored as `lowercased name -> tcp://host:port` endpoint (device name is transient in the picker and resolves at once to an endpoint before storage). It is independent of Session output and Direct remote control. Connection through the playback-target chooser tears down an active route first. The Settings screen manages routes. Hand edit of `config.toml` is supported. Malformed non-`tcp://` values are logged and skipped.
_Avoid_: routing, daemon route

## Cast

### Cast receiver
A Google Cast device found on the LAN through mDNS. It appears as a row in the playback-target chooser with Emby sessions. It is identified durably by its advertised identifier across address changes and not by a stored host or port. It is called a cast target once mbv attaches to it. That is the receiver in its role as the *Playback output* of the Owner.
_Avoid_: chromecast device, TV, cast device

### Cast attachment
The relation of a Player owner to the Cast receiver that is its *Playback output*. Selection of one makes that receiver the output of the Owner. A receiver becomes the output only by explicit user selection. The Owner never selects a receiver at start. When local playback is active, the Owner hands it over. It connects to the receiver first. Only after the connect succeeds does it stop the old output. It then loads the active slot on the receiver at its position. Playback targets are mutually exclusive. A cast output, an Emby Session output, a direct remote, and a library route cannot be active at one time. A Session selection while a receiver is the output is a hand-off. When the user selects a Direct remote while a receiver is the output, the Owner stops the receiver and returns to local playback. While the output is a receiver, the Owner reconnects after a dropped connection. It joins the running receiver app and does not launch it again. It differs from Attach above. It is not a ctrl connection and makes no Client relation, even though both name one process that reaches a playback target.
_Avoid_: attach (bare, without "cast"), cast session, cast connection, Queue handoff

### Dispatch
Retired term. The receiver holds no queue of its own. The Owner loads the active slot on it and advances through the canonical queue. Use *Playback output* and *Cast attachment*.
_Avoid_: Dispatch, dispatched queue

### Uncastable
An item that the mbv queue holds and that cannot go to a cast receiver. It has no retrievable media URL. It has a credential that lives only in a request header. For Audiobookshelf, it can be a multi-file book whose position has no form on a receiver without harm to its stored resume point. It is reported to the user by name and reason and not replaced or dropped in silence. It differs from Unplayable item, which never enters the queue of a Player owner at all.
_Avoid_: unplayable (cast), unsupported item, skip reason

### TV content mode
One selectable mode of the top-level pill row of a TV library. It is `Latest`, `Upcoming`, an alphabet range (`A-I`, `J-R`, or `S-Z`), or `All` (small libraries only). The row appears only at the top browse level while not searching. `Latest` is a flat episode list that plays directly. `Upcoming` is a flat list of *Upcoming premieres* that open their series. The selected mode is part of the sticky library position. It follows [`tv-library-content-modes`](openspec/specs/tv-library-content-modes/spec.md).
_Avoid_: TV pill (for the mode), TV range (for the whole row), TV tab (for the mode)

### TV letter range
The TV-only set of alphabet range pills. They are `A-I`, `J-R`, and `S-Z`. `A-I` sorts names before `J` and includes non-letter names under a `#` in-list header. `J-R` spans from `J` up to but not including `S`. `S-Z` spans from `S` onward. They are offered above the pill threshold instead of the movie library ranges. They follow [`tv-library-content-modes`](openspec/specs/tv-library-content-modes/spec.md).
_Avoid_: TV alphabet (bare), letter pill (for the set), movie range (for TV)
