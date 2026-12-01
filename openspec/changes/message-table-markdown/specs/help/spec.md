# Spec Delta

## ADDED Requirements

### Requirement: Table reference
The Markdown section of the help overlay SHALL also show a table: a header row, a delimiter row and a row as typed, beside how they are drawn in the real styles by the same layout as a message, boxed and with the alignment of the delimiter row. An example SHALL be given as many rows of the overlay as it takes, typed or drawn.

#### Scenario: Table example shown
- **WHEN** the user runs `:markdown`
- **THEN** the section lists a table of three typed rows beside its box: borders, a bold header, a line under it and the row

#### Scenario: Themed
- **WHEN** `theme.toml` sets `fg` on `messages.table_header` or `messages.table_border`
- **THEN** the header, or the box lines, of the table example use that color
