# agent-docs-wiki Specification

## Purpose

The repo's current-truth docs form one linked wiki that agents read and maintain. This
capability owns which pages are wiki pages, how they link, the gate that keeps links resolvable,
the agent lint that finds semantic drift, and the ingest step at archive.

## Related

- [ADR 0031: UI Style Preferences Are Not Specs](../../../docs/adr/0031-ui-style-preferences-are-not-specs.md)

## Requirements

### Requirement: The wiki is a fixed set of current-truth pages

The wiki pages SHALL be `openspec/specs/`, `docs/adr/`, `CONTEXT.md`, `docs/invariants/`,
`docs/architecture/`, and `docs/recipes.md`. Change artifacts (active and archived),
`docs/plans/`, `docs/standards/`, and agent memory SHALL NOT be wiki pages. No wiki page SHALL
link to or cite a change artifact.

#### Scenario: A page cites an archived change

- **WHEN** a wiki page names an `openspec/changes/` path
- **THEN** the semantic lint reports it, and the fix replaces it with the spec or ADR that now
  holds the truth, or deletes it

### Requirement: Wiki pages are tracked in git

`openspec/specs/`, `openspec/config.yaml`, and each active change directory SHALL be tracked in
git. Tracked archived changes SHALL NOT be wiki pages.

#### Scenario: A worktree holds the specs

- **WHEN** an agent creates a worktree from `main`
- **THEN** the worktree contains `openspec/specs/` and every active change directory

#### Scenario: A change is archived

- **WHEN** `openspec archive` moves a change directory into `openspec/changes/archive/`
- **THEN** git records the move, and the link gate does not read the archived files

### Requirement: Wiki links are relative markdown links with GFM anchors

A link between wiki pages SHALL be a relative markdown link. A link to a heading SHALL use the
GFM heading slug as its fragment. Wiki pages SHALL NOT use `[[wikilinks]]`. No wiki page SHALL
store a list of the pages that link to it.

#### Scenario: A spec links a glossary term

- **WHEN** a spec links the term "Service replacement"
- **THEN** the link is `../../../CONTEXT.md#service-replacement`

### Requirement: Each glossary term is a heading

`CONTEXT.md` SHALL stay one file. Each term SHALL be a heading of its own, so that its GFM slug
is a link target. Each term's slug SHALL be unique in the file.

#### Scenario: A new term is added

- **WHEN** an agent adds a term to `CONTEXT.md`
- **THEN** the term is a heading under its section, and a link to its slug resolves

### Requirement: Each spec names what it rests on

Each spec SHALL have one `## Related` section between `## Purpose` and `## Requirements`. The
section SHALL list links to the ADRs, `CONTEXT.md` terms, specs, and invariants that the spec
rests on. Requirement and scenario text SHALL contain no wiki links.

#### Scenario: A spec uses a glossary term

- **WHEN** a requirement of a spec uses a `CONTEXT.md` term
- **THEN** the spec's `## Related` section links that term

#### Scenario: The section survives a sync

- **WHEN** `openspec archive` syncs a delta into a spec that has a `## Related` section
- **THEN** the section is unchanged and `openspec validate --strict` passes

### Requirement: The link gate holds every link resolvable

`make docs-links` SHALL check every relative link and every fragment in the wiki pages and in
`AGENTS.md`, offline. A link whose target file is missing, or whose fragment matches no heading
slug, SHALL fail it. The build workflow SHALL run the same check on every pull request.

#### Scenario: A heading is renamed

- **WHEN** a `CONTEXT.md` term heading is renamed and a spec still links the old slug
- **THEN** `make docs-links` fails and names the spec and the broken fragment

#### Scenario: External links are not fetched

- **WHEN** a wiki page links an `https://` URL
- **THEN** the gate does not fetch it and does not fail on it

### Requirement: The semantic lint reports drift as decision items

An agent lint role SHALL check wiki pages for contradictions between pages, claims that a newer
ADR or spec supersedes, pages that no other page links, `CONTEXT.md` terms that a spec uses but
does not link, and code comments that cite a spec requirement title that no longer exists. It
SHALL fix mechanical findings and report each other finding as a decision item. It SHALL NOT be
a gate.

#### Scenario: A test cites a deleted requirement

- **WHEN** a test doc comment cites a requirement title that no spec holds
- **THEN** the lint reports the comment and the missing title

### Requirement: Archive is the ingest step

After an archive syncs deltas into specs, the archiving agent SHALL update the `## Related`
section of each changed or created spec, run `make docs-links`, and run the semantic lint on the
changed specs and the pages they link.

#### Scenario: An archive creates a spec

- **WHEN** an archive creates a new spec
- **THEN** the new spec has a `## Related` section and `make docs-links` passes
