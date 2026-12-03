# Spec Delta

## ADDED Requirements

### Requirement: Room info action
The bindable action names SHALL include `toggle_room_info`. In Normal mode `gi` SHALL be bound to it by default, in every preset, as another continuation of the `g` prefix. It SHALL be rebindable and removable like any other action, and SHALL have a description in the help overlay.

#### Scenario: Defaults
- **WHEN** no override is set
- **THEN** `gi` toggles the room info banner in Normal mode and the other `g` bindings are unchanged

#### Scenario: Rebound
- **WHEN** the user binds `"I" = "toggle_room_info"` in `[normal]`
- **THEN** `I` toggles the banner and the help overlay lists `I` for it

#### Scenario: Unbound
- **WHEN** the user sets `"gi" = "none"`
- **THEN** `gi` does nothing and the help overlay does not list it
