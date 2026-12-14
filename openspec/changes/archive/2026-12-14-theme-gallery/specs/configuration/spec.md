# Spec Delta

## ADDED Requirements

### Requirement: Theme setting
`config.toml` SHALL accept an optional `theme` string naming the active theme, defaulting to `rockettui`. A name that is not an available theme SHALL be reported as a problem and the app SHALL fall back to `rockettui` instead of refusing to start. The setting SHALL be saved with the same atomic, comment-preserving writer as the other settings.

#### Scenario: Valid name
- **WHEN** `config.toml` has `theme = "nord"` and `nord` exists
- **THEN** the app starts with the `nord` theme

#### Scenario: Unknown name
- **WHEN** `config.toml` has `theme = "nrod"`
- **THEN** a problem names the key and lists the available themes, and the app starts with `rockettui`

#### Scenario: Default
- **WHEN** `config.toml` has no `theme` key
- **THEN** the app starts with `rockettui`
