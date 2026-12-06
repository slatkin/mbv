# Tasks

Each commit runs `make docs-links` once task 2.2 has landed. Until then, units carry no docs
gate. No task changes Rust code, so `make checks` and `make test` are not part of any task.

## 1. Track openspec in git

- [x] 1.1 Confirm that `openspec/` is tracked as design D1 states (done on `main` by
  `988833f38`). Verify: in the worktree `openspec list --specs` lists 120 specs, `openspec list` lists
  the three changes, and `git status --short openspec` is empty.
- [x] 1.2 Delete `docs/.obsidian/` and commit. Verify: `git ls-files docs/.obsidian` prints
  nothing.

## 2. Link gate

- [x] 2.1 Add `lychee.toml` at the repo root with `offline = true` and
  `include_fragments = "anchor-only"` (design D5). Verify: `lychee --config lychee.toml --dump CONTEXT.md`
  runs without a config error (lychee 0.24.2).
- [x] 2.2 Add the `docs-links` Makefile target with the D5 inputs and a `(CI: Docs links)`
  comment, and add it to the `release` prerequisites after `editorconfig`. Fix every link that
  the first run reports broken, in the same commit. Verify: `make docs-links` exits 0.
- [x] 2.3 Add the `docs-links` job to `.github/workflows/build.yml` (design D5:
  `ubuntu-latest`, no container, `actions/checkout@v7`, `lycheeverse/lychee-action@v2.9.0`,
  `lycheeVersion: v0.24.2`, `fail: true`, `jobSummary: false`, `args` equal to the make target,
  and a comment naming `make docs-links` as its twin). Verify: the `args` string and the make
  recipe list the same inputs and flags; `actionlint .github/workflows/build.yml` passes when
  actionlint is on PATH.

## 3. CONTEXT.md term headings

- [x] 3.1 Convert every `Term:` line in `CONTEXT.md` to a `### Term` heading under its `##`
  section; keep definitions and `_Avoid_:` lines unchanged; give a parenthesised qualifier to any
  term whose slug collides with a section or another term, and list each one in the commit
  message (design D3). Verify: `rg -c '^[A-Z][^:]{1,60}:$' CONTEXT.md` prints nothing, the count of
  `^### ` lines equals the former term count (207), and `make docs-links` exits 0.
- [x] 3.2 Change every existing link into `CONTEXT.md` that targets a term by text or line to the
  term's slug. Verify: `make docs-links` exits 0.

## 4. Doc references become links

- [x] 4.1 In `docs/adr/`, turn each plain-text reference to an ADR, spec, invariant,
  architecture page, recipe, or `CONTEXT.md` term into a relative link (design D2). Replace each
  `openspec/changes/archive/...` citation in ADRs 0017, 0022, 0026, 0028, 0032, 0033, and 0034
  with a link to the spec or ADR that holds the truth, or delete it when nothing holds it.
  Verify: `rg -n 'openspec/changes' docs/adr -g '!README.md'` prints nothing and
  `make docs-links` exits 0.
- [x] 4.2 Do the same in `docs/invariants/`. Verify: `rg -n 'ADR 0\d{3}' docs/invariants`
  matches only text inside link labels, and `make docs-links` exits 0.
- [x] 4.3 Do the same in `docs/architecture/`, `docs/recipes.md`, and `CONTEXT.md` (including the
  archive citations at `CONTEXT.md:118` and `docs/architecture/gui-client.md:770`), and in the
  `interactive-component-framework` spec's ADR 0022 mention. Verify: `rg -n 'openspec/changes'
  CONTEXT.md docs/architecture docs/recipes.md openspec/specs` prints nothing, and
  `make docs-links` exits 0.

## 5. Spec `## Related` sections

Each task adds the section to the specs it names, per design D4 (order ADRs, terms, specs,
invariants; one link per bullet; `- None.` when nothing applies). Verify each with
`openspec validate --specs` passing, `openspec validate --specs --strict` reporting no spec
that passes on `main` as failed (on `main`, 78 of 115 specs already fail strict on long
requirement text and list-form scenarios, which this change must not edit), `rg --files-without-match '^## Related' <the
batch's spec dirs>` printing nothing, and `make docs-links` exiting 0.

- [x] 5.1 Specs `audiobookshelf-*`, `feed-*`, `feeds-*`, `idle-feed-rotation`, and
  `twitch-url-playback`.
- [x] 5.2 Specs `cast-*`, `daemon-*`, `local-daemon-*`, `local-owner-mpris`, `mbvd-*`,
  `owner-*`, `packaged-daemon-service-runtime`, `player-target-locality`, `remote-queue-disconnect`,
  and `headless-playback-memory-footprint`.
- [x] 5.3 Specs `queue-*`, `named-queues`, `unified-playback-queue`, `playback-*`,
  `canonical-media-lists`, `non-audio-fall-through`, `enqueue-feedback`, and `playlist-management`.
- [x] 5.4 Specs `gui-*`, `ui-design-*`, `pill-selector-presentation`, `toast-notification-semantics`,
  `panel-mode`, `pin-swap`, `pinned-launch`, and `right-panel-arrangements`.
- [x] 5.5 Specs `library-*`, `music-library-hero`, `grouped-music-tree-browser`,
  `stable-music-library-grouping`, `tv-*`, `item-library-navigation`, `inline-library-search`,
  `global-search-sidebar`, `home-latest-sections`, `destination-latest-modes`,
  `dimmed-backdrop-images`, and `artist-keyboard-navigation`.
- [x] 5.6 Specs `emby-*`, `snapcast-*`, `service-*`, `sessions-sidebar`, and `ctrl-protocol*`.
- [x] 5.7 Every remaining spec (`application-logging`, `ast-grep-tripwires`,
  `client-interaction-core`, `clocked-audio-output`, `configurable-keybinds`, `context-menu`,
  `domain-error-types`, `interactive-component-framework`, `media-list-multi-select`,
  `mouse-input`, `mpv-*`, `pipe-playout-latency`, `semantic-input-arbitration`,
  `shared-list-components`, `system-audio-visualizer`, `tui-*`, `video-feed-playback-buffering`,
  and any spec the earlier batches missed). Verify also:
  `rg --files-without-match '^## Related' openspec/specs` prints nothing.

## 6. Schema, ingest step, and the main spec

- [x] 6.1 Add the "Docs wiki" section to `AGENTS.md` and replace the change-reference rule in
  `docs/adr/README.md` (design D8). Include the rebase fix for worktrees that hold an untracked
  `openspec/` copy. Verify: `make docs-links` exits 0 and `rg -n 'dated .archive/. directory'
  docs/adr/README.md` prints nothing.
- [x] 6.2 Add the ingest entries to `operations.archive.guidance` in `openspec/config.yaml`
  (design D7). Verify: `openspec list --json` still parses the root without error.

## 7. Portable model (outside the repo)

- [x] 7.1 Write `~/.agents/skills/agent-docs-wiki/SKILL.md` with the content and the new-repo
  setup checklist of design D9; the templates for `.gitignore` lines, `lychee.toml`, the make
  target, the CI job, the `AGENTS.md` section, and the archive guidance match the text landed in
  groups 1, 2, and 6. Verify: each template in the skill equals the mbv text except for the
  page-set variable and two mbv-only parts: the CI comment lines about the mbv-builder image,
  and AGENTS.md item 8 (the one-time rebase fix).
- [x] 7.2 Write `~/.agents/skills/agent-docs-wiki/lint.md`, the semantic lint role of design D6,
  with the at-archive and on-request scopes and the decision-item output form. Verify: the file
  names each D6 check.
- [x] 7.3 Change `~/.agents/skills/domain-modeling/CONTEXT-FORMAT.md` to the `### Term` heading
  format with its reason (design D9). Verify: the example block uses headings and no
  `**Term**:` line remains.

## 8. Integration check

- [x] 8.1 Run the semantic lint from task 7.2 over the whole wiki once. Fix the mechanical
  findings and record each decision item in the PR description. Verify: `make docs-links` exits
  0 after the fixes.

## Workflow follow-up

- Archive the change after the user approves the PR for merge, as the last commit before the
  merge. The archive itself is the first ingest step: it creates
  `openspec/specs/agent-docs-wiki/spec.md` and runs the guidance from task 6.2.
