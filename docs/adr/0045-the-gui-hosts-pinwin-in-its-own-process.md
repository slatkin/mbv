---
status: accepted
---

# The GUI Hosts Pinwin in Its Own Process

## Context

[ADR 0033](0033-pinwin-is-an-external-app-host.md) makes pinwin an external
program: mbv links no panel library, and a `--pin` launch runs `pinwin run`
with a terminal that hosts the mbv TUI. That shape fits the TUI, which draws
into a terminal the panel hosts. The GUI Client renders its own native window
([ADR 0039](0039-gui-client-renders-with-dioxus-native-on-blitz.md)); it has
no terminal for pinwin to host, and `pinwin run` can start only a program it
launches itself, so it cannot pin the already-running GUI window.

pinwin's `embed` library exists for this host shape: a program links it, and
pinwin's proxy turns the program's own toplevel into a layer-shell panel. The
GUI's live re-dock — a Pin or Unpin press that moves the running window
without a restart — needs exactly that.

## Decision

### D1. The GUI links pinwin's `embed` library and hosts its proxy in-process

The GUI links pinwin's `embed` library and runs pinwin's proxy on one thread
in the `mbv` process. The proxy docks the GUI's toplevel as the layer-shell
panel, and the embed control calls apply the panel width, edge, gutters,
reserve mode, and focus accent. The dependency is the pinwin git crate with
only its `embed` feature; no tray, no daemon socket, and no TOML or JSON code
comes with it.

This amends [ADR 0033](0033-pinwin-is-an-external-app-host.md) for the GUI Client only. [ADR 0033](0033-pinwin-is-an-external-app-host.md) stays the decision for
the TUI, which keeps the external `pinwin` program and its CLI requests.

## Considered options

- **The `pinwin` CLI, as the TUI runs it (rejected).** It needs one child
  process per request, so a live edge drag is not possible. It also needs
  `pinwin run` to start the app, so a pin of the already-running window is not
  possible.
- **A client of the pinwin daemon socket (rejected).** It keeps the process
  boundary and avoids the GPL, but the daemon can proxy only an app that it
  starts. The running GUI window cannot move behind it.
- **A winit fork with layer-shell, or a layer surface made with
  smithay-client-toolkit beside winit (rejected).** Blitz renders only into a
  winit window, and a fork of winit pins the whole window stack to mbv.

## Consequences

- The `mbv` binary that links `embed` is a GPL-3.0-or-later combined work.
  The user accepted this. The mbv source stays MIT, and the packages ship the
  GPL text beside the MPL text.
- pinwin's proxy runs on one thread in the `mbv` process. A proxy defect can
  end every Wayland GUI window, also for a user who never pins. A host that
  ends closes the connection, and the GUI exits as it does on a lost
  compositor; the Owner keeps playing.
- The TUI keeps the external `pinwin` program, its minimum version, and the
  `PINWIN_PANEL` claim of [ADR 0033](0033-pinwin-is-an-external-app-host.md). The GUI needs no `pinwin` program on PATH
  and claims no panel environment variables.
- Fix pinwin bugs upstream; mbv links no pinwin code beyond `embed`.
- Related decisions: [ADR 0033](0033-pinwin-is-an-external-app-host.md) stays
  the TUI's pin decision, and
  [ADR 0039](0039-gui-client-renders-with-dioxus-native-on-blitz.md) is why
  the GUI window is mbv's own toplevel.
