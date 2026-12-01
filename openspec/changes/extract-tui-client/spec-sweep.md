> Input for tasks group 6. A read-only agent produced this classification on 2026-11-29 from keyword
> searches and partial reads, so it did not read every requirement body. Treat every line as a lead,
> not a verdict. The delta files already written in `specs/` supersede the entries for `pin-swap`,
> `pinned-launch`, `owner-actions`, `owner-program`, `local-daemon-tray`, `daemon-lifecycle`,
> `ctrl-protocol`, `ctrl-protocol-conformance`, and the whole-capability removals in `specs/`.

# Spec classification for the TUI extraction (110 capabilities in `openspec/specs/`)

I read these specs in full or in the relevant parts: `pin-swap`, `pinned-launch`, `owner-actions`, `owner-program`, `client-interaction-core`, `shared-list-components`, `semantic-input-arbitration`, `ui-design-language`, `ui-design-system`, `pill-selector-presentation`, `local-daemon-stay-alive`, `local-daemon-single-instance`, `local-daemon-thin-client`, `local-daemon-tray`, `emby-remote-play`, `service-independent-startup`, `toast-notification-semantics`, `library-row-artwork`, `dimmed-backdrop-images`, `remote-queue-disconnect` and `artist-keyboard-navigation`.

I read parts of these: `panel-mode`, `daemon-lifecycle`, `interactive-component-framework`, `mouse-input`, `canonical-media-lists`, `library-panel`, `library-list-hero`, `queue-playback-panel`, `queue-canonical-list`, `configurable-keybinds`, the `gui-*` specs and the `tv-*` specs.

For the other specs I used full keyword greps for TUI, terminal, pin and CLI flags, plus every `### Requirement:` header. Headers below are copied verbatim from those greps. I did not read every requirement body.

Where a capability is TUI presentation that `gui-client` already restates independently, I mark it REMOVE. Where I could not confirm that the GUI covers the same rule through `mbv-client-core`, I mark it UNSURE.

Facts that change the delta files:
- `gui-client` says the GUI follows "the design canvas, not the TUI". So the TUI-era Library, Hero and Queue layout specs are TUI-only.
- The GUI still uses these through the core:
  - the Router's `Deferred` outcome;
  - Home "Continue watching / Recently added";
  - the `mbv-theme` `Role` and `Surface` types;
  - the `mbv-surfaces` list and `MediaList` state;
  - the `mbv-client-core/src/app/pin` module still exists.
- `mbv-gui/src/core_thread/tick_host.rs` says "The GUI never initializes the idle feed". `mbv-gui` has no visualizer code.
- The GUI has its own mismatch window with Restart and Quit buttons.
- The open change `add-gui-pin-window` keeps the `[panel]` keys `side`, `reserve`, the four gutters and the accent keys. Its design keeps `width` and `width_expanded` TUI-only. It also modifies `gui-settings-screen` requirement "Settings with no effect on the GUI are hidden". Apply this extraction's delta on top of that change.
- `add-gui-pin-window` has the GUI link pinwin as a library. That conflicts with `pinned-launch` requirement "No panel library is linked". It is REMOVE below.

---

## REMOVE (whole capability leaves)

- **panel-mode**: terminal Power View cycle on `x`, mini view under 80 columns, and the pinned views. Every requirement is TUI layout. The core keeps `PanelIntent::CyclePanelMode`; that is code, not spec.
- **tui-launch-state**: the TUI launch snapshot and its Pin swap save. The GUI has its own launch location in `gui-client`.
- **tui-state-reset**: the TUI F2 Reset UI State action. The GUI version lives in `gui-settings-screen`.
- **interactive-component-framework**: TuiRealm `AppComponent` framework. UNSURE on three requirements that may describe core rules the GUI also reaches:
  - "The panel-focus switch is bound to Ctrl+arrow, not plain arrow": the router-owned `panel_left`/`panel_right` defaults stay in the core.
  - "Every component request has a handler or a documented no-op, enforced by exhaustive matching": `AGENTS.md` carries the same rule.
  - "Mounted-component focus has one authority": `client-interaction-core` states the focus stack.
- **mouse-input**: terminal mouse events, hit arbitration, mouse capture, column and split resize. UNSURE on two requirements:
  - "Wheel scrolling moves the viewport by a uniform step": `gui-client` scenario at line 449 says the queue cursor "follows the TUI wheel rules". Reword that scenario.
  - "Wheel scrolling loads further library pages": this may be core paging that the GUI also uses.
- **pill-selector-presentation**: TUI pill appearance.
- **dimmed-backdrop-images**: terminal halfblock image protocol.
- **right-panel-arrangements**: TUI Wide and Narrow hero arrangements.
- **library-list-columns**: terminal column count.
- **library-hero-overlay**: the TUI non-Wide Library overlay.
- **library-list-hero**: the TUI Wide and inline hero. UNSURE on two requirements: "Series hero artwork has consistent cache identity" and "Hero artwork cache entries are consumer-isolated". They are written around terminal image re-encode and probably not GUI-relevant. The GUI uses `{id}:P` hero cache keys.
- **library-panel**: the TUI Library panel skeleton. UNSURE on these requirements, which hold rules the GUI re-states in `gui-client`. Check that `gui-client` really covers them:
  - "Workspace rows mark the queue's now-playing item"
  - "Workspace now-playing matching is by item identity"
  - "Audiobookshelf chapters mark the playing chapter by book position"
  - "A Movie hero's metadata rows carry genres and provider links"
  - "A Movie hero carries a cast and crew table"
  - "The Movie hero's IMDb link opens the provider URL when clicked"
- **music-library-hero**: TUI Wide hero for grouped Music.
- **queue-playback-panel**: the TUI queue column, visual slot and terminal-column seekbar. UNSURE on "The queue panel names the Player owner whose queue it shows". `gui-queue-chooser` covers a similar rule.
- **queue-artwork-title-overlay**: title drawn on terminal artwork.
- **canonical-media-lists**: TuiRealm `WideMediaList`. UNSURE on four requirements that describe shared `mbv-surfaces` list state:
  - "Stable targets cross every canonical boundary"
  - "Selection summaries do not duplicate list authority"
  - "Selection intents preserve list order and origin"
  - "Shared rows are provider-neutral and bounded"
- **system-audio-visualizer**: the terminal vectorscope. UNSURE: the `mbv-visualizer` capture worker and the `visualizer_glyph` config key stay in the repo.
- **idle-feed-rotation**: the GUI never initializes the idle feed. UNSURE: the idle-feed code still sits in `mbv-client-core`.
- **sessions-sidebar**: F3 sidebar. The GUI uses the Settings Sessions section. UNSURE.
- **global-search-sidebar**: the TUI side panel. The GUI Search is specified in `gui-client`. UNSURE.
- **inline-library-search**: the TUI search bar that replaces the pill row. UNSURE.
- **grouped-music-tree-browser**: defined through the TUI `TreeBrowser`. UNSURE, because it holds the Grouped Music tree rules. The GUI states its own tree in `gui-client` "The Music list is the canvas tree".
- **tv-tree-browsing**, **tv-letter-filtering**, **tv-library-content-modes**: TUI pills and tree. UNSURE: the Latest and Upcoming data rules (for example "Upcoming loads once per session with a named failure and a retryable fetch") are also used by the GUI "New" and "Upcoming" views.
- **feeds-service-wide-list**: TUI Wide rail framing. UNSURE.
- **artist-keyboard-navigation**: TUI Ctrl+PageUp and Ctrl+PageDown no-ops. UNSURE.
- **audiobookshelf-podcast-library-ui**: TUI pill selector and terminal Wide hero. UNSURE. One requirement duplicates "Personalized shelves appear only as podcast Latest", which also sits in `audiobookshelf-podcast-browsing`.

---

## MIXED

Each header is verbatim. Requirements not listed are untouched.

### pin-swap
- REMOVE "The Tray offers one Pin swap action"
- REMOVE "`mbv-tui --swap-panel` runs the Pin swap"
- REMOVE "Pin replaces the newest unpinned Client"
- REMOVE "Unpin replaces the pinned Client with a terminal Client"
- REMOVE "The old Client leaves only after the new Client attaches"
- REMOVE "A failed Pin swap leaves the old Client in place"
- MODIFY "The Tray offers Open while no Client is attached". Drop "directly above Pin", the Unpin scenario and the pinned scenario.
- MODIFY "Open starts a GUI Client". Drop `mbv-tui --open`, "take no part in Pin swap" and the scenario "The opened GUI Client is never a swap target".
- MODIFY "Open shares the Pin swap launch rules". Reword to one Open launch slot, keep the 10-second timeout notification.
- MODIFY "Launches start the Owner's own build after its binary file changes". Drop `mbv-tui`, Pin and Unpin. Keep `mbv`.
- Suggest renaming the capability, because only Open remains.

### pinned-launch
- REMOVE "Pin flag", "Panel start failure", "Focus accent applies at launch", "Panel toggle", "Panel width decides pushing or covering", "Hidden panel follows its width", "Pinned Client identity", "Pin terminal"
- REMOVE "No panel library is linked". Reason: GUI pin links pinwin as a library. UNSURE: confirm that `add-gui-pin-window` states the GUI link.
- MODIFY "Desktop entry". Drop the last sentence about `mbv-tui --pin`.
- MODIFY "Panel layout settings". Keep `side`, `reserve`, `gutter_*`, `accent*`. Drop `width`, `width_expanded`, `pin_terminal`, `terminal`, the F2 Panel page and the live pinwin request behaviour. Live apply moves to `gui-pin-window`.
- "Retired pinned width keybinding": the behaviour stays (ignore `pinned_width_toggle` with one warning), but the capability goes. Move it to `configurable-keybinds` (UNSURE on where it lands).

### owner-actions
- REMOVE "Each Owner action has exactly one CLI flag"
- REMOVE "The CLI asks the running Owner process and reports acceptance"
- REMOVE "The Tray and the CLI run the same Owner action"
- MODIFY "An Owner action request is not a Client". Drop the `--swap-panel` and TUI scenarios and "never the target of a Pin swap". UNSURE: remove it if no external client uses `OwnerAction::Open` over the wire.

### owner-program
- MODIFY "The Owner process runs from its own program". Drop `mbv-tui`. Remove scenario "The TUI program does not host the Owner".
- MODIFY "Clients start the Owner program beside them". Drop the TUI scenarios.
- MODIFY "Every release artifact installs the Owner program". It becomes `mbv` and `mbv-owner`.

### local-daemon-tray
- MODIFY "The tray controls the daemon's playback". Replace `mbv -q` with graceful shutdown.
- MODIFY "A missing tray is not an error". Drop the scenario "Stopping a daemon with no tray", which relies on `mbv -q`.
- REMOVE "The Tray icon toggles the pinned panel"

### local-daemon-stay-alive
- MODIFY "Stay-alive hosts playback in a local daemon". Reword TUI and terminal to Client, drop `mbv-tui`.
- REMOVE "Stay-alive is selected by configuration or the `-d` flag". Reason: CLI flag. Configuration-only selection is already in `daemon-lifecycle`.
- MODIFY "Authentication precedes daemon start". UNSURE: the interactive terminal login is TUI-shaped; check the GUI path.
- MODIFY "A client exiting never stops the local daemon". Drop terminal and SSH wording.
- MODIFY "Stopping the local daemon is always explicit". Replace `mbv -q` with tray Quit or a signal.

### local-daemon-single-instance
- MODIFY "Refusing a second terminal explains how to proceed". Reword "terminal" to "Client".
- REMOVE "`mbv -q` stops the local daemon". UNSURE: the signal-only-while-lock-held rule should move to `daemon-lifecycle` if the core still has `signal_owner`.
- MODIFY "The local daemon holds the owner lock". Drop "no terminal UI" wording.
- MODIFY "A local Client never attaches to an Owner with a different version or wire". Drop the terminal-prompt wording. Drop the scenario with an explicit `unix://` endpoint (CLI). UNSURE.
- MODIFY "The mismatch prompt offers restart or quit". The GUI paints Restart and Quit buttons. Drop the `mbv -q` text and the scenario "Standard input is not a terminal".
- MODIFY "Settings shows the version information of the Client and the Owner". Drop "in the TUI Client and".

### local-daemon-thin-client
- MODIFY "Clients present the full terminal UI". Rename it. Remove the TUI scenarios; keep the GUI scenario.
- MODIFY "Several clients may be attached at once". Drop "in another terminal".
- MODIFY "Session continuity is not provided". Drop the `tui-launch-state` reference.
- MODIFY "Every local Client shows the owner's accepted queue". Drop the TUI sentence and the scenario "The TUI and the GUI show different queues". UNSURE.
- MODIFY "A client shows when playback outlives it". Drop the "terminal" wording. UNSURE: the indicator may be TUI-only.

### daemon-lifecycle
- MODIFY "Stay Alive is the sole configuration policy for TUI-exit lifetime". Rename it. Reword TUI to Client. Remove the scenarios "Legacy daemon flag is rejected" and "Removed daemon-connect flag is rejected" (CLI flags).
- MODIFY "Quitting with Stay Alive off stops this machine's local daemon". Drop the Pin swap sentence. Replace `mbv -q`.
- MODIFY "Accepted shutdown is unconditional"
- MODIFY "Coordinated shutdown durably preserves the authoritative queue"
- MODIFY "Ordinary disconnect is not shutdown"
- MODIFY "The daemon reads Stay Alive when it decides"
- MODIFY "A shutting-down daemon admits no client"
- MODIFY "Stay Alive off admits one client". Drop the Pin swap exception and the scenarios "Pin swap with Stay Alive off" and "`mbv --swap-panel` with Stay Alive off". Reword the "Second terminal" scenario.

The five requirements marked only "MODIFY" above need TUI reworded to Client.

### daemon-disconnect-handling
- MODIFY "A deliberate shutdown is announced before the socket closes". The scenario names `mbv -q`.
- MODIFY "Clients exit cleanly on an announced shutdown". Drop "restore the terminal".
- MODIFY "Recovery options behave distinctly". Drop "restore the terminal".

### daemon-multi-connection and ctrl-protocol
- MODIFY "Multiple concurrent ctrl client connections" (`mbv -q` mention, `daemon-multi-connection`).
- MODIFY "Protocol version 10 is current" (`mbv -q` mention, `ctrl-protocol`). UNSURE.

### ctrl-protocol-conformance
- MODIFY "The fixture corpus covers every wire shape". Drop the pin-swap hello. UNSURE on the owner-action hello. Regenerate the schema once for `OwnerAction::SwapPanel` and the SwapPrepare/SwapQuit events.

### local-owner-mpris
- MODIFY "A Client attached to the local Owner publishes no MPRIS". Replace the scenario "Two local Clients", which names a terminal Client and the pinned panel.

### emby-remote-play
- MODIFY "A remote Play leaves local UI interaction unchanged". Drop panel mode and pinned panel width. Remove the scenario "A remote Play keeps the expanded pinned view".

### emby-library-aggregation
- REMOVE "The TUI Client is unchanged"

### named-queues
- MODIFY "Clients without named queues see the current queue". Replace the scenario "The TUI follows the current queue" with a generic older Client. UNSURE.

### client-interaction-core
- MODIFY "Interaction behaviour lives once". Remove the scenario "The GUI Library panel changes a rule". Drop TUI wording.
- MODIFY "Surface state is independent of any Client". Minor wording.
- MODIFY "The core focus stack is the one focus authority". Drop the TUI sentence and the TUI scenarios.
- MODIFY "Keys and pointer events are neutral". The scenario names the TUI Client.
- REMOVE "Clients map their size to shared breakpoint classes". Reason: the GUI derives no breakpoint class. UNSURE: `mbv-surfaces/breakpoint.rs` still exists.
- MODIFY "Shared Client state uses neutral values". Drop "terminal cells" and "terminal size".
- MODIFY "The Client core names no Client". Drop the "terminal size" example.
- MODIFY "No Client contains another Client's code". Keep the GUI side. Remove the TUI scenarios.

### semantic-input-arbitration
- MODIFY "One arbiter combines policy and leaf disposition". Reword "terminal key" and "Interactive Component" to key and focused surface. `gui_core/input.rs` mirrors this.
- MODIFY "Context-sensitive global actions are deferred candidates without timing state".
- UNSURE on "Local-state projections are not routing authority" and "Interaction origin survives focus changes". They mention the status presentation and the context menu, which are TUI-shaped.

### shared-list-components
- REMOVE "A nesting list shape owns expansion". UNSURE: the GUI tree has its own expansion.
- REMOVE "Right navigation expands, activates roots, and no-ops on expanded descendants"
- REMOVE "Nesting destinations use one complete shared TreeBrowser"
- REMOVE "Grouped Music is a consumer rather than an implementation of TreeBrowser"
- REMOVE "TreeBrowser supports optional structural group headings"
- REMOVE "A three-line flat presentation shares the ordered-list seam"
- REMOVE "Three-line rows resolve as one unit with inert separators"
- REMOVE "List-shaped overlays hold their list in the shared list owner". UNSURE: the Playlists overlay and the Global Search sidebar are TUI.
- The other requirements are generic list mechanics in `mbv-surfaces` and are untouched.

### ui-design-language
- MODIFY "Colour roles have one definition". Reword "The TUI" to the UI.
- MODIFY "Raw colour primitives are private". UNSURE: `Color` wording.
- REMOVE "Focus state colouring is centrally controlled". UNSURE: `PanelFocus` pane bit.
- REMOVE "Inverted spans swap a role and a fill"
- REMOVE "A surface follows its paint site's own focus condition"
- MODIFY "Per-screen colour exceptions are named variants". Delete the inline hero Model A and B paragraphs, the pill bar scenarios and the tall image scenario. Keep the named-variant rule.
- Kept as they are: "One surface table maps a surface to its fill" and "One concept takes one colour identity". The GUI uses the `mbv-theme` `Role` and `Surface` types.

### ui-design-system
- REMOVE "Screens use canonical UI ownership boundaries"
- REMOVE "Structural variation uses an approved vocabulary"
- REMOVE "Bespoke rendering is explicit"
- REMOVE "Hero content is provider-neutral at the UI layer". UNSURE.
- REMOVE "Named primary media browsers reuse the canonical list controls"
- REMOVE "Canonical-list exceptions are explicit"
- REMOVE "Each implementation slice proves composition before deleting loops"
- REMOVE "Slice boundaries remain review and rollback boundaries"
- REMOVE "Canonical controls are the sole list painter"
- REMOVE "Implementation and acceptance form one verified slice"
- REMOVE "Screen modules do not paint"
- MODIFY "UI development guidance is discoverable". Repoint it from `docs/architecture/tui-frontend.md` to the GUI guide. UNSURE.
- MODIFY "Palette primitives are not a public API". UNSURE.
- MODIFY "The palette is one closed meaning-free colour vocabulary". Drop the Ratatui `Color::` wording. UNSURE.
- MODIFY "Theme colours resolve at paint time". Drop the queue band indicator exception. UNSURE.

### gui-client
- MODIFY "The GUI Client is a separate program". Drop `mbv-tui` and TUI wording.
- MODIFY "The GUI program ships beside the terminal program". Rename it. Install `mbv` and `mbv-owner`.
- MODIFY "The GUI Client attaches to the Owner process as a Client". Drop the TUI wording. Remove the scenarios "A TUI Client and a GUI Client are attached at once" and the second-TUI refusal scenario.
- MODIFY "The GUI Client never runs playback". Drop "as it does for a TUI Client".
- MODIFY "The first GUI slice presents the player panel of the design canvas". Drop two TUI comparisons: "The TUI layout SHALL NOT be the reference" and "as the TUI's visual slot paints".
- MODIFY "GUI keyboard interaction matches the TUI Client". Rename it. Drop the "TUI Client's default bindings" sentence and the "as the TUI Client does" scenario lines.
- MODIFY "GUI pointer input resolves through semantic targets". Replace the TUI wheel and click references at lines 434, 444 and 449.
- MODIFY "The GUI Client uses the typography and colours of the canvas". Drop "the TUI's palette stay unchanged".
- MODIFY "The GUI presents the Library panel beside the Queue panel". Drop "not the TUI Client" and "as the TUI Client".
- MODIFY "A router destination step opens a presented destination". The scenario says "next TUI tab".
- MODIFY "The Library keys act on the hovered row". The scenario says "the TUI's folder-play rule".
- MODIFY "Shows selects one view". Delete "The TUI Client's Shows modes SHALL NOT change."
- MODIFY "Shows paints the New and Upcoming lists". Delete "The TUI Client's Home SHALL NOT change."
- MODIFY "The GUI Client keeps its own launch location". Remove the scenario "The GUI and the TUI exit in turn".
- MODIFY "The letter rail jumps a name-sorted list". Drop "replaces the TUI's letter-range pill row".
- MODIFY "Library lists and Workspace tables paint through shared parts". Drop "the TUI's rows use".
- MODIFY "The window content holds the Library panel's interaction state". Remove the scenarios "The TUI Client browses a library" and "The TUI Client queue is unchanged".
- Also update the Purpose line, which says "same Owner relationship as the TUI Client".

### gui-settings-screen
- MODIFY "Settings with no effect on the GUI are hidden". Drop "which the TUI Client still edits". Stack on `add-gui-pin-window`.
- MODIFY "A setting change applies and is saved as in the TUI". Rename it and make it self-contained.
- MODIFY "Value settings are picked from their list" (line 234: "TUI's effect", "subtitle modes the TUI cycles through").
- MODIFY "Choice-list settings are edited in place" ("TUI's multiselect commit").
- MODIFY "Library routes are edited in the Library section" ("TUI's route editor").
- MODIFY "Services shows each Service and its setup" ("the TUI offers", "as the TUI's does").
- MODIFY "Feeds manages the feed subscriptions" (scenario names "the TUI's add-failure notice").
- MODIFY "Keys lists the bindings that act in the GUI". Reword the scenario "A TUI-only action is not listed".
- MODIFY "Playlists offers the TUI's playlist actions". Rename it. Drop "as the TUI's does".
- MODIFY "Reset UI State resets the GUI's presentation". Drop "or the TUI Client's saved state".

### gui-queue-chooser
- MODIFY "The chooser and its controls are reachable from the keyboard". Drop "The TUI Client's bindings SHALL NOT change." Remove the scenario "The TUI keeps its keys".

### configurable-keybinds
- MODIFY "Bindings are exposed in the settings panel and help". Drop the help sidebar parts. UNSURE.
- REMOVE "The help chord column is measured from the rendered rows". UNSURE.
- MODIFY "A settings save leaves the key bindings as the file has them". Replace the scenario "A TUI settings save keeps a GUI rebind".

### service-independent-startup
- MODIFY "TUI entry is independent of Remote Services". Reword TUI to Client and the app. The scenario "Destination Latest is available with only Audiobookshelf or Feeds configured" names pills.
- MODIFY "Remote Services initialize after TUI entry"
- MODIFY "Empty setup opens Services settings"

### service-management
- MODIFY "Service replacement and removal clear owned state". The scenario at line 99 says "the TUI and Feeds Service SHALL remain usable". I could not re-read the exact header before the runway ended, so check it.

### audiobookshelf specs
- `audiobookshelf-progress-refresh`: MODIFY "Socket.IO connects only in the terminal UI process, tied to Audiobookshelf Service lifecycle" (reword "terminal UI process" to Client process). MODIFY "user_item_progress_updated merges into cached progress by provider-qualified identity" ("the terminal UI SHALL relay").
- `audiobookshelf-service-setup`: MODIFY "Configured Audiobookshelf initializes independently" ("After TUI entry", "the TUI starts").
- `audiobookshelf-podcast-browsing`: MODIFY "Podcast artwork is authenticated and Service-scoped" (terminal image protocol). REMOVE "Podcast libraries use the flat episode feed presentation" (terminal-size scenarios). REMOVE "Downloaded episodes use the shared list row presentation". UNSURE on both REMOVEs.
- `audiobookshelf-book-browsing`: REMOVE "Book libraries use the Wide hero arrangement". MODIFY "Book artwork is authenticated and Service-scoped" (terminal images disabled). UNSURE on "Chapters render as first-class rows in the persistent list" and "The selected book hero shows an inline progress percentage".

### application-logging
- MODIFY "Info is the default log level" (scenario names `mbv`).
- MODIFY "Log level flag". `mbv` takes no flags, so it applies to `mbvd` only. UNSURE: how the Owner reads its level.
- MODIFY "Correlation fields". The TUI scenarios become Client.

### cast-session-control
- MODIFY "A hand-off asks the user first". Drop "Both Clients (the TUI and the GUI Client)".

### daemon-playback-intents
- MODIFY "Scope is limited to direct daemon playback". The scenario names "the TUI".

### pipe-playout-latency
- MODIFY "Pipe latency presentation is route-specific". "TUI" becomes Client.

### playback-resume
- MODIFY "A row shows resume state exactly when Play would resume". Drop "both the TUI Client and the GUI Client".

### player-target-locality
- MODIFY "Current player locality follows its daemon endpoint". "The terminal UI process SHALL..." becomes Client.

### non-audio-fall-through
- MODIFY "Local Player preparation precedes ending the attachment". "terminal UI process" becomes Client.

### unified-playback-queue
- MODIFY "Relative navigation is resolved by the daemon Player owner" (scenario names the TUI via MPRIS).
- MODIFY "Client-initiated slot jumps are requested from the Player owner" ("terminal UI process").

### owner-playback-output
- MODIFY "The packaged owner has only local playback". The scenario names "selects an Emby Session from F3".

### queue-handoff
- MODIFY "Hand off and Take need playback on the source". The scenario "Stale F3 row shows the peer playing" names the F3 sidebar.

### remote-queue-disconnect
- MODIFY "Disconnecting from a remote mbvd returns to the local unified queue". The scenario uses the `d` TUI chord. UNSURE.

### toast-notification-semantics
- MODIFY "Four-class severity model". Remove the TUI skip-intro and next-up statements and scenarios.
- MODIFY "Silent neutral toasts, no bell". Drop the terminal bell. The scenario says "a TUI starts".
- MODIFY "Toasts accumulate". Remove the scenario "The TUI shows the newest toast".
- UNSURE on "Status bar messages expire unanswered".
- Also update the Purpose line.

### feed-subscriptions
- MODIFY "Feed entries refresh only on explicit user action" (F5, `r`, Panel focus).
- MODIFY "Subscriptions are managed through an overlay" ("F2 Settings panel").
- MODIFY "Feeds offers a Latest mode beside its existing group and watched selectors" (pill and `w`). UNSURE.

### destination-latest-modes
- REMOVE "Every eligible destination offers Latest beside its existing selector choices".
- REMOVE "Latest markers follow their destination pills".
- REMOVE "Latest rows play directly in non-Wide geometry".
- REMOVE "Wide Latest lists show the selected item's hero".
- UNSURE on "Sunsetting hidden_latest does not hide Latest" and "Destination Latest lists load lazily".
- MODIFY "Latest uses the destination's existing source independent of Home" and "Latest retains destination-independent item actions and metadata". Reword the pill and gutter wording. The GUI Home and the "New" list use these source rules.

### home-latest-sections
- MODIFY "Home is presented as Continue with no Selector row". UNSURE: TUI selector and tree wording.
- MODIFY "Recently added combines every Latest-bearing destination" (Latest pill wording).
- REMOVE "Home restoration lands on the first item". UNSURE: TUI launch snapshot.
- The GUI Home uses the other requirements (for example "Continue watching holds at most ten items").

### context-menu (UNSURE overall)
The GUI has its own row menu, but the core builds the menu entries.
- MODIFY "Keyboard-triggered menu anchors to the selected item" (line 23: "terminal renderer MAY clip").
- REMOVE "Right-click on the visual slot opens its menu".
- REMOVE "The visual slot menu offers the other content and hide".
- REMOVE "Selector pills open no context menu".
- The entry-set requirements ("Library lists share one standard action set" through "List-specific removals follow the standard entries") are shared and stay.

### media-list-multi-select (UNSURE)
- MODIFY "Multi-selection is uniform across canonical lists" (terminal resize).
- MODIFY "Mouse gestures build a multi-selection" (terminal Shift+Click note).

### queue-canonical-list
- REMOVE "Queue composes canonical fixed-row mechanics".
- REMOVE "Queue preserves the visual contract through continuous verification".
- REMOVE "Queue rows reorder by pointer drag". UNSURE: `gui-client` has its own drag reorder.
- MODIFY "Queue projection is bounded presentation data". UNSURE: the projection is in `mbv-client-core`, but the text mentions what "the child paints".

### playlist-management (UNSURE)
- REMOVE "Playlists panel hint bars list the actions".
- REMOVE "Open-playlist rows match playlist list rows".
- REMOVE "Key bindings for playlist management". UNSURE.
- The other requirements are shared behaviour. `gui-settings-screen` reuses them.

### twitch-url-playback (UNSURE)
- REMOVE "A keybind action opens the Twitch URL prompt". The GUI has no prompt.
- REMOVE "The prompt accepts only Twitch hosts". UNSURE.
- MODIFY "Submit plays the URL at once as a Twitch item".
- The Purpose line says "into the TUI".

### stable-music-library-grouping (UNSURE)
- MODIFY "Stable redraw behavior" (terminal redraws).
- MODIFY "Responsive grouped-view continuity" (terminal resize, Wide and non-Wide).
- MODIFY "Music grouping metadata is warmed at startup" (scenario names "the TUI").

### ast-grep-tripwires (UNSURE, minor)
- MODIFY "Dispatch matches carry no wildcard arms". The text names "image-protocol name, a pill index". The "eight shipped directives" count depends on TUI code.

---

## UNTOUCHED

audiobookshelf-book-playback, audiobookshelf-played-state, audiobookshelf-podcast-playback, audiobookshelf-podcast-queueing, audiobookshelf-podcast-source-resolution, cast-device-discovery, cast-media-dispatch, clocked-audio-output, domain-error-types, emby-favourites, enqueue-feedback, feed-entry-state, feed-queue-item, feed-url-normalization, gui-toasts, headless-playback-memory-footprint, library-row-artwork, mbvd-service-administration, mpv-overlay-scripts, mpv-playback-policy, mpv-process-isolation, packaged-daemon-service-runtime, playback-run-lifecycle, queue-content-shuffle, video-feed-playback-buffering

Three more specs have no TUI keywords but might need work:
- UNSURE `feed-home-video-group-view`: it uses "pill" wording for what the GUI shows as dropdown entries. I left it untouched because the rules are data rules.
- UNSURE `item-library-navigation`: the core owns `NavigateLanding`, but it mentions the TUI Hero Workspace.
- UNSURE `service-browse-dispatch`: it mentions help actions and left-panel wording.

Notes on four spec ids:
- `domain-error-types` and `mbvd-service-administration` mention a terminal only for the `mbvd` CLI, which stays.
- `ctrl-protocol` has no pin or swap text. Hello capabilities `pin-swap` and `pinned-surface` appear only in `ctrl-protocol-conformance` and `pin-swap`.
- Only `configurable-keybinds` and `semantic-input-arbitration` are cross-referenced; `configurable-keybinds` cites `semantic-input-arbitration`, which stays.
- `local-daemon-thin-client` cites `tui-launch-state`, which is removed.
