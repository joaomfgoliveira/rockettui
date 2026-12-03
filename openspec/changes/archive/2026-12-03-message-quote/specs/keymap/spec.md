# Spec Delta

## ADDED Requirements

### Requirement: Quote actions
The bindable action names SHALL include `quote_message` and `cancel_quote`. In Normal mode `gq` SHALL be bound to `quote_message` by default and in Insert mode `<C-q>` SHALL be bound to `cancel_quote`, in every preset, as another continuation of the `g` prefix for `gq`. Both SHALL be rebindable and removable like any other action, and both SHALL have a description in the help overlay.

#### Scenario: Defaults
- **WHEN** no override is set
- **THEN** `gq` quotes the message under the cursor in Normal mode and `<C-q>` drops the pending quote in Insert mode, and the other `g` bindings are unchanged

#### Scenario: Rebound
- **WHEN** the user binds `"Q" = "quote_message"` in `[normal]`
- **THEN** `Q` quotes the message under the cursor and the help overlay lists `Q` for it

#### Scenario: Unbound
- **WHEN** the user sets `"gq" = "none"`
- **THEN** `gq` does nothing and the help overlay does not list it
