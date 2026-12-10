# Spec Delta

## MODIFIED Requirements

### Requirement: Member libraries are the selector
Member libraries SHALL take the role of an aggregate destination's groups. In Music each SHALL be a collection row of the tree, with no dropdown. Elsewhere the Collection dropdown SHALL list them, with All or a set of checked libraries, and the list SHALL be the union of their content. The letter rail, the list sort and the TV content modes SHALL stay as in a single library and apply to the union. An aggregate destination SHALL NOT offer a second grouping level from the config.

#### Scenario: Dropdown lists libraries
- **WHEN** the Music list of a Music destination of three libraries paints
- **THEN** it shows one collection row for each of those three libraries, and no Collection dropdown and no All row

#### Scenario: A checked set narrows the list
- **WHEN** the user checks two of three member libraries in a non-Music aggregate destination
- **THEN** the list shows the union of those two libraries' content
