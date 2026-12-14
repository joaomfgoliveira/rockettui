# Spec Delta

## ADDED Requirements

### Requirement: Saving keymap rows to keymap.toml
The app SHALL write `keymap.toml` only on an explicit save from the keymap page, and SHALL change only the rows of the saved action, leaving other rows, tables, comments and key order as they were. Before replacing the file, the new text SHALL pass the same validation as startup; if it does not, the file SHALL stay as it was and the error SHALL be shown. A failed write SHALL leave the existing file intact. A created file SHALL have mode 600 and a replaced one the mode of the old file.

#### Scenario: Only the action's rows change
- **WHEN** the user rebinds `move_down` and `keymap.toml` has comments, a `[video]` table and `cmd:` rows
- **THEN** the file differs only in the rows of `move_down`

#### Scenario: Created
- **WHEN** `keymap.toml` does not exist and the user saves a binding
- **THEN** the file is created with mode 600 and holds only the rows of that change

#### Scenario: Validation fails
- **WHEN** the new text would not pass startup validation
- **THEN** `keymap.toml` is not modified and the error is shown

## MODIFIED Requirements

### Requirement: Saving settings to config.toml
The app SHALL write `config.toml` only on an explicit save from the settings page, and SHALL change only the saved key, leaving other keys, comments and key order as they were. Before replacing the file, the new text SHALL pass the same validation as startup; if it does not, the file SHALL stay as it was and the error SHALL be shown. A failed write SHALL leave the existing file intact.

#### Scenario: Comments kept
- **WHEN** the user changes one setting and `config.toml` has comments and other keys
- **THEN** the file differs only in that key's value

#### Scenario: Validation fails
- **WHEN** the new text would not pass startup validation
- **THEN** `config.toml` is not modified and the error is shown

#### Scenario: Nothing else writes
- **WHEN** the app runs without a save from the settings page or the keymap page
- **THEN** no config file is created, written or chmodded
