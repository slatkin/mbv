## ADDED Requirements

### Requirement: The Owner program hosts the Owner process

mbv SHALL ship a program named `mbv-owner` that hosts the per-user Owner process. The Owner process SHALL run only from `mbv-owner`. The `mbv` program SHALL NOT host the Owner process. `mbv-owner` SHALL contain no Client: its dependency graph SHALL contain no terminal UI library and no GUI toolkit. The packaged `mbvd` daemon SHALL stay a separate program.

#### Scenario: The Owner program carries no Client

- **WHEN** the `mbv-owner` program is built
- **THEN** its dependency graph contains no terminal UI library and no GUI toolkit

#### Scenario: The GUI program does not host the Owner

- **WHEN** the `mbv` program is started
- **THEN** it never runs as the Owner process

### Requirement: A Client starts the Owner program beside it

A local Client that finds no Owner process SHALL start `mbv-owner` from the directory of its own program when `mbv-owner` is there, and else SHALL start the `mbv-owner` name on `PATH`. The started Owner process SHALL detach from the Client's terminal and session.

#### Scenario: The GUI Client starts the Owner

- **WHEN** the user starts `mbv` and no Owner process is running
- **THEN** the GUI Client starts `mbv-owner` from the directory of the `mbv` program and attaches to it

#### Scenario: A second Client shares the Owner

- **GIVEN** Stay-alive is enabled and a GUI Client started the Owner process
- **WHEN** the user starts another Client
- **THEN** that Client attaches to the running Owner process and starts no second Owner

### Requirement: Release artifacts install the Owner program beside the Client

Every release artifact (the tarball, the `.deb`, and the Arch packages) SHALL install `mbv-owner` in the same directory as `mbv`. The programs SHALL come from one build.

#### Scenario: A package installs the programs

- **WHEN** the tarball, the `.deb`, or an Arch package is installed
- **THEN** `mbv` and `mbv-owner` are installed in the same directory

## REMOVED Requirements

### Requirement: The Owner process runs from its own program
**Reason**: It names the `mbv-tui` program and a TUI scenario. *The Owner program hosts the Owner process* replaces it.
**Migration**: *The Owner program hosts the Owner process*.

### Requirement: Clients start the Owner program beside them
**Reason**: It names the TUI Client. *A Client starts the Owner program beside it* replaces it.
**Migration**: *A Client starts the Owner program beside it*.

### Requirement: Every release artifact installs the Owner program
**Reason**: It lists `mbv-tui` among the installed programs. *Release artifacts install the Owner program beside the Client* replaces it.
**Migration**: *Release artifacts install the Owner program beside the Client*.
