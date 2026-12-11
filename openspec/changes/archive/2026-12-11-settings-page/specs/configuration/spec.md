# Spec Delta

## ADDED Requirements

### Requirement: Saving settings to config.toml
The app SHALL write `config.toml` only on an explicit save from the settings page, and SHALL change only the saved key, leaving other keys, comments and key order as they were. Before replacing the file, the new text SHALL pass the same validation as startup; if it does not, the file SHALL stay as it was and the error SHALL be shown. A failed write SHALL leave the existing file intact.

#### Scenario: Comments kept
- **WHEN** the user changes one setting and `config.toml` has comments and other keys
- **THEN** the file differs only in that key's value

#### Scenario: Validation fails
- **WHEN** the new text would not pass startup validation
- **THEN** `config.toml` is not modified and the error is shown

#### Scenario: Nothing else writes
- **WHEN** the app runs without a save from the settings page
- **THEN** no config file is created, written or chmodded

### Requirement: File permissions on save
When the settings page creates `config.toml`, the file SHALL have mode 600. When it replaces an existing file, the new file SHALL have the mode of the old one. Saving SHALL NOT widen the permissions of a file that may hold the token.

#### Scenario: Created
- **WHEN** `config.toml` does not exist and the user saves a setting
- **THEN** the file is created with mode 600 and holds only the changed key

#### Scenario: Mode kept
- **WHEN** an existing `config.toml` has mode 600 and the user saves a setting
- **THEN** the file still has mode 600

### Requirement: Credentials untouched by saving
Saving SHALL carry any `token` or other credential in `config.toml` through unchanged and SHALL NOT log it or include it in an error, a debug print or the screen.

#### Scenario: Token preserved
- **WHEN** `config.toml` holds a token and the user saves another setting
- **THEN** the token line is byte-for-byte the same afterwards
