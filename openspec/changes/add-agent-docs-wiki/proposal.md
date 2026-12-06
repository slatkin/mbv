# Proposal

## Why

Agents are the only readers of the mbv docs, and the docs do not link to one another. A spec does
not point to the ADR that explains it or to the `CONTEXT.md` term it uses, so each agent finds
those pages again with search on each task, and stale claims (for example ADR 0044's attach-gate
sentence, the snapcast spec citations in tests) stay until a human sees them. The specs are also
gitignored, so a worktree has none and no link to a spec can go through review.

This change applies the LLM-wiki pattern (Karpathy, `llm-wiki`) to the repo: the current-truth
docs become one linked set, a link checker keeps every link resolvable, an agent lint pass finds
semantic drift, and each archive is an ingest step that keeps the links current. The same model
is packaged so that a new repo starts with it.

## What Changes

- `openspec/` goes back into git. `openspec/specs/`, `openspec/config.yaml`, and active change
  directories are tracked. `openspec/changes/archive/` stays ignored: an archived change is a
  raw source, not a wiki page.
- The wiki pages are `openspec/specs/`, `docs/adr/`, `CONTEXT.md`, `docs/invariants/`,
  `docs/architecture/`, and `docs/recipes.md`. Change artifacts, `docs/plans/`,
  `docs/standards/`, and memory are not wiki pages.
- Links are relative markdown links. Anchors are GFM heading slugs. No page stores backlinks;
  an agent finds them with `rg` for the target path.
- `CONTEXT.md` stays one file. Each term becomes its own heading, so a link can target it.
- Each spec carries one `## Related` section that links the ADRs, `CONTEXT.md` terms, specs, and
  invariants it rests on. Requirement text stays plain.
- A link gate: `lychee --offline --include-fragments` over the wiki pages, as `make docs-links`
  and as a CI job. A broken link or anchor fails it.
- A semantic lint: an agent role that finds contradictions, stale claims, orphan pages, unlinked
  terms, and code citations of spec requirements that no longer resolve. It runs at archive,
  limited to the pages the sync touched, and on request. It reports decision items; it is not a
  gate.
- The ingest step: `openspec/config.yaml` archive guidance tells the archiving agent to add the
  `## Related` links, run the link gate, and run the scoped semantic lint after each sync.
- Backfill: plain-text doc references become links, the citations of archived changes are
  replaced by the spec or ADR that holds the truth, and every spec gets its `## Related` section.
- The ADR README rule on change references becomes "never cite a change".
- `docs/.obsidian/` is deleted. No `index.md` and no `log.md` are added.
- **Portable model**: a reusable `agent-docs-wiki` skill (rules, ingest step, lint role), and the
  `domain-modeling` skill's `CONTEXT-FORMAT.md` moves to one heading per term.

## Capabilities

### New Capabilities

- `agent-docs-wiki`: the set of wiki pages, the link and anchor conventions, the `## Related`
  section of a spec, the link gate, the semantic lint, and the ingest step at archive.

### Modified Capabilities

None.

## Impact

- **Repo files**: `.gitignore`, `openspec/` (tracked), `openspec/config.yaml`, all 120
  `openspec/specs/*/spec.md`, `CONTEXT.md`, `docs/adr/` (README and the ADRs with references),
  `docs/invariants/`, `docs/architecture/`, `docs/recipes.md`, `AGENTS.md`, `Makefile`,
  `.github/workflows/build.yml`, `lychee.toml` (new), `docs/.obsidian/` (deleted).
- **Outside the repo**: `~/.agents/skills/agent-docs-wiki/` (new skill),
  `~/.agents/skills/domain-modeling/CONTEXT-FORMAT.md`.
- **Tools**: lychee 0.24.2 (new local and CI dependency). No Rust code and no crate dependency
  changes.
- **Other branches**: worktrees that hold an untracked copy of `openspec/` must move it aside
  before they rebase onto the commit that tracks `openspec/`.
