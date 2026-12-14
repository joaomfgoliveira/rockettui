# theme-gallery Specification

## Purpose

Defines the set of named themes a user can choose from, where they come from, and how the chosen one becomes the active look, without ever modifying the user's own `theme.toml`.

## Requirements

### Requirement: Built-in themes
The app SHALL ship a set of ready-made themes inside the binary, each with a unique kebab-case name. They SHALL be available with no file on disk and SHALL NOT need the network.

#### Scenario: Fresh install
- **WHEN** no config directory exists
- **THEN** every built-in theme can be chosen by name

### Requirement: The rockettui theme
The theme named `rockettui` SHALL be the look described by the user's `theme.toml`, or the built-in default look when that file is absent. It SHALL be the default selection, so a user who chooses nothing sees exactly what they saw before this feature.

#### Scenario: Existing theme.toml
- **WHEN** `theme.toml` exists and `config.toml` has no `theme` key
- **THEN** the app is drawn with the styles from `theme.toml`

#### Scenario: No theme.toml
- **WHEN** `theme.toml` is absent and no theme is chosen
- **THEN** the app is drawn with the built-in default look

### Requirement: User theme files
Every `*.toml` file in the `themes/` directory of the config directory SHALL be offered as a theme named after the file without its extension. Its format SHALL be that of `theme.toml`, validated by the same rules. A file that cannot be read or whose name is not a valid kebab-case name SHALL be skipped and reported as a problem, without stopping the app.

#### Scenario: Personal theme file
- **WHEN** `themes/my-dark.toml` exists and is valid
- **THEN** a theme named `my-dark` is offered next to the built-in ones

#### Scenario: Broken file
- **WHEN** `themes/broken.toml` has an invalid color
- **THEN** `broken` is not offered, the problem names the file and key, and the other themes still work

### Requirement: Names are unique
A theme file whose name equals a built-in name or `rockettui` SHALL be skipped and reported as a problem. The app SHALL NOT let a file silently replace a built-in theme.

#### Scenario: Shadowing a built-in
- **WHEN** `themes/nord.toml` exists and `nord` is a built-in theme
- **THEN** the built-in `nord` is used and a problem reports the clash

### Requirement: Active theme replaces the base look
The active gallery theme SHALL supply the styles, markers, borders and author palette. Elements it does not set SHALL use the built-in defaults. The contents of `theme.toml` SHALL apply only when the active theme is `rockettui`.

#### Scenario: Another theme chosen
- **WHEN** the active theme is `nord` and `theme.toml` sets `status.error`
- **THEN** the status line error is drawn with the `nord` style, not the one from `theme.toml`

### Requirement: Theme files are never written
The app SHALL NOT create, modify or delete `theme.toml` or any file in `themes/`. Choosing a theme SHALL write only the `theme` key of `config.toml`.

#### Scenario: Switching themes
- **WHEN** the user keeps the `nord` theme and later returns to `rockettui`
- **THEN** `theme.toml` is byte-for-byte unchanged

### Requirement: Readable built-in themes
Each built-in theme SHALL keep the message cursor row, the focused and unfocused borders, unread and mention markers, errors and the search match distinguishable from ordinary text, and SHALL define its own author palette.

#### Scenario: Cursor row
- **WHEN** a built-in theme is active and the cursor is on a message
- **THEN** that row differs from the rows around it
