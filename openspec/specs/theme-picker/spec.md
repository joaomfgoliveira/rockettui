# theme-picker Specification

## Purpose

Lets the user browse every available theme in an on-screen list, preview each one live and keep one, so nobody has to remember theme names or edit files to restyle the app.

## Requirements

### Requirement: Opening the picker
The `:theme` command with no argument SHALL open an overlay listing every available theme, built-in and user files, with the active one marked and the cursor on it. While it is open, its keys SHALL NOT go through the keymap and SHALL NOT act on the room underneath. The command SHALL be listed in help.

#### Scenario: Open
- **WHEN** the user runs `:theme`
- **THEN** the overlay lists all themes and the cursor is on the active one

#### Scenario: Help
- **WHEN** the user opens help
- **THEN** `:theme` is listed

### Requirement: Live preview
`j`/`k` SHALL move the cursor, and the whole app SHALL be drawn with the theme under the cursor at once. Moving SHALL NOT write any file.

#### Scenario: Preview
- **WHEN** the user presses `j` onto `nord`
- **THEN** the sidebar, messages and status line are drawn in the `nord` theme and `config.toml` is unchanged

### Requirement: Keeping a theme
`Enter` SHALL make the theme under the cursor the active one, save it as the `theme` setting and close the overlay. If saving fails, the theme SHALL stay applied for the session and the status line SHALL show why it was not saved.

#### Scenario: Keep
- **WHEN** the user presses `Enter` on `nord`
- **THEN** the overlay closes, `nord` stays applied and `config.toml` has `theme = "nord"`

#### Scenario: Save fails
- **WHEN** `config.toml` is not valid TOML and the user presses `Enter`
- **THEN** the theme stays applied, the file is unchanged and the status line reports the failure

### Requirement: Cancelling
`Esc` or `q` SHALL close the overlay and restore the theme that was active when it was opened, writing nothing.

#### Scenario: Cancel
- **WHEN** the user previews `nord` and presses `Esc`
- **THEN** the previous theme is drawn again and no file changed

### Requirement: Applying by name
`:theme <name>` SHALL apply and save that theme without opening the overlay. An unknown name SHALL leave the theme unchanged and show a status error that lists the valid names.

#### Scenario: Direct
- **WHEN** the user runs `:theme nord`
- **THEN** `nord` is applied and saved

#### Scenario: Typo
- **WHEN** the user runs `:theme nrod`
- **THEN** the theme is unchanged and the status line lists the available names

### Requirement: Picker fits the screen
The list SHALL scroll when it is longer than the overlay and SHALL keep the cursor visible. The overlay SHALL be styled by themeable elements `[theme_picker.border]`, `[theme_picker.title]`, `[theme_picker.item]`, `[theme_picker.selected]` and `[theme_picker.current]`, each with optional `fg`, `bg` and `modifiers`. The selected row SHALL stand out without relying on colour.

#### Scenario: Long list
- **WHEN** there are more themes than rows
- **THEN** moving past the last visible row scrolls the list and the cursor stays visible

#### Scenario: Defaults
- **WHEN** the active theme sets nothing for `theme_picker`
- **THEN** the selected row is still distinguishable from the others
