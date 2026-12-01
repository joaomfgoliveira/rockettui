# Spec Delta

## ADDED Requirements

### Requirement: Table styles
`theme.toml` SHALL offer the elements `[messages.table_header]`, for the header row of a table in a message, and `[messages.table_border]`, for the lines of its box, each with optional `fg`, `bg` and `modifiers`. Their built-in defaults SHALL make the header bold and the box lines visibly different from the body text.

#### Scenario: Themed header
- **WHEN** `theme.toml` sets `fg = "cyan"` on `messages.table_header`
- **THEN** the header row of a table is drawn in that color

#### Scenario: Themed border
- **WHEN** `theme.toml` sets `fg = "red"` on `messages.table_border`
- **THEN** the lines of a table's box, the line under the header included, are red

#### Scenario: Defaults
- **WHEN** no table element is set
- **THEN** the header row is bold and the box lines differ from the body
