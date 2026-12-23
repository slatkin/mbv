# owner-program Specification

## Purpose

Defines the separate program that hosts the per-user Owner process: how every local Client finds and starts it, and what it contains.

## Related

- [ADR 0044: The Owner Runs From Its Own Program](../../../docs/adr/0044-the-owner-runs-from-its-own-program.md)
- [Owner program](../../../CONTEXT.md#owner-program)
- [Owner process](../../../CONTEXT.md#owner-process)
- [Client](../../../CONTEXT.md#client)
- [GUI Client](../../../CONTEXT.md#gui-client)
- [mbvd](../../../CONTEXT.md#mbvd)
- [local-daemon-stay-alive](../local-daemon-stay-alive/spec.md)

## Requirements

### Requirement: The Owner process runs from its own program

mbv SHALL ship a program named `mbv-owner` that hosts the per-user Owner process. The Owner process SHALL run only from `mbv-owner`. The `mbv` program SHALL NOT host the Owner process. `mbv-owner` SHALL contain no Client: its dependency graph SHALL contain no terminal UI library and no GUI toolkit. The packaged `mbvd` daemon SHALL stay a separate program.

#### Scenario: The Owner program carries no Client

- **WHEN** the `mbv-owner` program is built
- **THEN** its dependency graph contains no terminal UI library and no GUI toolkit

#### Scenario: The GUI program does not host the Owner

- **WHEN** the `mbv` program is started with any argument
- **THEN** it never runs as the Owner process

### Requirement: Clients start the Owner program beside them

A local Client that finds no Owner process SHALL start `mbv-owner` from the directory of its own program when `mbv-owner` is there, and else SHALL start the `mbv-owner` name on `PATH`. The started Owner process SHALL detach from the Client's terminal and session.

#### Scenario: The GUI Client starts the Owner

- **WHEN** the user starts `mbv` and no Owner process is running
- **THEN** the GUI Client starts `mbv-owner` from the directory of the `mbv` program and attaches to it

#### Scenario: A later Client uses the running Owner

- **GIVEN** Stay-alive is enabled, a GUI Client started the Owner process, and that Client exited
- **WHEN** the user starts `mbv` again
- **THEN** the GUI Client attaches to that Owner process and starts no second Owner

### Requirement: Every release artifact installs the Owner program

Every release artifact (the tarball, the `.deb`, and the Arch packages) SHALL install `mbv-owner` in the same directory as `mbv`. Both programs SHALL come from one build.

#### Scenario: A package installs both programs

- **WHEN** the tarball, the `.deb`, or an Arch package is installed
- **THEN** `mbv` and `mbv-owner` are installed in the same directory
