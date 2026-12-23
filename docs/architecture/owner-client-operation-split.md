# What the Owner Runs, What the Client Runs

**Status:** current as of `3-add-owner-program`.

Every local launch is a Client of the per-user Owner process. The Owner
process is the only local Player owner. It runs from its own program,
`mbv-owner`, which carries no Client ([ADR
0044](../adr/0044-the-owner-runs-from-its-own-program.md)). The two processes split the
work of the app. This table records which side runs each operation. The
domain terms are defined in [CONTEXT.md](../../CONTEXT.md). The ownership decisions are
[ADR 0029](../adr/0029-stay-alive-process-owns-and-persists-its-queue.md),
[ADR 0030](../adr/0030-owner-process-is-the-only-local-player-owner.md), and
[ADR 0044](../adr/0044-the-owner-runs-from-its-own-program.md).

The rule behind the table: the Owner holds playback and queue authority. The
Client holds presentation, Service reads, and desktop surfaces. Requests cross
ctrl. Data never does. No Service credential crosses ctrl.

| Domain | Owner process runs | GUI Client runs |
| --- | --- | --- |
| Playback run | Spawns and ends the mpv child process per Playback run; holds the mpv IPC socket (`mbv-player`, [ADR 0032](../adr/0032-mpv-runs-in-a-child-process.md)) | Nothing. It never touches mpv |
| Transport | Executes pause, seek, volume, mute, stop. Resolves `Step(Direction)` targets (`relative_step_target`) | Sends `PlaybackIntent` / `PlayerCmd` / `Step` over ctrl. Shows optimistic state until the Owner confirms |
| Run lifecycle | Decides resume versus restart at entry start (`mbv-player` start-position rule). Ends the run when nothing can play (`stop_for_unrecoverable_error`, [invariant 24](../invariants/24-run-ends-when-nothing-can-play.md)) | Shows run state from Owner snapshots |
| Progress | Reports watch position to Emby and Audiobookshelf from the run (`mbv-player` report worker) | Shows progress. Sends `ProgressUpdate` for remote-sourced changes |
| Queue | Holds the only canonical Bound queue: slots, order, lineage, consume. Applies every edit. Persists it across restarts. Owns the queue order | Builds and submits queues (`UnifiedQueueReplace`, append, remove, move, clear over ctrl). Displays adopt-only snapshots |
| Owner admission | Tests media kind, loaded Service setup, and transport for each item before it enters the queue | Strips Unplayable items before submission. Shows the structured rejection |
| Service setup | Rereads committed owner-local setup on `ApplyServiceSetup`. Setup values and credentials never cross ctrl | Validates the server and Service credential against the remote. Commits setup owner-locally. Sends the apply request |
| Service reads | Resolves playback streams for the run | All browsing: library fetches, pagination, search, Home sections, feed refresh, artwork cache |
| Emby websocket | Runs the Emby websocket and obeys remote play, stop, and pause commands from other Emby clients (`mbv-daemon` ws) | Nothing |
| Session and Cast targets | Nothing | Direct remote control of Emby Sessions and cast receivers: discovery, dispatch, cast heartbeat (`mbv_client_core::dispatch::cast*`) |
| Playlists | Nothing | Save-on-consume write-back to the Emby playlist (`consume_quit.rs`) |
| Ctrl protocol | Listens, admits Clients, role-gates commands, broadcasts queue and playback events | Attaches with the Hello handshake. Receives and renders snapshots |
| Lifetime | Stay-alive policy. Outlives Clients. Coordinated shutdown with durable queue save on `RequestShutdown` | Sends `RequestShutdown`. Spawns the Owner program (`mbv-owner`), holds the single-instance flock, waits for socket ready, attaches |
| Owner actions | Runs the Tray's Pin and Unpin on the GUI window, and Open, on request | Nothing |
| Tray | Shows the desktop Tray (local Owner process only; mbvd has none) | Nothing |
| Pinned window | Sends the Pin, Unpin, and toggle requests to the window | Hosts pinwin's proxy in its own process and docks its own window ([ADR 0045](../adr/0045-the-gui-hosts-pinwin-in-its-own-process.md)) |
| Config | Keeps owner settings (`owner_settings.rs`) | Edits `config.toml` (Settings). Runs Reset UI State. Saves its launch location at exit |
| UI | Nothing | Everything on screen: panels, the keyboard router, search, toasts |

mbvd is a separate product surface. It is not part of this table.
