# Spec Delta

## ADDED Requirements

### Requirement: theme.toml is the rockettui theme
`theme.toml` SHALL keep its format and every existing rule, and SHALL define the theme named `rockettui`. It SHALL apply only while that theme is active. A `theme.toml` written before the gallery existed SHALL load unchanged.

#### Scenario: Existing file
- **WHEN** a `theme.toml` from before the gallery is loaded and no other theme is chosen
- **THEN** it loads without error and looks as it did before

### Requirement: Gallery names are vocabulary
Built-in theme names SHALL be treated as user-facing vocabulary because `config.toml` stores them. Renaming or removing one SHALL be a breaking change.

#### Scenario: Stored name
- **WHEN** `config.toml` has `theme = "nord"` from an earlier version
- **THEN** the same theme is selected after an upgrade
