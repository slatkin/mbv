---
status: accepted
---

# Packaged mbvd Takes Service Credentials From Its Queue

> **Amended (2026-12-09, Emby):** Packaged `mbvd` loads its Emby setup and its secret from its own storage again, and `mbvd --connect emby` writes them as the `mbvd` user. A queue edit carries no Emby credential, and the Emby runtime follows the stored setup, not the queue. Audiobookshelf and Subsonic keep Queue credentials. See [ADR 0049](0049-packaged-mbvd-keeps-its-own-emby-setup.md).

Packaged `mbvd` plays a Service item with the credential that the attached
Client sends with its queue. The Client holds the Service setup. `mbvd` holds
one credential for each Service kind in memory, for its own queue only, and
writes it to no file. This amends
[ADR 0019](0019-player-owners-resolve-service-playback.md) for packaged
`mbvd`. Its rule that a Player owner holds the Service credential in its own
process stands, and its rule that the owner loads the Service setup from its
storage now describes the Local Owner alone.

## Context

The Owner process runs on the user's machine beside the user's configuration,
so it can load the Service setup and the secret file that the user saved. That
is the path [ADR 0019](0019-player-owners-resolve-service-playback.md)
describes. Packaged `mbvd` runs as a system service on a server host with its
own configuration. It used to hold a Service setup that an administrator
installed there. A GUI signed in to Emby, Audiobookshelf, or Subsonic still
could not play that Service on an `mbvd` without such a setup: Owner admission
dropped every Service item, and the Client saw only a general rejection.

The Client already holds the value each request needs. Emby accepts an access
token, Audiobookshelf an API key, and Subsonic a token and salt pair derived
from the password. `mbvd` needs no password and no setup of its own: it needs
the value for as long as its queue holds items of that kind.

The ctrl link is plain text, and it carries no certificate. That is the second
fact this record weighs.

## Decision

- **A queue edit carries the credential.** Two ctrl commands gain the field:
  `CtrlCmd::UnifiedQueueReplace` and `CtrlCmd::UnifiedQueueAppend`. It holds
  one `QueueCredential` for each Service kind that the added items need. An
  additive capability, `queue-credentials`, marks the Owner that accepts them.
  Only packaged `mbvd` advertises it, and a Client attaches credentials only
  to an Owner that advertised it. The credential therefore rides on the edit
  that needs it, and no second message can fail on its own.
- **Memory only, for the queue only.** The `QueueCredentials` store in
  `mbv-daemon` holds at most one credential for each Service kind, bound to the
  single queue of the packaged owner. A value never enters queue state, a
  queue broadcast, the hello, a persisted state value, a log line, a rejection
  reason, or error text
  ([invariant 39](../invariants/39-queue-credentials-stay-in-packaged-memory.md)).
  A restart clears the queue and every credential with it. When the last slot
  of a kind leaves the queue by removal, clear, or consumption, that kind's
  credential goes too.
- **A replacement installs its own set.** A queue replacement installs the
  credentials it carries and drops every credential the earlier queue held,
  also for kinds that the new items do not use.
- **The same account refreshes the secret. A different account is rejected.**
  An add compares identity: the normalized server URL, and the user id for
  Emby, the user name for Subsonic, or the API key itself for Audiobookshelf,
  which has no user field. A match replaces the held secret and advances the
  generation, so late work from the earlier secret cannot touch the new
  runtime. A difference rejects the whole edit with a reason that names the
  kind, the server, and the account the queue holds. The reason holds no
  secret. A rotated Audiobookshelf key counts as a different account until a
  replacement installs it.
- **A Service item without a credential is refused.** Admission on packaged
  `mbvd` reads the credential set in place of loaded setup. An item whose kind
  has no credential, neither held by the queue nor carried by the edit,
  rejects the whole edit with a reason that names that kind. The owner drops no
  item silently.
- **A runtime lives while its credential lives.** The Emby API client, the
  Emby WebSocket, and the Audiobookshelf and Subsonic player contexts exist
  only while the queue holds that kind's credential. `mbvd` is an Emby device
  only while its queue holds an Emby credential. A Service that rejects the
  held credential during playback or reporting reports that the credential is
  no longer valid, keeps every slot, and drops that runtime. The next queue
  edit from a signed-in Client brings a valid credential.
- **`mbvd` sends its own Emby device identity.** The token comes from the GUI.
  The device id and the device name stay `mbvd`'s own, so Emby shows `mbvd` as
  a session apart from the GUI that sent the token. The trade-off is the name
  in Emby's Devices page: it shows `mbvd`'s device name after `mbvd` calls and
  the GUI's name after the GUI calls. That administrator list is the only
  place that changes; playback and sessions are not affected. Sending the
  GUI's device name instead would show two sessions with one name.
- **The trusted LAN is the boundary until TLS.** The ctrl link stays plain
  text, so a Queue credential crosses the LAN in clear text. The trusted LAN is
  the boundary that this decision accepts, and any wider ctrl reach widens the
  leak. TLS on ctrl TCP, with a self-generated certificate that the GUI pins on
  first use, is a separate later decision. The Client also sends no password:
  Emby sends its access token, Audiobookshelf its API key, and Subsonic one
  token and salt pair that the Client derives once for the edit.
- **Each role keeps one credential source.** The Local Owner loads its own
  Service setup and secret files, as
  [ADR 0019](0019-player-owners-resolve-service-playback.md) says, and it takes
  no Queue credential: it rejects a queue edit that carries one. Packaged
  `mbvd` reads no Service setup and no secret file, refuses
  `ApplyServiceSetup` for every kind, and has no Service administration
  option. An old secret file on the `mbvd` host is ignored and stays in place.

## Considered options

- **Send the credentials in the hello (rejected).** They would then belong to
  the connection and not to the queue, so a second Client could not bring its
  own, and a restart could not tell which credential the queue needs.
- **A separate command that sets the credentials (rejected).** It creates a
  two-step failure between the credential and the edit that needs it, and the
  edit would race the credential.
- **Keep a Service setup on `mbvd` and let the Client update it (rejected).**
  It restores the administrator step that blocks a user who has no shell on
  the server host, and it writes the Client's secret to that host's disk.
- **Send the GUI's Emby device name with the GUI's token (rejected).** Emby
  would show two sessions with one name, and the owner could not tell its own
  session from the GUI's.
- **Add TLS in the same decision (deferred).** A certificate, a pin, and their
  failure modes are a decision of their own with its own test surface. The
  trusted LAN holds until then.

## Consequences

- The GUI and packaged `mbvd` ship together. A new GUI with an older `mbvd`
  sends no credentials, because the owner advertises no capability, and the
  older `mbvd` keeps its stored setup. An older GUI with a new `mbvd` sends no
  credentials either, and the rejection names the kind.
- The clear-text link is the leak window of this decision. Invariant 39 lists
  the code that keeps a value in memory, and the places where it could still
  leave.
- A hand-off whose items include a kind the GUI has no setup for is refused as
  a whole, with a reason that names the kind. It never drops the item.
- A GUI sign-out revokes the token that `mbvd` plays with. The owner reports
  that kind's credential as no longer valid and keeps the slots, so a second
  sign-in repairs the queue with one edit.
- Related decisions:
  [ADR 0019](0019-player-owners-resolve-service-playback.md) keeps the Service
  playback lifecycle in the Player owner, and
  [ADR 0034](0034-each-player-owner-keeps-its-own-queue.md) keeps one queue for
  each Player owner. The
  [`ctrl-protocol`](../../openspec/specs/ctrl-protocol/spec.md) spec holds the
  capability and the credential field,
  [`packaged-daemon-service-runtime`](../../openspec/specs/packaged-daemon-service-runtime/spec.md)
  holds which runtimes the packaged owner runs, and
  [`unified-playback-queue`](../../openspec/specs/unified-playback-queue/spec.md)
  holds admission. The terms are
  [mbvd](../../CONTEXT.md#mbvd),
  [Service credential](../../CONTEXT.md#service-credential),
  [Queue credential](../../CONTEXT.md#queue-credential), and
  [Owner admission / Service eligibility](../../CONTEXT.md#owner-admission--service-eligibility).
