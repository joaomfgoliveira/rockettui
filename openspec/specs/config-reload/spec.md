# config-reload Specification

## Purpose

Lets the running app pick up edits to `config.toml`, `keymap.toml` and `theme.toml` without a restart, and keeps a bad edit from breaking a working session.

## Requirements

### Requirement: Reload command
The app SHALL provide `:config reload`, which re-reads `config.toml`, `keymap.toml` and `theme.toml` and applies them to the running app. It SHALL work whether or not `auto_reload` is on. `:reload` is unchanged and still reloads the open room's messages (see `message-history`). `:config` with no subcommand or an unknown one SHALL say that `reload` and `undo` exist.

#### Scenario: Unknown subcommand
- **WHEN** the user runs `:config frobnicate`
- **THEN** the status row names `reload` and `undo` and nothing changes

#### Scenario: Room reload is separate
- **WHEN** the user runs `:reload`
- **THEN** the open room's newest messages are fetched and no config file is read

#### Scenario: Manual reload applies an edit
- **WHEN** `theme.toml` is edited and saved and the user runs `:config reload`
- **THEN** the running app uses the new theme and the status row says the config was reloaded

### Requirement: Automatic reload on file change
With `auto_reload` on, the app SHALL reload when one of the three files changes on disk. It SHALL wait until changes have stopped for a short time and then read the file once, so an editor that writes in several steps or replaces the file causes one reload. A file that is created or deleted SHALL count as a change.

#### Scenario: Saving in an editor reloads once
- **GIVEN** `auto_reload` is on
- **WHEN** the user saves `keymap.toml` in an editor that writes through a temporary file and a rename
- **THEN** the app reloads once and uses the new keymap

#### Scenario: Auto reload off
- **GIVEN** `auto_reload = false`
- **WHEN** a config file changes on disk
- **THEN** nothing is reloaded until the user runs `:config reload`

### Requirement: Failed reload keeps the running config
A reload SHALL use the same validation as startup. If any file is invalid, the app SHALL keep the whole running config unchanged, SHALL NOT show the startup error screen or exit, and SHALL show the first problem (file, line when known, message) and the number of further problems in the status row.

#### Scenario: Syntax error in a file
- **WHEN** `config.toml` has a value out of range and is saved
- **THEN** the running settings, keymap and theme stay as they were and the status row names the file and the problem

#### Scenario: Keymap that would lock the user out
- **WHEN** a saved `keymap.toml` leaves no key to leave insert mode
- **THEN** the reload fails with the lockout error and the running keymap stays

### Requirement: What a successful reload replaces
A successful reload SHALL replace the settings, keymap, active theme and theme gallery of the running app with the ones read. It SHALL close any open picker or page, SHALL drop a pending key sequence or count, and SHALL keep the current room, drafts, scroll position and connection. A theme chosen with `:theme` and not saved SHALL be replaced by the theme the files name.

#### Scenario: Session survives a reload
- **GIVEN** a room is open with a draft in the input
- **WHEN** a reload succeeds
- **THEN** the room, its messages and the draft are unchanged

#### Scenario: Open page is closed
- **GIVEN** the settings page is open
- **WHEN** a reload succeeds
- **THEN** the page is closed and the room underneath is shown

#### Scenario: Unsaved picked theme
- **GIVEN** the user picked a theme with `:theme` that was not saved
- **WHEN** a reload succeeds
- **THEN** the theme named by the files is shown

### Requirement: Connection is not reloaded
A reload SHALL NOT read the connection variables, SHALL NOT change the server URL, user id or token, and SHALL NOT close or restart the realtime connection. Reload messages SHALL NOT contain the token.

#### Scenario: Connection untouched
- **WHEN** a reload succeeds or fails
- **THEN** the realtime connection stays up and no request is sent because of the reload

### Requirement: Undo the last reload
The app SHALL keep the config that was running before the last successful reload. `:config undo` SHALL restore it, with the same effect on open UI as a reload. Only one step is kept, and with nothing to undo the command SHALL say so. A failed reload SHALL NOT replace the kept config.

#### Scenario: Undo a bad keymap
- **GIVEN** a reload applied a keymap the user does not want
- **WHEN** the user runs `:config undo`
- **THEN** the previous keymap, settings and theme are active again

#### Scenario: Nothing to undo
- **GIVEN** no reload has succeeded since start
- **WHEN** the user runs `:config undo`
- **THEN** the status row says there is nothing to undo and nothing changes

### Requirement: The app's own writes do not reload
A change the app writes itself, from the settings page, the keymap page or the theme picker, SHALL NOT trigger an automatic reload.

#### Scenario: Setting saved from the page
- **GIVEN** `auto_reload` is on and the settings page is open
- **WHEN** the user changes a setting and it is saved to `config.toml`
- **THEN** no reload happens and the page stays open

#### Scenario: Edit after a self write
- **GIVEN** the app just wrote `config.toml`
- **WHEN** the user then edits the file in an editor
- **THEN** that edit is reloaded
