# Spec Delta

## MODIFIED Requirements

### Requirement: Live or restart to apply
A change SHALL take effect at once when the running app reads that setting on use. A setting that is only read at startup SHALL be saved and marked "restart to apply" until the app is restarted.

#### Scenario: Live
- **WHEN** the user sets `sidebar_width = 40` on the page
- **THEN** the sidebar is 40 columns wide without a restart

#### Scenario: Preset applies at once
- **WHEN** the user changes `keymap_preset` to `vim-extras`
- **THEN** the value is saved, the keymap is rebuilt, and `Tab` cycles pane focus without a restart

#### Scenario: Restart needed
- **WHEN** the user changes a setting that the app reads only at startup
- **THEN** the value is saved and the row is marked "restart to apply"
