# keymap-page Specification

## Purpose

Lets the user see and change the key bindings of the normal, insert and command modes from inside the app, with the same checks as `keymap.toml` at startup, so keys can be rebound without editing the file or restarting.

## Requirements

### Requirement: Opening and closing the keymap page
The app SHALL open a keymap overlay with the `:keymap` command and close it with `Esc` or `q` when no recording or search is in progress. While it is open, its keys SHALL NOT go through the keymap and SHALL NOT act on the room underneath. The command SHALL be listed in help.

#### Scenario: Open
- **WHEN** the user runs `:keymap`
- **THEN** the keymap overlay is shown on the normal tab

#### Scenario: Page keys are fixed
- **WHEN** the user has unbound every key of `move_down` and the page is open
- **THEN** `j` and `k` still move the cursor of the page

### Requirement: One tab per mode
The page SHALL have a tab for each of the normal, insert and command modes, switched with `Tab` and `Shift-Tab`. The `[video]` table and `cmd:` bindings SHALL NOT be listed.

#### Scenario: Switch tab
- **WHEN** the user presses `Tab` on the normal tab
- **THEN** the insert tab is shown

### Requirement: Actions listed with their keys
Each tab SHALL list the built-in actions that apply in its mode (those the preset binds there, those bound there now, and, on the normal tab, those the preset binds in no mode), each with its current keys in Vim notation, and an action with no key SHALL be shown as unbound. An action whose keys differ from the active preset SHALL be marked as customized.

#### Scenario: Default keys
- **WHEN** the normal tab is shown with no `keymap.toml`
- **THEN** `move_down` is listed with `j` and is not marked customized

#### Scenario: Customized
- **WHEN** `keymap.toml` binds `<C-j>` to `move_down`
- **THEN** `move_down` is listed with its keys and marked customized

### Requirement: Filtering the list
`/` SHALL start a filter that narrows the list to the actions whose name contains the typed text, `Enter` SHALL keep the filter and `Esc` SHALL clear it. While a filter is kept, the first `Esc` SHALL clear it and the next SHALL close the page.

#### Scenario: Filter
- **WHEN** the user types `/thread`
- **THEN** only actions with `thread` in their name are listed

#### Scenario: Esc clears before it closes
- **WHEN** a filter is kept and the user presses `Esc` twice
- **THEN** the first clears the filter and the second closes the page

### Requirement: Recording keys
`Enter` on an action SHALL start recording keys and `a` SHALL start recording an extra key. Every key pressed SHALL be recorded as a chord, including `Esc` and `Enter`, and the recording SHALL end after a pause of `key_timeout_ms` with no key. `Ctrl-c` SHALL cancel the recording with nothing changed. The recorded sequence SHALL be shown in Vim notation while recording.

#### Scenario: Multi-key sequence
- **WHEN** the user presses `Enter` on `open_thread`, then `g` and `t`, and then pauses
- **THEN** `gt` is the recorded sequence

#### Scenario: Esc can be bound
- **WHEN** the user records a single `Esc`
- **THEN** the recording holds `<Esc>` and does not close the page

#### Scenario: Cancel
- **WHEN** the user presses `Ctrl-c` while recording
- **THEN** nothing is saved and the list is as it was

### Requirement: Setting, adding, removing and resetting keys
Recording after `Enter` SHALL replace all keys of the action in that mode with the recorded sequence, and recording after `a` SHALL add it to the existing keys. `h` and `l` SHALL choose one of the action's keys and `x` SHALL remove the chosen key. `r` SHALL remove every change to the action and go back to the preset's keys. A recorded sequence that another action holds SHALL move to this action and the page SHALL say which action lost it.

#### Scenario: Replace
- **WHEN** the user records `J` on `move_down` with `Enter`
- **THEN** `move_down` has only `J`, and the preset's `j` no longer moves down

#### Scenario: Add
- **WHEN** the user records `<C-n>` on `move_down` with `a`
- **THEN** `move_down` has `j` and `<C-n>`

#### Scenario: Remove a preset key
- **WHEN** the user removes the key `j` from `move_down`
- **THEN** `j` is bound to nothing in the normal mode

#### Scenario: Reset
- **WHEN** the user presses `r` on a customized action
- **THEN** its keys are the preset's again and it is no longer marked customized

#### Scenario: Key taken from another action
- **WHEN** the user records `k` on `move_down`
- **THEN** `k` moves down and the page says `move_up` lost `k`

### Requirement: Invalid changes are refused
A change that startup validation of `keymap.toml` would reject SHALL NOT be saved. This covers a sequence that is a prefix of another or has another as a prefix, a change that leaves no way to leave a mode or quit, and a multi-key sequence starting with a plain character in the insert or command mode. The page SHALL show the validator's message and keep the previous keys.

#### Scenario: Prefix clash
- **WHEN** the user records `g` on `goto_top` while `gt` is bound
- **THEN** the page shows that `g` clashes with `gt` and nothing is saved

#### Scenario: Lockout
- **WHEN** the user removes the last key that quits the app and the last key of `cancel`
- **THEN** the page refuses the change and shows the lockout message

### Requirement: Changes apply at once
A saved change SHALL rebuild the running keymap from the active preset and the new file, so the new keys work without a restart and the help overlay lists them. Rows of `keymap.toml` that the page does not edit, including `[video]` and `cmd:` rows, SHALL keep working unchanged.

#### Scenario: Live
- **WHEN** the user binds `<C-n>` to `move_down` on the page and closes it
- **THEN** `<C-n>` moves down in the normal mode and `:help` lists it

#### Scenario: Other rows kept
- **WHEN** `keymap.toml` binds `Q` to `cmd:quit` and the user changes `move_down`
- **THEN** `Q` still runs `:quit`
