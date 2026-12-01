# Spec Delta

## ADDED Requirements

### Requirement: Open-link action
`open_link` SHALL be a bindable action, and `gx` SHALL be bound to it in Normal mode by default in every preset, as another continuation of the `g` prefix. It SHALL be rebindable and unbindable like every other action, with `none`, and it SHALL have a description in the help overlay.

#### Scenario: Default key
- **WHEN** no override is set
- **THEN** `gx` runs `open_link` in Normal mode in every preset, and the other `g` bindings are unchanged

#### Scenario: Rebound
- **WHEN** the user binds `"L" = "open_link"` in `[normal]`
- **THEN** `L` opens the link picker and the help overlay lists `L` for it

#### Scenario: Unbound
- **WHEN** the user sets `"gx" = "none"`
- **THEN** `gx` does nothing and the help overlay does not list it
