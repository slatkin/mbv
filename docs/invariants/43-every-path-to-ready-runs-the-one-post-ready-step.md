# Invariant 43 — Every path to Ready runs the one post-Ready step

**Scope:** the Service setups' transition to Ready: reaching Ready alone does not complete a
setup, because each Service has exactly one step that must run *after* Ready — the Subsonic Music
folder listing, the Audiobookshelf socket start, the Emby socket start. Landed by commit
`765cf710f`: a Subsonic setup save committed the validated client but never listed its Music
folders, so the new setup's Music library stayed empty until the next launch listed them.

## The invariant

Every code path that brings a Service to Ready SHALL run that Service's one post-Ready step, once,
issued under the committed generation. The startup completion path, and every commit path — first
setup, repair, replacement — all run the same step; no path reaches Ready and stops there.

## Why it matters

Ready means the credentials work and the server answers; it does not mean the Service is usable.
The one step after Ready is what turns a validated connection into a working Service: Subsonic's
Music library exists only once the folders are listed, and Audiobookshelf's and Emby's playback
paths work only once the socket is started. The step is easy to omit because the omission
compiles, saves cleanly, and reports success — `765cf710f` shipped exactly that way, and the
failure surfaced later as an empty Music library with no error anywhere in between.

No type enforces the set of paths. A new commit path, or a new Service whose post-Ready step is
forgotten on one path, produces a setup that looks complete and half-works until restart, when the
startup path happens to run the step and paper over the gap.

## How the code upholds it today

- Each Service's step is one method: Subsonic's `load_subsonic_music_folders`
  (`crates/mbv-client-core/src/app/dispatch/subsonic/service.rs`), Audiobookshelf's
  `start_audiobookshelf_after_ready`
  (`crates/mbv-client-core/src/app/dispatch/audiobookshelf/service.rs`), and Emby's
  `start_emby_after_ready`
  (`crates/mbv-client-core/src/app/dispatch/session/emby_service_completion.rs`).
- Each method is called from two kinds of sites: the startup completion path, and every commit
  path — first setup, repair, replacement. The commit paths issue the step under the committed
  generation, so its answer passes the completion gate and lands in state; nothing depends on a
  later launch to run it.
- The commit paths are pinned by tests: `a_committed_setup_starts_the_music_folder_listing` and
  `a_replacement_runs_the_same_music_folder_load`
  (`crates/mbv-client-core/src/app/tests/subsonic_setup.rs`),
  `a_first_setup_commit_starts_the_socket_under_the_committed_generation`
  (`crates/mbv-client-core/src/app/tests/audiobookshelf_runtime.rs`), and
  `a_first_setup_commit_runs_the_post_ready_step_once`
  (`crates/mbv-client-core/src/app/tests/services_settings_lifecycle.rs`).
- The Service setup lifecycle these steps belong to is specified in the
  [service-management](../../openspec/specs/service-management/spec.md) spec.

## Where it still fails

- Nothing forces the set of call sites. A future commit path that reaches Ready without calling
  the step compiles and passes the existing tests; only a manual run of that path shows it.
- The invariant is about *running* the step, not about what the step does when it fails. A
  Subsonic folder-list failure can still demote an already-Ready Service to Unavailable or
  Needs-auth; that failure handling is unchanged legacy behavior and is out of scope here.
- `765cf710f` fixed Subsonic only; Audiobookshelf and Emby reached the same shape later on this
  branch, so the two socket starts are younger than the Subsonic folder load and have had less
  time in the codebase.
