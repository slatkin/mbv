# Architecture decision records

An ADR records a decision and its rationale. It is not a status report. Specs in
`openspec/specs/` hold current behavior and are kept in sync. ADRs are not, so a
status sentence in an ADR becomes false and stays false.

## Amendments

An amendment records a change to the decision. Follow these rules:

- Do not state the state of `main`: no protocol version numbers, no "on `main`
  now", no "shipped" or "not yet implemented".
- Do not state PR, issue, or milestone status: no "open PR", "tracked in
  milestone", or "planned".
- Do not write file paths with line numbers (`file.rs:NNN`). To say where
  something lives, name the crate, type, or function. Use a bare path only when the
  location itself is the fact.
- Never cite an `openspec/changes/` path. A change is not a wiki page. Link the
  spec or the ADR that holds the truth.
- When the surrounding world changes, link the superseding ADR or the owning spec.
  For current truth, link that spec or name a code symbol. Do not restate it.
- Write each reference to another ADR, a spec, an invariant, or a `CONTEXT.md` term as
  a relative markdown link (`[ADR 0034](0034-each-player-owner-keeps-its-own-queue.md)`,
  `[named-queues](../../openspec/specs/named-queues/spec.md)`). `make docs-links`
  checks every link.

Keep superseded banners and dated historical statements as they are. They are
decision history.
