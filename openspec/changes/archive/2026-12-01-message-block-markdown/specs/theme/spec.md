# Spec Delta

## ADDED Requirements

### Requirement: Block markdown styles
`theme.toml` SHALL offer the elements `[messages.heading]`, `[messages.quote]`, `[messages.code_block]`, `[messages.rule]` and `[messages.list_marker]`, each with optional `fg`, `bg` and `modifiers`, for headings, the quote gutter, the lines of a fenced block, the horizontal rule and the bullet, number or checkbox of a list item. Their built-in defaults SHALL make each visibly different from the body text.

#### Scenario: Themed code block
- **WHEN** `theme.toml` sets `bg = "#222222"` on `messages.code_block`
- **THEN** the lines of a fenced block are drawn on that background

#### Scenario: Defaults
- **WHEN** no block element is set
- **THEN** a heading is bold, and a quote gutter, a rule, a list marker and a code block each differ from the body

### Requirement: Block markdown markers
`theme.toml` SHALL offer the marker strings `bullet` and `quote` in its marker table, for the bullet of an unordered list item and the gutter of a quote, defaulting to `•` and `│`. They SHALL follow the rules of the other markers: rejected when sanitizing would change them, and at most 4 columns wide.

#### Scenario: Another bullet
- **WHEN** `theme.toml` sets `bullet = "*"`
- **THEN** unordered items start with `*`

#### Scenario: Wide marker
- **WHEN** `quote` is wider than 4 columns
- **THEN** the config error screen reports it
