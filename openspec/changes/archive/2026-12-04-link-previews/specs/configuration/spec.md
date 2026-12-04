# Spec Delta

## ADDED Requirements

### Requirement: Link preview setting
`config.toml` SHALL support `link_preview` accepting `off`, `compact` (default) or `normal`, which chooses how the title and description the server attached to a link are shown under its message (see `link-preview`). Any other value or a value of the wrong type SHALL be a config error that names the key and lists the allowed values.

#### Scenario: Default
- **WHEN** `config.toml` has no `link_preview`
- **THEN** previews are drawn in compact mode

#### Scenario: Normal cards
- **WHEN** the user sets `link_preview = "normal"`
- **THEN** each preview is drawn as a card

#### Scenario: Off
- **WHEN** the user sets `link_preview = "off"`
- **THEN** no preview is drawn

#### Scenario: Invalid value
- **WHEN** the user sets `link_preview = "big"`
- **THEN** the error screen names `link_preview` and lists `off`, `compact` and `normal`
