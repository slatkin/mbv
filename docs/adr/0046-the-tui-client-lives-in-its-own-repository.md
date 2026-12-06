---
status: accepted
---

# The TUI Client Lives in Its Own Repository

The TUI Client no longer lives in this repository. It is a parked artifact: it
must still build and run, but this repository no longer develops it. The four
TUI crates — `mbv-tui`, `mbv-components`, `mbv-render`, and
`mbv-tui-support` — moved to their own repository, `mbv-tui`, and this
repository is GUI-only. This amends
[ADR 0043](0043-clients-are-separate-crates-over-one-client-core.md), whose
considered options rejected a repository split while both Clients were
developed here: with the TUI parked, the one-workspace cost is gone for the
TUI alone. [ADR 0043](0043-clients-are-separate-crates-over-one-client-core.md)'s rules stand for the shared core and the leaf crates
that stay.

## Decision

- **The repository `mbv-tui` holds the four TUI crates with their history.**
  It was cut from this repository so the crates keep their commit history. It
  holds its own workspace lints, toolchain, formatting, and clippy
  configuration, a Makefile with `checks`, `format`, `test`, and `build`, and
  the moved TUI-only docs and specs (`docs/architecture/tui-frontend.md`,
  `interactive-tui-component-map.md`, `interactive-surface-ledger.md`, and
  the TUI-only spec files) as frozen reference. Publishing the repository to
  a host is the user's act, not part of this decision.
- **The TUI depends on this repository's crates by git revision.** Every
  crate of this repository that the TUI uses is a git dependency with `rev`
  set to one recorded `main` commit of this repository, a commit that still
  holds the four crates and the retired Pin swap code they build against.
  That commit stays on `main` for good, and every removal commit in this
  repository follows it.
- **The TUI bumps its pin when it chooses.** This repository develops the GUI
  and may change shared crates or the wire at any time. A TUI built against
  an older protocol cannot attach to a newer Owner; it updates its pin and
  pays the breaking-change cost then. The [`ctrl-protocol`](../../openspec/specs/ctrl-protocol/spec.md) spec holds the
  current protocol version.
- **This repository carries no TUI Client.** Its workspace holds none of the
  four crates, its release packages no TUI program, and its specs, guides,
  Makefile, and CI jobs name no TUI program. `mbv-client-core`,
  `mbv-surfaces`, `mbv-ui-model`, and `mbv-ui-msg` keep their TUI-shaped
  items until a later change reshapes them around the GUI.

## Considered options

- **Path dependencies on a checkout of this repository (rejected).** They tie
  the parked app to a moving checkout, which is the churn the park removes.
- **Keep the four crates in this workspace and stop developing them
  (rejected).** The crates would still carry the TuiRealm, ratatui,
  crossterm, ratatui-image, and tui-scrollbar dependency trees, gate every
  make target and CI job, and hold the retired Pin swap machinery for no GUI
  reader.
- **Park the TUI beside the GUI, outside `default-members` (rejected).** The
  default builds would skip it, but workspace-wide checks would still
  recompile it, its lints would still bind this workspace, and its retired
  Pin swap wire vocabulary would still need a protocol bump the GUI never
  reads.

## Consequences

- A GUI change cannot break a TUI build in this repository: there is no TUI
  target left here. The TUI repository's build breaks only when its pin
  changes, never when this repository's `main` moves.
- This repository's make targets and CI jobs name no TUI crate, and its
  release packages ship `mbv`, `mbv-owner`, and `mbvd` only.
- The recorded pin commit keeps the parked TUI buildable against the crates
  and wire vocabulary it was built against; a pin bump is a TUI-repository
  change and its cost alone.
- The moved TUI docs and specs live only in the TUI repository; the docs that
  stay name no removed crate.
- Related decisions:
  [ADR 0042](0042-the-client-core-names-no-client.md) keeps the core free of
  Client names, [ADR 0043](0043-clients-are-separate-crates-over-one-client-core.md)
  keeps the Clients separate crates over one core,
  [ADR 0044](0044-the-owner-runs-from-its-own-program.md) keeps the Owner out
  of every Client program, and
  [ADR 0045](0045-the-gui-hosts-pinwin-in-its-own-process.md) hosts pinwin
  for the GUI in its own process.
