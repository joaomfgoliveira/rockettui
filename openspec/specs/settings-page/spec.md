# settings-page Specification

## Purpose

Lets the user see and change the scalar settings of `config.toml` from inside the app, with the same validation as startup, so common settings can be tried without editing the file or restarting.

## Requirements

### Requirement: Opening and closing the settings page
The app SHALL open a settings overlay with the `:settings` command and close it with `Esc`. While it is open, the keys of the other modes SHALL NOT act on the room underneath. The command SHALL be listed in help.

#### Scenario: Open
- **WHEN** the user runs `:settings`
- **THEN** the settings overlay is shown

#### Scenario: Close
- **WHEN** the overlay is open and the user presses `Esc` with no edit in progress
- **THEN** the overlay closes and the previous view is unchanged

### Requirement: Settings listed
The page SHALL list the scalar settings of `config.toml` (booleans, enums, bounded numbers and strings), each with its name, current value, and the default or allowed range. A setting that is not written in the file SHALL show its default. The keymap, theme, and the `[open]`, `[notifications]` and `[emoji_aliases]` tables SHALL NOT be listed.

#### Scenario: Unset setting
- **WHEN** `config.toml` has no `sidebar_width`
- **THEN** the page shows `sidebar_width` with its default value

#### Scenario: Range shown
- **WHEN** the cursor is on `sidebar_width`
- **THEN** the allowed range 10-60 is visible

### Requirement: Navigating and changing values
`j`/`k` SHALL move between settings. `Space` or `l` SHALL toggle a boolean or cycle an enum to its next value, and `h` SHALL cycle to the previous one. `Enter` on a number or string SHALL start an inline edit, `Enter` SHALL confirm it and `Esc` SHALL cancel it without a change.

#### Scenario: Toggle
- **WHEN** the cursor is on `inline_images` (true) and the user presses `Space`
- **THEN** the value shows false and is saved

#### Scenario: Cycle enum
- **WHEN** the cursor is on `message_layout` and the user presses `l`
- **THEN** the next layout is chosen and saved

#### Scenario: Cancel edit
- **WHEN** the user is editing `history_size` and presses `Esc`
- **THEN** the value is unchanged and nothing is written

### Requirement: Invalid values are rejected
A value that startup validation would reject SHALL NOT be saved. The page SHALL show the reason and the allowed range next to the setting and keep the previous value.

#### Scenario: Out of range
- **WHEN** the user enters `5` for `sidebar_width`
- **THEN** the page shows that the value must be 10-60, and the file and the running value are unchanged

#### Scenario: Not a number
- **WHEN** the user enters `abc` for `history_size`
- **THEN** the page reports that a number is expected and keeps the old value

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

### Requirement: Token never shown
The settings page SHALL NOT display, log, or include in an error message the token or any other credential, even when `config.toml` holds one.

#### Scenario: File with token
- **WHEN** `config.toml` contains a `token` and the user opens the page
- **THEN** no row, message or log line shows its value
