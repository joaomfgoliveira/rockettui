# help Specification

## Purpose

Lets users discover the key bindings and commands of the running app from inside it, always matching their active preset and `keymap.toml` overrides.

## Requirements

### Requirement: Opening and closing help
The app SHALL open a help overlay over the messages pane with `:help`, with the key bound to `show_help` (none by default), or with `?` while the context popup is open (see `context-help`). `q`, `Esc`, `Ctrl-c` and the keys bound to `show_help` or `show_context` SHALL close it. Opening it SHALL NOT change the current mode.

#### Scenario: Open from Normal mode
- **WHEN** the user has bound `"H" = "show_help"` in `[normal]` and presses `H`
- **THEN** the help overlay is shown and the mode badge still reads Normal

#### Scenario: Open from the popup
- **WHEN** the user presses `?` in Normal mode and then `?` again
- **THEN** the help overlay is shown and the mode badge still reads Normal

#### Scenario: Open from the command line
- **WHEN** the user runs `:help`
- **THEN** the help overlay is shown

#### Scenario: Close
- **WHEN** the help overlay is open and the user presses `q`
- **THEN** the overlay closes and the focused pane and room are as before

### Requirement: Help is generated from the live keymap
The overlay SHALL list the bindings of the active keymap, meaning the selected preset with `keymap.toml` overrides applied, grouped by mode (Normal, Insert, Command), each with the keys in Vim notation and a short description of the action. A binding removed with `"none"` SHALL NOT be listed, and a `cmd:<command>` binding SHALL be shown as that command.

#### Scenario: Rebound key
- **WHEN** the user binds `"J" = "move_down"` in `[normal]` and opens help
- **THEN** the Normal section lists `J` for moving down

#### Scenario: Unbound key
- **WHEN** the user sets `"<C-d>" = "none"` and opens help
- **THEN** `<C-d>` is not listed

#### Scenario: Preset keys
- **WHEN** `keymap_preset = "vim-extras"` and the user opens help
- **THEN** the Normal section lists `<Tab>` and `<S-Tab>`

### Requirement: Commands listed
The overlay SHALL also list the available `:` commands with their aliases and a short description.

#### Scenario: Commands section
- **WHEN** the user opens help
- **THEN** `:quit` (with `:q`) and `:reconnect` (with `:retry`) are listed

### Requirement: Scrolling
While the overlay is open, the motion keys of the active Normal keymap (`j`, `k`, `gg`, `G`, `Ctrl-d`, `Ctrl-u` by default) SHALL scroll it, with numeric prefixes working as in Normal mode. No other key SHALL act on the room, the input or the keymap while it is open, and scrolling past either end SHALL stop at that end.

#### Scenario: Scroll
- **WHEN** the overlay is longer than the pane and the user presses `j`
- **THEN** the overlay scrolls one line and the room cursor does not move

#### Scenario: Other keys ignored
- **WHEN** the overlay is open and the user presses `dd` or `i`
- **THEN** nothing happens to any message and the app does not enter Insert mode

### Requirement: Help in small terminals and with live updates
The overlay SHALL fit the messages pane at any size and be usable at the smallest supported size by scrolling. Incoming messages and connection changes SHALL keep updating the room underneath while it is open.

#### Scenario: Message arrives while open
- **WHEN** the overlay is open and a live message arrives
- **THEN** the message is added to its room and the overlay stays open and unchanged

### Requirement: Help styling
Every element of the overlay (border, title, section heading, key column, description) SHALL be themeable through `theme.toml` like other UI elements, with built-in defaults, and SHALL show only text that is built into the app, never message content or credentials.

#### Scenario: Themed heading
- **WHEN** `theme.toml` sets `fg` on the help section heading
- **THEN** section headings are drawn in that color

### Requirement: Markdown reference
The help overlay SHALL have a Markdown section listing the inline formats the app draws: what to type and how it is drawn, each example drawn in the real style, including bold, italic, strikethrough, inline code and links. The section SHALL be built into the app and SHALL follow the active theme. The `:markdown` command, with the alias `:md`, SHALL open the help overlay scrolled to that section, and the command SHALL be listed with the other commands.

#### Scenario: Open at the section
- **WHEN** the user runs `:markdown`
- **THEN** the help overlay opens with the Markdown section in view

#### Scenario: Alias
- **WHEN** the user runs `:md`
- **THEN** it behaves as `:markdown`

#### Scenario: Examples drawn in style
- **WHEN** the Markdown section is shown
- **THEN** the example for bold is drawn bold, and each other example in its own style, without its delimiters

#### Scenario: Themed
- **WHEN** `theme.toml` sets `fg` on `messages.code`
- **THEN** the code example in the section uses that color

#### Scenario: Listed command
- **WHEN** the user opens help
- **THEN** `:markdown` (with `:md`) appears in the commands section

### Requirement: Block markdown reference
The Markdown section of the help overlay SHALL also list the block formats: an unordered, an ordered and a task list item, a quote, a heading, a rule and a fenced block, each as typed beside how it is drawn in the real style, by the same layout as a message. The examples SHALL follow the active theme and the marker strings.

#### Scenario: Block examples shown
- **WHEN** the user runs `:markdown`
- **THEN** the section lists `- item`, `1. item`, `- [x] done`, `> quote`, `# Heading`, `---` and a fenced block, each drawn as a message draws it

#### Scenario: Themed
- **WHEN** `theme.toml` sets `bullet = "*"`
- **THEN** the list example in the section starts with `*`

### Requirement: Table reference
The Markdown section of the help overlay SHALL also show a table: a header row, a delimiter row and a row as typed, beside how they are drawn in the real styles by the same layout as a message, boxed and with the alignment of the delimiter row. An example SHALL be given as many rows of the overlay as it takes, typed or drawn.

#### Scenario: Table example shown
- **WHEN** the user runs `:markdown`
- **THEN** the section lists a table of three typed rows beside its box: borders, a bold header, a line under it and the row

#### Scenario: Themed
- **WHEN** `theme.toml` sets `fg` on `messages.table_header` or `messages.table_border`
- **THEN** the header, or the box lines, of the table example use that color
