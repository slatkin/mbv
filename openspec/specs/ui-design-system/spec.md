# ui-design-system Specification

## Purpose

Keeps the window's surfaces consistent: screens supply content, shared components own structure and painting, and the theme owns its palette.

## Related

- [ADR 0031: UI Style Preferences Are Not Specs](../../../docs/adr/0031-ui-style-preferences-are-not-specs.md)
- [ADR 0039: The GUI Client Renders With Dioxus Native on Blitz](../../../docs/adr/0039-gui-client-renders-with-dioxus-native-on-blitz.md)
- [Variant](../../../CONTEXT.md#variant)
- [gui-client](../gui-client/spec.md)
- [ui-design-language](../ui-design-language/spec.md)
- [30 Shared UI is never bent to fit a consumer](../../../docs/invariants/30-shared-ui-is-never-bent-to-fit-a-consumer.md)
- [38 Repeated GUI shapes have one mechanics owner](../../../docs/invariants/38-repeated-gui-shapes-have-one-mechanics-owner.md)

## Requirements

### Requirement: Screens supply content and shared components own the structure

A screen SHALL supply semantic content and the meaning of its acts. The shared component that presents the content SHALL own its structure, its look, and its input handlers. A screen SHALL NOT copy a shared component's structure or handlers.

#### Scenario: A screen adds content

- **WHEN** a screen needs different titles, metadata, rows, or images
- **THEN** it supplies them as content to the existing component
- **AND** it adds no second component with the same structure

### Requirement: Structural variation uses an approved vocabulary

A structural or visual difference between screens SHALL come from the content that a screen supplies, or from a named variant that the shared component defines. A screen SHALL NOT override a shared component's structure, colours, or handlers. A variant that exactly one screen selects by its own identity SHALL be removed, and that screen SHALL use the shared presentation.

#### Scenario: An existing component needs a difference

- **WHEN** a screen requires a difference in layout or decoration
- **THEN** the difference is content that every screen can supply, or a named variant of the shared component

### Requirement: Hero content is provider-neutral

A Hero SHALL render from one provider-neutral content model. The components that paint it SHALL NOT branch on which Service supplied the item. A Service adapter SHALL resolve its own artwork candidates and their order.

#### Scenario: Two Services render the same Hero

- **WHEN** an Emby item and an Audiobookshelf item are each shown in the Hero
- **THEN** the same components render both, and they contain no branch on the Service

### Requirement: The palette is one closed meaning-free colour vocabulary

The theme SHALL own one closed set of colour slots, each named by its tier or hue and never by a role. A theme value SHALL assign exactly one colour to every slot, and the built-in default theme SHALL be the only place in the theme crate that holds a palette literal. All visual meaning SHALL live in roles and surface rows. `docs/palette.json` SHALL be a reference that the theme crate's test run regenerates, not a source.

#### Scenario: A slot changes its value

- **WHEN** an existing slot's value changes
- **THEN** the change is one assignment in the theme, and no component holds a second copy

### Requirement: Theme colours resolve from the active theme

Roles and surfaces SHALL resolve to a colour from the active theme when the window builds its frame. Code that branches on a colour SHALL compare role or surface identities, never resolved colour values.

#### Scenario: Two identities share a slot

- **WHEN** a theme assigns the same slot to two surfaces
- **THEN** code that branches on the surface still tells them apart
