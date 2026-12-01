# Spec Delta

## MODIFIED Requirements

### Requirement: Where a block starts
A line of an ordinary message SHALL be a block line only when its first character starts one of the formats below, and a block SHALL end at the first line that does not continue it or at a blank line. Every other line is a paragraph of its own, as before. Formats are tried in this order: quote, fenced code, rule, table, heading, task, ordered list, unordered list. A format that does not match completely leaves the line as written.

#### Scenario: Plain lines
- **WHEN** a message has two lines of ordinary text
- **THEN** they are drawn as two paragraphs, exactly as before

#### Scenario: Syntax that is not at the line start
- **WHEN** a message says `see - this` or `a > b`
- **THEN** the text is drawn as written

#### Scenario: A blank line ends a list
- **WHEN** a message has two list lines, a blank line and then another list line
- **THEN** the last one starts a new list

#### Scenario: A table
- **WHEN** a message has a header row, a delimiter row and a row of pipes
- **THEN** they are a table, which `message-table-markdown` draws
