## REMOVED Requirements

### Requirement: The Tray offers one Pin swap action
**Reason**: Pin swap moves a session between the pinned panel and a terminal Client. Both are TUI Clients, and the TUI leaves this repository.
**Migration**: None in this repository. The parked TUI repository keeps the behavior at its pinned revision, and the GUI docks its own window (`gui-pin-window`).

### Requirement: `mbv-tui --swap-panel` runs the Pin swap
**Reason**: The `--swap-panel` flag, the `swap-panel` Owner action, and the Pin swap leave with the TUI.
**Migration**: None. The GUI window pins and unpins in place with no second process.

### Requirement: Pin replaces the newest unpinned Client
**Reason**: Pin starts `mbv-tui --pin`, a program this repository no longer ships.
**Migration**: None.

### Requirement: Unpin replaces the pinned Client with a terminal Client
**Reason**: Unpin starts a terminal that runs `mbv-tui`, a program this repository no longer ships. The `[panel] terminal` key leaves with it.
**Migration**: None.

### Requirement: The old Client leaves only after the new Client attaches
**Reason**: There is no Pin swap, so no Client replaces another.
**Migration**: None. The Open launch keeps its own attach rule (`owner-actions`, *Open runs one at a time and reports failure*).

### Requirement: A failed Pin swap leaves the old Client in place
**Reason**: There is no Pin swap.
**Migration**: The failure notification and the one-at-a-time rule continue for Open in `owner-actions`.

### Requirement: The Tray offers Open while no Client is attached
**Reason**: Open is not a Pin swap. This requirement lost its **Pin** neighbour, and its home moves to `owner-actions`.
**Migration**: `owner-actions`, *The Tray offers Open while no Client is attached*.

### Requirement: Open starts a GUI Client
**Reason**: Open is not a Pin swap. Its home moves to `owner-actions`.
**Migration**: `owner-actions`, *Open starts a GUI Client*.

### Requirement: Open shares the Pin swap launch rules
**Reason**: With no Pin swap, Open owns the one launch slot alone.
**Migration**: `owner-actions`, *Open runs one at a time and reports failure*.

### Requirement: Launches start the Owner's own build after its binary file changes
**Reason**: The Owner no longer holds a sibling `mbv-tui` program. It holds `mbv` only.
**Migration**: `owner-actions`, *Open starts the Owner's own build after its binary file changes*.
