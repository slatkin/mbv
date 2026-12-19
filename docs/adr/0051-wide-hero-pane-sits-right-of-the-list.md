---
status: accepted
supersedes: 0027-wide-hero-mirrored-to-left.md
---

# Wide Hero Pane Sits Right Of The List

Supersedes [ADR 0027](0027-wide-hero-mirrored-to-left.md). The accepted history
of [ADR 0027](0027-wide-hero-mirrored-to-left.md) remains intact; this ADR
returns the pane order to the browser first.

## Decision

Within Wide hero the shared arrangement's two roles sit in the reading order:

- **browser** — the one-column Library browser and its browser-level pills, in
  the browser rail, at the left pane.
- **hero** — the selected-item hero or provider-owned detail workspace, in the
  Hero pane, at the right pane.

The Hero divider follows the pane it sizes: it sits at the pane's left edge, so
a drag to the left widens the Hero pane and a drag to the right narrows it
toward its 368 px floor. Sizing, the shared width breakpoint, the minimum-height
guard, the gap, the minimum pane widths, and padding carry over unchanged from
[ADR 0027](0027-wide-hero-mirrored-to-left.md). Only the pane order changes.

Pane focus remains browser focus versus structured-workspace focus,
independent of physical side. Enter and Esc transitions, key dispatch, typed
requests, and pointer targets do not change.

## Considered options

- **Keep the hero on the left ([ADR 0027](0027-wide-hero-mirrored-to-left.md),
  rejected).** The browser rail is the surface the user browses and acts on
  first, and the hero is its detail, so the rail paints first and the pane
  order reads as the browse flow does.

## Consequences

The Wide output differs from [ADR 0027](0027-wide-hero-mirrored-to-left.md) only
by pane order; Normal and width-wide-but-short output are unchanged. The pane
order this ADR decides is held by the
[gui-client](../../openspec/specs/gui-client/spec.md) and
[right-panel-arrangements](../../openspec/specs/right-panel-arrangements/spec.md)
specs.
