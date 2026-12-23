---
status: accepted
---

# Migrate the Existing TUI Framework to TuiRealm

mbv's interactive TUI is already an implicit framework spread across `App`, the
run loop, `CONTEXT_STACK`, surface-specific input handlers, render adapters, and
`AppLayout`. We will replace that framework with TuiRealm rather than design a
second mbv-specific component framework on top of Ratatui.

Every independently interactive surface will become a TuiRealm `AppComponent`.
TuiRealm's `Application<ComponentId, Msg, UserEvent>` will own mounted component
instances, focus, subscriptions, event delivery, and component rendering. Flat
component IDs are registry addresses; mbv derives parent, visibility, render
order, and focus relationships from typed IDs and parent state.

> **Superseded for focus by [ADR 0035](0035-client-core-owns-focus-tuirealm-is-the-tui-adapter.md).** The Client core's
> `mbv_surfaces::FocusStack` is the focus authority; TuiRealm follows it.

An Interactive Component owns its private presentation state, event
interpretation, local updates, rendering, viewport, and render-derived hit
geometry. It emits a `Msg` only for work crossing its authority boundary. Runtime
completions enter through TuiRealm `UserEvent`s or minimal shell adapters.

The application Model remains the shell. It owns terminal lifecycle, Remote
Service and worker lifecycle, Player and canonical queue authority, protocols,
persistence, and external effects. Interactive Components do not receive `App`,
Service clients, credentials, `Config`, `PlayerProxy`, protocol objects, channels,
or shared integration locks.

The existing render system remains the visual substrate. Arrangements provide a
child's outer area; its TuiRealm `Component::view` implementation owns internal
placement and delegates painting to existing Render Components. Adopting TuiRealm
does not require replacing those painters with `tui-realm-stdlib` widgets.

Canonical media-list composition uses `WideMediaList` for fixed-row Wide one-column rails and Queue, and `InlineMediaBrowser` for Narrow selected-row replacement. Inline Search remains the separate `InlineSearchComponent`; all library browsers use the Library panel's Wide or Narrow skeleton. The primary child owner/painter map is Home → `HomeComponent`, generic Emby/Movies/homevideos → `BrowserComponent`, TV Series → `TvWorkspaceComponent` in Wide / `BrowserComponent` in Narrow, grouped Music → `MusicWorkspaceComponent`, Audiobookshelf Podcast → `AudiobookshelfPodcastComponent`, Audiobookshelf Books → `AudiobookshelfBookComponent`, Feeds → `FeedsComponent`, and Queue → `QueueComponent`.

> **Superseded for Inline Search by [ADR 0025](0025-destination-embedded-inline-search.md).** This historical migration
> record retains the accepted separate-component clause above; destination-
> embedded Inline Search is now the controlling architecture decision.

This decision does not add a parallel custom `Component` trait, registry,
dispatcher, focus framework, generic effect scheduler, Flux store architecture,
or separate UI crate. TuiRealm supplies the application framework; mbv adds only
domain-specific IDs, messages, user events, presentation models, and shell-effect
handling.

## Composition ownership

The root composes the frame from Panels: Tab, Library, Library playback, Queue,
Queue playback, Status bar, pane boundaries, and overlays. A destination or
Library content owner supplies only typed slot content to its parent Panel. The
Panel owns placement, fills, slot layout, and painted hit geometry. There is no
legacy base frame: no shell base frame paints or underpaints a Panel surface,
and the draw path does not call per-destination free painters.

This composition rule is the primary record for [ADR 0023](0023-one-central-keyboard-router.md) and [ADR 0024](0024-mouse-events-through-component-subscriptions.md); those
ADRs apply the same root/Panel boundary to keyboard and mouse delivery.

## Completion

Internal checkpoints and temporary adapters may organize the conversion, but a
mixed TuiRealm/legacy architecture is not a completed or mergeable endpoint. The
completion gate is satisfied only when every interactive-surface ledger row uses
TuiRealm, component-local state and handlers have left `App`, `CONTEXT_STACK` and
`AppLayout` are removed, and no parallel legacy interaction framework remains.

> **Superseded by decision D16**, now held by the
> `interactive-component-framework` spec of the TUI repository ([ADR 0046](0046-the-tui-client-lives-in-its-own-repository.md)).
> The completion bar is about *authority*, not deletion. `AppLayout` loses global
> interaction and hit-routing authority, but render-only load-bearing layout
> state may remain. The real bar: no component reads geometry it did not itself
> paint, and no keyboard or behaviour path branches on whether a rect was
> painted.

Existing input precedence, responsive behavior, images-disabled behavior, render
characterization, and process-boundary behavior remain regression contracts.
Search is not a proof of concept, and its existing correctness bugs are separate
from this framework migration.

### Residual debt

Known deviations from the authority bar, each with an owner:

- ~~**Residual B — paint-inference keyboard branching.**~~ Closed (2026-09-05,
  #643). Keyboard paths branched on the `is_wide_*_active()` predicates, which
  inferred layout from the last painted frame and so were wrong for one frame
  after a resize. A mount-area breakpoint predicate replaced them, and the
  predicates are deleted.
- **Residual C — page rows off global geometry.** Page-size rows are computed
  from global layout geometry in `App::lib_page_size`.

## Considered Options

- Continue extracting bespoke hierarchical components: rejected because it would
  create and maintain another application framework.
- Adopt Flux in addition to TuiRealm: rejected because TuiRealm already provides
  one-way `Event -> Msg -> Model` coordination, while another store and dispatcher
  could recreate global `App` state under new names.
- Keep the current framework and only reorganize files: rejected because ownership,
  event delivery, focus, effects, rendering, and geometry would remain bespoke and
  globally coupled.

## Consequences

The implementation design must map [ADR 0002](0002-centralized-input-handling.md) input precedence, simultaneous mouse
targets, shell/runtime completions, and component-owned geometry onto TuiRealm
without recreating replacement framework machinery. TuiRealm 4.1 matches mbv's
Ratatui 0.30 and Crossterm 0.29 dependencies but requires Rust 1.88; mbv must make
that toolchain requirement explicit before implementation.
