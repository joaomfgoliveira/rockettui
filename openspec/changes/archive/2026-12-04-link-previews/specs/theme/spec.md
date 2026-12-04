# Spec Delta

## ADDED Requirements

### Requirement: Link preview element
`theme.toml` SHALL offer the element `[messages.link_preview]` with optional `fg`, `bg` and `modifiers`, for the text of a link preview. Its built-in default SHALL be dim, so a preview reads as secondary to the message text. The title of a normal-mode card SHALL stay bold on top of it.

#### Scenario: Default
- **WHEN** `theme.toml` has no `[messages.link_preview]`
- **THEN** previews are drawn dim

#### Scenario: Custom color
- **WHEN** the user sets `[messages.link_preview]` with `fg = "cyan"`
- **THEN** preview text is drawn in cyan

#### Scenario: Invalid color
- **WHEN** `fg` is not a valid color
- **THEN** the error screen reports the element and the value
