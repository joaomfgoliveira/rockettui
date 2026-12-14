# Spec Delta

## ADDED Requirements

### Requirement: Auto reload setting
`config.toml` SHALL support `auto_reload` (boolean, default `true`). With `auto_reload = false` the app SHALL NOT reload when a config file changes (see `config-reload`); `:config reload` still works. A value that is not a boolean SHALL be a config error. The setting SHALL take effect on the next reload and on the next file change, without a restart.

#### Scenario: Default
- **WHEN** `config.toml` does not set `auto_reload`
- **THEN** the app reloads when a config file changes

#### Scenario: Invalid value
- **WHEN** `config.toml` has `auto_reload = "yes"`
- **THEN** the config is invalid and the error names `auto_reload`
