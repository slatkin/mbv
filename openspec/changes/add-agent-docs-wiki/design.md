# Design

## Context

See `proposal.md` for the reason. The state this design starts from:

- `/openspec/` was in `.gitignore` from `60390f062` (2026-12-02), a GUI fix commit, until
  `988833f38` tracked all of `openspec/`. The main
  workspace holds 120 specs (1.7M), `config.yaml`, the active changes `add-subsonic-service`,
  `local-audio-output`, and this change, and the archive (17M, about 420 directories).
- Every spec has the same shape: `# <id> Specification`, `## Purpose`, `## Requirements`. One
  spec (`interactive-component-framework`) names an ADR in text. No spec links another page.
- `docs/`, `openspec/specs/`, and `CONTEXT.md` hold about 230 plain-text references to other
  docs ("ADR 0034", "`docs/invariants/…`") and 86 markdown links in 31 files. Nine places cite
  an archived change directory: `CONTEXT.md:118`, ADRs 0017, 0022, 0026, 0028 (two), 0032, 0033,
  0034, and `docs/architecture/gui-client.md:770`.
- `CONTEXT.md` has about 860 lines, 14 `##` sections, and about 203 terms. A term is a plain
  `Term:` line followed by its definition and an `_Avoid_:` line. No term is a heading.
- `docs/.obsidian/` (4 files) is tracked. Nothing uses it.
- `make` targets mirror CI steps one to one (`editorconfig`, `ast`), and `make release` lists
  them as prerequisites. CI jobs run in the frozen `mbv-builder` image, which performs no
  provisioning at run time. The image is built off GitHub because the Arch Linux Archive
  throttles GitHub runners. `main` has no branch protection.
- lychee is not installed on the development machine.

### Spike result

A scratch openspec root outside the repo (`~/.cache/mbv-wiki-spike`) held a copy of
`named-queues/spec.md` with a `## Related` section between `## Purpose` and `## Requirements`:

- `openspec validate named-queues --type spec --strict` passes.
- `openspec show --json` reads Purpose and the requirements and ignores the section.
- `openspec archive` of a change with a `MODIFIED` delta for that spec rewrote the requirement and
  kept the `## Related` section unchanged.

## Goals / Non-Goals

**Goals:**

- Every reference between wiki pages is a link that `make docs-links` proves resolvable.
- An agent that reads a spec finds the ADRs, terms, and invariants it rests on in one section.
- The model is portable: a new repo gets it from one skill, one `AGENTS.md` section, one
  openspec archive guidance entry, one `lychee.toml`, one make target, and one CI job.

**Non-Goals:**

- Human browsing. No Obsidian, no GitHub rendering work, no graph view.
- `index.md` and `log.md`. `openspec list --specs`, `docs/adr/README.md`, and qmd are the index;
  `git log` on the wiki paths is the log.
- Stored backlinks. `rg` for the target path is the reverse view.
- New page types for filed answers. A decision becomes an ADR, a must-not-break rule becomes an
  invariant, and a multi-site procedure becomes a recipe.
- qmd changes. The `mbv` collection keeps indexing the archive; nothing depends on it.
- Inline term links in requirement text.
- Links in code comments. Code citations of spec titles stay plain text; the semantic lint
  checks them.

## Decisions

### D1. Track all of `openspec/`

`main` commit `988833f38` removed `/openspec/` from `.gitignore` and tracked all of
`openspec/`: specs, `config.yaml`, the active changes, and `changes/archive/`. This change keeps
that state. The archive is tracked but is not wiki pages: no wiki page links it, and the link
gate does not read it.

*Alternative*: ignore `changes/archive/` again and untrack it. Rejected: the user tracked it on
purpose in `988833f38`, and the wiki rules do not depend on whether it is tracked.

*Alternative*: keep the archive in a separate openspec store repo. Rejected: one more repo to
keep for content that nothing reads.

### D2. Link form: relative markdown links, GFM slugs

A link is `[text](relative/path.md)` or `[text](relative/path.md#gfm-slug)`. The GFM slug is
the heading text in lower case, with spaces as hyphens and punctuation other than `-` and `_`
removed. lychee computes the same slug for markdown headings ("unique kebab case"), so the gate
checks it.

*Alternative*: `[[wikilinks]]`. Rejected: they name a note, not a path, so an agent must search
to resolve them, and lychee does not check them.

### D3. `CONTEXT.md`: one `###` heading per term

Each term line `Term:` becomes `### Term` under its existing `##` section. The definition and
`_Avoid_:` lines follow unchanged. The `# mbv` title and the 14 `##` sections stay. Where a term
slug equals a section slug or another term slug, the term heading takes a qualifier in
parentheses that makes it unique, and the backfill names each one in its commit message. TOML
such as `[[feeds]]` stays in code spans.

*Alternative*: 14 hub files, or one file per term. Rejected: both still need anchors (hubs) or
split a glossary that agents read in one pass (per term). The user chose one file.

### D4. Spec `## Related` section

The section sits between `## Purpose` and `## Requirements`, as one bullet list, one link per
bullet, in this order: ADRs, `CONTEXT.md` terms, specs, invariants. A bullet holds only the link;
the link text is the ADR number and title, the term, the spec id, or the invariant title. A spec
with no relation holds the section with the single bullet `- None.` so that the lint can tell
"checked, none" from "not yet done".

The term set is the `CONTEXT.md` terms that the spec's requirement text uses. The ADR set is the
ADRs whose decision the spec's behaviour carries out. Invariants are listed when the invariant
names the spec's behaviour.

*Alternative*: links in the Purpose paragraph. Rejected: the spike showed `## Related` validates
and survives archive, and a separate section keeps Purpose readable and the link set in one
place.

*Alternative*: inline links at the first use of each term. Rejected: 5 to 20 links per spec,
and requirement text that `rg` and test doc comments match against would change.

### D5. Link gate: lychee 0.24.2, `make docs-links`, separate CI job

- **Tool**: lychee 0.24.2, the latest stable release (`lychee-v0.24.2`, 2026-05-01). Locally
  from Arch `extra` (`lychee 0.24.2-2`). No crate dependency.
- **Config**: `lychee.toml` at the repo root sets `offline = true` and
  `include_fragments = "anchor-only"` (0.24 takes a mode, not a bool). With `offline`, lychee checks only local links; `https://` links
  are skipped, not fetched.
- **Inputs**: `AGENTS.md`, `CONTEXT.md`, `docs/recipes.md`, `docs/adr/*.md`,
  `docs/invariants/*.md`, `docs/architecture/*.md`, `openspec/specs/**/*.md`. Links from these
  pages to non-wiki files (source files, `docs/standards/`) are checked for existence too.
- **Make**: `make docs-links` runs `lychee --config lychee.toml` with those inputs. It is its own
  target, like `editorconfig` and `ast`, with a `(CI: Docs links)` comment. `make release`
  lists it as a prerequisite next to `editorconfig`. `make checks` stays clippy only, because
  `PKG=` scoping has no meaning for docs.
- **CI**: a new job `docs-links` in `build.yml`, `runs-on: ubuntu-latest`, no container. Steps:
  `actions/checkout@v7`, then `lycheeverse/lychee-action@v2.9.0` with
  `lycheeVersion: v0.24.2`, `fail: true`, `jobSummary: false`, and `args` equal to the make
  target's arguments. A comment names `make docs-links` as the twin to keep in sync. The job
  runs on every pull request; the `pull_request` trigger has no `paths-ignore`, so docs-only PRs
  run it.

*Alternative*: add lychee to the `mbv-builder` image. Rejected for now: a new image needs an
off-GitHub docker build, a shuttle upload, and a new tag, for a check that needs no Rust
toolchain. The no-provisioning rule exists for the Arch Archive throttle, and the action
downloads from GitHub releases, not from the Archive. The next scheduled image refresh may add
lychee and move the step into the `checks` job; that is not part of this change.

*Alternative*: a step inside the `checks` job with the action. Rejected: it would provision
inside the frozen image, against that image's stated rule.

### D6. Semantic lint: an agent role in the skill, not a gate

The lint is a role prompt in the `agent-docs-wiki` skill (`lint.md`). It reads the pages in
scope and checks: contradictions between pages; claims a newer ADR or a spec supersedes; pages
with no inbound link (`rg` for the page path across wiki pages); `CONTEXT.md` terms that a
spec's requirement text uses but its `## Related` section does not link; `## Related` sections
that are missing; citations of `openspec/changes/` paths; code comments that cite
"spec `<id>`, Requirement: `<title>`" or a scenario title that no spec holds. It fixes
mechanical findings (a missing term link, a dead change citation with an obvious owning spec)
and reports every other finding as a one-line decision item.

Scope: at archive, the specs the sync changed or created and the pages they link. On request,
the whole wiki. It is not a gate, because two runs can give different answers.

### D7. Ingest step in `openspec/config.yaml`

`operations.archive.guidance` gains entries after "Always sync without asking the user.":
update the `## Related` section of each spec the sync changed or created, run
`make docs-links` and fix what it reports, then run the semantic lint from the
`agent-docs-wiki` skill on that scope and report its decision items. The `context` field's
stale tech stack ("Ratatui, TuiRealm") is not changed by this change.

### D8. Schema text

- `AGENTS.md` gets a "Docs wiki" section in the Notes for Agents: the wiki page set, the link
  form, the `## Related` rule, `make docs-links` before push when a wiki page changed, and
  "never cite a change artifact". The architecture table row for `openspec/changes/` stays (it
  is the in-progress work), and its "Dated plans / cross-session handoffs" row stays.
- `docs/adr/README.md` replaces the rule "Write every `openspec/changes/` reference with its
  dated `archive/` directory" with "Never cite an `openspec/changes/` path. Link the spec or the
  ADR that holds the truth." The README's own example paths go.

### D9. Portable model: `agent-docs-wiki` skill

`~/.agents/skills/agent-docs-wiki/` holds:

- `SKILL.md`: when to use it (set up the model in a repo, ingest at archive, run the lint),
  the page-set rule (current truth only, never change artifacts), the link form, the `CONTEXT.md`
  heading rule, the spec `## Related` rule, and a setup checklist for a new repo: the
  `.gitignore` lines, `lychee.toml`, the make target, the CI job, the `AGENTS.md` section, and the
  archive guidance entries. The checklist gives each file's text as a template with the repo's
  page set as the one variable.
- `lint.md`: the semantic lint role from D6.

`~/.agents/skills/domain-modeling/CONTEXT-FORMAT.md` changes its term format from `**Term**:` to
a `### Term` heading under a `##` group, and states the reason (a link can target a heading).

These files are outside the mbv repo. They are not under git here; the tasks that write them are
separate so that they can move to another change.

## Risks / Trade-offs

- [A worktree with an untracked `openspec/` copy fails to rebase onto the tracking commit,
  because git refuses to overwrite untracked files] → The `AGENTS.md` section and the PR
  description state the fix: move the worktree's `openspec/` aside, rebase, and copy back only
  the active change directory of that branch. `local-audio-output` is the one worktree that
  holds such a copy now.
- [The active change directories of `add-subsonic-service` and `local-audio-output` are
  committed as they are in the main workspace, which can differ from their branch's view] →
  Each branch owns its change directory from then on; the branch's next commit to it wins.
- [lychee's slug rules differ from GFM for an edge case, for example a heading with inline code
  or an emphasis marker] → Term headings carry plain text only; D3 removes emphasis from term
  names. A remaining mismatch fails the gate, and the fix is in the heading, not in a config
  exclusion.
- [The `## Related` backfill for 120 specs is judgement work and can be wrong] → The semantic
  lint checks the term set mechanically against requirement text; ADR and invariant sets are
  reviewed per batch.
- [The CI job and the make target can drift apart] → Both carry a comment that names the twin,
  the pattern the Makefile already uses for CI steps.
- [`feat/prune-stale-docs` edits `CONTEXT.md` and ADRs, shares no history with `main`, and has no
  PR] → This change does not wait for it. If that branch is ever revived, it rebases onto the
  heading form.

## Migration Plan

1. Commit the tracking change (D1) and delete `docs/.obsidian/`.
2. Add `lychee.toml`, the make target, and the CI job (D5). The gate is red on `main`'s current
   docs only where links already break; the commit fixes those before it lands, so each commit
   is green.
3. Convert `CONTEXT.md` (D3), then the plain-text references and the archive citations, then the
   spec `## Related` sections in batches. `make docs-links` is green after each commit.
4. Schema text, archive guidance, and the skill (D7, D8, D9).

Rollback: revert the commits. The `.gitignore` revert leaves the tracked files tracked until
`git rm -r --cached openspec`; nothing else depends on order.
