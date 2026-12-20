---
status: accepted
---

# The Owner Holds the Output Worker

The PipeWire output worker and the *Output priority* rule run in the local Owner
process, behind a Local hook. They never run in a Client, and never in packaged
`mbvd`.

## Context

The output worker was started by the GUI Client. One window therefore chose
mbv's output device and wrote the routing of mbv's streams, and the choice ended
with that window.

The ranking must act with no window open. Stay-alive playback continues after
its Client closes, and an Emby remote-control app can start a run on a machine
with no window at all.

## Decision

- **The local Owner starts the worker.** `mbv-owner` starts the PipeWire output
  worker and the BlueZ watcher, and gives them to the daemon runtime as one
  `OutputDeviceHost` in `LocalOutputHooks`. The trait serves the output-device
  state, the manual choice, the ranking, and the Snapclient match. A worker
  that fails to start gives an absent host, and the Owner then reports PipeWire
  as unreachable.
- **One process writes the stream routing.** The worker's registry state holds
  the rank, the current choice, and the source of that choice, and it applies
  the rule at four events: a ranked device connects, the current device
  disconnects, the ranking changes, and the Owner starts. A rule result that
  equals the current device writes nothing.
- **A Client holds no worker.** The Client core keeps the *Speaker control*
  intents and the availability state, and it reads the newest output-device
  state that the local Owner sent. It starts no worker and depends on no
  `mbv-audio-output`.
- **Packaged `mbvd` cannot name the hook.** `mbvd` gets the Local hooks it can
  name, so it links neither `mbv-audio-output` nor `libpipewire`. It plays
  through clocked ALSA output and has no PipeWire streams. The exclusion is a
  property of the build, not a runtime check.

## Considered options

- **A worker in each Client beside the Owner's (rejected).** Two processes
  would write `target.object` on the same streams, so mbv's stream routing
  would have two writers.
- **Keep the worker in the GUI Client and switch there (rejected).** A switch
  would need an open window. Stay-alive playback, and a run that a
  remote-control app started, would never move to the ranked device.
- **Put the worker in `mbv-daemon` behind the same hook (rejected).** Then
  packaged `mbvd` links `mbv-audio-output`, and it carries a PipeWire worker
  that it cannot use.

## Consequences

- Switching works with no window open.
- The Owner process links `libpipewire`. A fault in the worker reaches the
  process that serves every Client and every run.
- A Client whose local Owner advertises no `output-devices` capability shows the
  device part of its *Speaker control* as unavailable.
- The manual choice and the ranking cross ctrl under the `output-devices`
  capability. The [local-audio-output](../../openspec/specs/local-audio-output/spec.md)
  and [ctrl-protocol](../../openspec/specs/ctrl-protocol/spec.md) specs hold the
  current behavior, and
  [ADR 0030](0030-owner-process-is-the-only-local-player-owner.md) keeps the
  Owner the only local Player owner. The
  [Output priority](../../CONTEXT.md#output-priority) term defines the ranking,
  and [ADR 0044](0044-the-owner-runs-from-its-own-program.md) keeps the Owner in
  its own program.
