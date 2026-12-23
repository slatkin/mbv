# ui-design-language Specification

## Purpose

Defines one shared source of truth for colour roles, so that a visual decision is made once and applies everywhere, and so a screen cannot invent its own answer to a question the design language already answers.

## Related

- [ADR 0028: Geometry-Scoped Surface Appearance Is A Named Identity](../../../docs/adr/0028-geometry-scoped-surface-identity.md)
- [ADR 0031: UI Style Preferences Are Not Specs](../../../docs/adr/0031-ui-style-preferences-are-not-specs.md)
- [Variant](../../../CONTEXT.md#variant)
- [gui-client](../gui-client/spec.md)
- [ui-design-system](../ui-design-system/spec.md)
- [7 A shared slot is a deliberate split; one concept takes one identity](../../../docs/invariants/07-colour-value-sharing-is-deliberate.md)

## Requirements

### Requirement: Colour roles have one definition

A colour that the window paints SHALL come from one named definition: a role or a surface row of the theme crate, or, for a canvas colour that has no theme slot, one named token of the window's stylesheet. A component SHALL NOT supply a literal colour value at the point of use. A change to a definition SHALL change every place that uses it.

#### Scenario: A role definition changes

- **WHEN** the definition of a colour role, surface row, or token changes
- **THEN** every screen that uses it renders the changed colour, with no edit per screen

### Requirement: Raw colour primitives are private

The theme crate SHALL keep its palette slots private and SHALL expose only semantic roles and surface rows. It SHALL depend on no render toolkit.

#### Scenario: A component needs a theme colour

- **WHEN** a component requires a theme colour
- **THEN** it names a role or a surface row and never a slot or a hex value

### Requirement: One surface table maps a surface to its fill

The theme SHALL expose one closed set of surface identities and one function that resolves a surface plus a focus boolean to its fill. The GUI Client has no Panel focus, so it SHALL read the resting fill.

#### Scenario: A surface row changes

- **WHEN** one surface's slot changes in the theme
- **THEN** every site that paints that surface renders the changed fill, and surfaces with their own rows do not change

### Requirement: One concept takes one colour identity

A concept painted on more than one screen SHALL use one role, surface row, or token everywhere it appears. A second identity SHALL NOT be created only so that its colour can be edited separately. A deliberate visual difference SHALL be a named variant that states the difference.

#### Scenario: Two lists paint the same selected row

- **WHEN** two lists paint the same selected-row fill
- **THEN** both name the same identity
