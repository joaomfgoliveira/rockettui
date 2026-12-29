# keymap Specification

## Purpose

Defines the built-in key bindings, presets and the rules for rebinding keys per mode through `keymap.toml`.

## Requirements

### Requirement: Presets
The app SHALL ship a `vim` preset and a `vim-extras` preset, which is `vim` plus `Tab` and `Shift-Tab` pane focus cycling. The cycle SHALL visit only the sidebar and the messages pane, and SHALL NOT stop on the input bar. When the input bar is focused, `Tab` SHALL move focus to the sidebar and `Shift-Tab` to the messages pane.

#### Scenario: Extras preset
- **WHEN** `keymap_preset = "vim-extras"`
- **THEN** `Tab` cycles pane focus

#### Scenario: Cycle skips the input bar
- **WHEN** `keymap_preset = "vim-extras"` and the user presses `Tab` or `Shift-Tab` repeatedly starting from the sidebar
- **THEN** focus alternates between the sidebar and the messages pane and never lands on the input bar

#### Scenario: Cycling away from the input bar
- **WHEN** the input bar is focused in Normal mode and the user presses `Tab`
- **THEN** the sidebar is focused, and `Shift-Tab` from the input bar focuses the messages pane

### Requirement: Key notation
Keys SHALL be written in Vim notation such as `<C-d>`, `<Esc>`, `<CR>` and `gg`.

#### Scenario: Bad notation
- **WHEN** `keymap.toml` contains an unparseable key
- **THEN** the config error screen reports it, with the key path and parser message truncated

### Requirement: Per-mode overrides
`keymap.toml` SHALL have `[normal]`, `[insert]`, `[command]` and `[video]` tables mapping a key sequence to an action name, layered on top of the active preset. Binding `"none"` SHALL remove a preset binding.

#### Scenario: Rebind
- **WHEN** the user binds `"J" = "move_down"` in `[normal]`
- **THEN** `J` moves down in Normal mode

#### Scenario: Unbind
- **WHEN** the user sets `"<C-d>" = "none"`
- **THEN** `Ctrl-d` does nothing

#### Scenario: Player table
- **WHEN** the user binds `"s" = "video_pause"` in `[video]`
- **THEN** `s` pauses a playing video

### Requirement: Action vocabulary
Bindable actions SHALL be a fixed set of snake_case names (including `retry_send`, `discard_send`, `edit_message`, `delete_message`, `show_reactions`, `open_channel`, `show_image`, `open_attachment`, `show_help` and `show_context`), plus `none` and `cmd:<command>` to run a command-line command. An unknown action name SHALL be a config error. By default `e` is bound to `edit_message`, `dd` to `delete_message`, `gr` to `show_reactions`, `gc` to `open_channel`, `gp` to `show_image`, `go` to `open_attachment` and `?` to `show_context` in Normal mode; `show_help` has no default key.

#### Scenario: Command binding
- **WHEN** the user binds `"<C-q>" = "cmd:quit"`
- **THEN** `Ctrl-q` runs `:quit`

#### Scenario: Rebind edit
- **WHEN** the user binds `"E" = "edit_message"` in `[normal]`
- **THEN** `E` starts editing the user's own message under the cursor

#### Scenario: Rebind help
- **WHEN** the user binds `"H" = "show_help"` in `[normal]`
- **THEN** `H` opens the help overlay

#### Scenario: Restore the old help key
- **WHEN** the user binds `"?" = "show_help"` in `[normal]`
- **THEN** `?` opens the help overlay directly and the context popup has no default key

#### Scenario: Default reactions key
- **WHEN** no `keymap.toml` overrides it
- **THEN** `gr` opens the reactions popup in Normal mode, and `gg` still jumps to the oldest message

#### Scenario: Rebind reactions
- **WHEN** the user binds `"R" = "show_reactions"` in `[normal]`
- **THEN** `R` opens the reactions popup

#### Scenario: Unbind reactions
- **WHEN** the user sets `"gr" = "none"` in `[normal]`
- **THEN** `gr` does nothing

#### Scenario: Default open-channel key
- **WHEN** no `keymap.toml` overrides it
- **THEN** `gc` runs `open_channel` in Normal mode in every preset, and the other `g` bindings are unchanged

#### Scenario: Rebind open channel
- **WHEN** the user binds `"C" = "open_channel"` in `[normal]`
- **THEN** `C` opens the channel the cursor message references

#### Scenario: Unbind open channel
- **WHEN** the user sets `"gc" = "none"` in `[normal]`
- **THEN** `gc` does nothing

#### Scenario: Default show-image key
- **WHEN** no `keymap.toml` overrides it
- **THEN** `gp` runs `show_image` in Normal mode in every preset, and the other `g` bindings are unchanged

#### Scenario: Rebind show image
- **WHEN** the user binds `"P" = "show_image"` in `[normal]`
- **THEN** `P` opens the image of the cursor message

#### Scenario: Unbind show image
- **WHEN** the user sets `"gp" = "none"` in `[normal]`
- **THEN** `gp` does nothing

#### Scenario: Default open-attachment key
- **WHEN** no `keymap.toml` overrides it
- **THEN** `go` runs `open_attachment` in Normal mode in every preset, and the other `g` bindings are unchanged

#### Scenario: Rebind open attachment
- **WHEN** the user binds `"O" = "open_attachment"` in `[normal]`
- **THEN** `O` opens the attachment of the cursor message

#### Scenario: Unbind open attachment
- **WHEN** the user sets `"go" = "none"` in `[normal]`
- **THEN** `go` does nothing

### Requirement: Safe overrides
The app SHALL reject overrides that bind the same keys twice in one mode table of `keymap.toml`, make one binding a prefix of another, remove all ways to leave a mode or quit (lockout), or bind a multi-key sequence starting with a plain character (no Ctrl or Alt) in Insert or Command mode. A user binding replaces a preset binding of the same keys.

#### Scenario: Prefix clash
- **WHEN** the user binds `g` while `gg` is bound
- **THEN** a config error names both bindings

### Requirement: Search actions
The bindable action names SHALL include `search_start`, `search_next` and `search_prev`. In Normal mode `/` SHALL be bound to `search_start`, `n` to `search_next` and `N` to `search_prev` by default, in every preset. They SHALL be rebindable and removable like any other action.

#### Scenario: Default search keys
- **WHEN** no `keymap.toml` overrides them
- **THEN** `/` opens the search prompt and `n` and `N` jump to the next and previous match in Normal mode

#### Scenario: Rebind search
- **WHEN** the user binds `"<C-f>" = "search_start"` in `[normal]`
- **THEN** `Ctrl-f` opens the search prompt

#### Scenario: Unbind search jumps
- **WHEN** the user sets `"n" = "none"` in `[normal]`
- **THEN** `n` does nothing in Normal mode

### Requirement: React action
The bindable action names SHALL include `react_message`. In Normal mode `+` SHALL be bound to `react_message` by default, in every preset. It SHALL be rebindable and removable like any other action.

#### Scenario: Default react key
- **WHEN** no `keymap.toml` overrides it
- **THEN** `+` opens the reaction picker in Normal mode

#### Scenario: Rebind react
- **WHEN** the user binds `"R" = "react_message"` in `[normal]`
- **THEN** `R` opens the reaction picker

#### Scenario: Unbind react
- **WHEN** the user sets `"+" = "none"` in `[normal]`
- **THEN** `+` does nothing

#### Scenario: Unknown spelling
- **WHEN** `keymap.toml` binds a key to `react_msg`
- **THEN** the config error screen reports the unknown action name

### Requirement: Switch room action
The bindable action names SHALL include `switch_room`. In Normal and Insert mode `<C-k>` SHALL be bound to `switch_room` by default, in every preset. It SHALL be rebindable and removable like any other action.

#### Scenario: Default switch key
- **WHEN** no `keymap.toml` overrides it
- **THEN** `Ctrl-k` opens the room switcher in Normal mode

#### Scenario: Rebind switch
- **WHEN** the user binds `"<C-p>" = "switch_room"` in `[normal]`
- **THEN** `Ctrl-p` opens the room switcher

#### Scenario: Unbind switch
- **WHEN** the user sets `"<C-k>" = "none"` in `[normal]`
- **THEN** `Ctrl-k` does nothing

#### Scenario: Unknown spelling
- **WHEN** `keymap.toml` binds a key to `switch_rooms`
- **THEN** the config error screen reports the unknown action name

#### Scenario: Default switch key while typing
- **WHEN** no `keymap.toml` overrides it and the user is in Insert mode
- **THEN** `Ctrl-k` opens the room switcher

### Requirement: Thread view actions
The bindable action names SHALL include `open_thread` and `close_thread`. In Normal mode `gt` SHALL be bound to `open_thread` by default, in every preset, and `gg` and `gr` SHALL keep working. `close_thread` SHALL have no default key, because `Esc` closes the pane already. Both SHALL be rebindable and removable like any other action.

#### Scenario: Default open key
- **WHEN** no `keymap.toml` overrides it
- **THEN** `gt` opens the thread of the message under the cursor

#### Scenario: Existing g keys
- **WHEN** no `keymap.toml` overrides it
- **THEN** `gg` still jumps to the oldest message and `gr` still opens the reactions popup

#### Scenario: Rebind open
- **WHEN** the user binds `"T" = "open_thread"` in `[normal]`
- **THEN** `T` opens the thread

#### Scenario: Bind close
- **WHEN** the user binds `"q" = "close_thread"` in `[normal]` and a thread is open
- **THEN** `q` closes the pane

#### Scenario: Unknown spelling
- **WHEN** `keymap.toml` binds a key to `open_threads`
- **THEN** the config error screen reports the unknown action name

### Requirement: Thread reply actions
The bindable action names SHALL include `reply_in_thread` and `toggle_reply_to_channel`. In Normal mode `gR` SHALL be bound to `reply_in_thread` by default and in Insert mode `<C-b>` SHALL be bound to `toggle_reply_to_channel`, in every preset. Both SHALL be rebindable and removable like any other action.

#### Scenario: Default keys
- **WHEN** no `keymap.toml` overrides them
- **THEN** `gR` starts a thread reply in Normal mode and `<C-b>` toggles also-send-to-channel in Insert mode

#### Scenario: Rebind
- **WHEN** the user binds `"<C-r>" = "reply_in_thread"` in `[normal]`
- **THEN** `Ctrl-r` starts a thread reply

#### Scenario: Unbind
- **WHEN** the user sets `"<C-b>" = "none"` in `[insert]`
- **THEN** `Ctrl-b` does nothing in Insert mode

#### Scenario: Unknown spelling
- **WHEN** `keymap.toml` binds a key to `reply_thread`
- **THEN** the config error screen reports the unknown action name

### Requirement: Follow thread action
The bindable action names SHALL include `toggle_follow_thread`. In Normal mode `gf` SHALL be bound to it by default, in every preset. It SHALL be rebindable and removable like any other action.

#### Scenario: Default key
- **WHEN** no `keymap.toml` overrides it
- **THEN** `gf` toggles following of the thread under the cursor

#### Scenario: Rebind
- **WHEN** the user binds `"F" = "toggle_follow_thread"` in `[normal]`
- **THEN** `F` toggles following

#### Scenario: Unbind
- **WHEN** the user sets `"gf" = "none"` in `[normal]`
- **THEN** `gf` does nothing

#### Scenario: Unknown spelling
- **WHEN** `keymap.toml` binds a key to `follow_thread`
- **THEN** the config error screen reports the unknown action name

### Requirement: List threads action
The bindable action names SHALL include `list_threads`. In Normal mode `gT` SHALL be bound to it by default, in every preset. It SHALL be rebindable and removable like any other action.

#### Scenario: Default key
- **WHEN** no `keymap.toml` overrides it
- **THEN** `gT` opens the thread list

#### Scenario: Rebind
- **WHEN** the user binds `"<C-t>" = "list_threads"` in `[normal]`
- **THEN** `Ctrl-t` opens the thread list

#### Scenario: Unbind
- **WHEN** the user sets `"gT" = "none"` in `[normal]`
- **THEN** `gT` does nothing

#### Scenario: Unknown spelling
- **WHEN** `keymap.toml` binds a key to `thread_list`
- **THEN** the config error screen reports the unknown action name

### Requirement: Play-video action
`play_video` SHALL be a bindable action, bound to `gv` in Normal mode in every preset. In the messages pane on a message with a video it SHALL step that video's box (load, play, stop). Elsewhere it SHALL do nothing. The other `g` bindings SHALL be unchanged.

#### Scenario: Default key
- **WHEN** no `keymap.toml` overrides it
- **THEN** `gv` runs `play_video` in Normal mode in every preset, and `gg`, `gp` and `go` are unchanged

#### Scenario: Rebind
- **WHEN** the user binds `"V" = "play_video"` in `[normal]`
- **THEN** `V` steps the video of the cursor message

#### Scenario: Unbind
- **WHEN** the user sets `"gv" = "none"` in `[normal]`
- **THEN** `gv` does nothing

### Requirement: Video player keys
`keymap.toml` SHALL accept a `[video]` table, applying while a video plays or is paused, for the actions `video_pause`, `video_seek_back`, `video_seek_forward`, `video_seek_back_far`, `video_seek_forward_far` and `video_stop`, with the same notation, `none` removal and clash rules as the other tables. The defaults SHALL be `Space`, `h`, `l`, `H`, `L`, and `Esc`, `q` and `Ctrl-c` for `video_stop`. The six actions SHALL be accepted only in `[video]`, and any other action name there SHALL be a config error. Removing every way to stop (`video_stop` with no key) SHALL be a config error.

#### Scenario: Defaults
- **WHEN** no `keymap.toml` overrides them
- **THEN** `Space` pauses, `h` and `l` seek 5 seconds, `H` and `L` seek 30 seconds, and `Esc`, `q` and `Ctrl-c` stop

#### Scenario: Rebind seek
- **WHEN** the user binds `"," = "video_seek_back"` and `"." = "video_seek_forward"` in `[video]`
- **THEN** `,` and `.` seek while a video plays

#### Scenario: Wrong table
- **WHEN** the user binds `"x" = "video_pause"` in `[normal]`
- **THEN** a config error says the action belongs in `[video]`

#### Scenario: No way to stop
- **WHEN** the user unbinds `Esc`, `q` and `Ctrl-c` in `[video]` without binding another key to `video_stop`
- **THEN** a config error says a key to stop the video is required

### Requirement: Fullscreen video action
`play_video_fullscreen` SHALL be a bindable action, bound to `gV` in Normal mode in every preset. In the messages pane on a message with a video it SHALL open that video in the fullscreen overlay. Elsewhere it SHALL do nothing. The other `g` bindings SHALL be unchanged.

#### Scenario: Default key
- **WHEN** no `keymap.toml` overrides it
- **THEN** `gV` runs `play_video_fullscreen` in Normal mode in every preset, and `gv`, `gp` and `go` are unchanged

#### Scenario: Rebind
- **WHEN** the user binds `"F" = "play_video_fullscreen"` in `[normal]`
- **THEN** `F` opens the fullscreen player on the video of the cursor message

#### Scenario: Unbind
- **WHEN** the user sets `"gV" = "none"` in `[normal]`
- **THEN** `gV` does nothing

### Requirement: Open-link action
`open_link` SHALL be a bindable action, and `gx` SHALL be bound to it in Normal mode by default in every preset, as another continuation of the `g` prefix. It SHALL be rebindable and unbindable like every other action, with `none`, and it SHALL have a description in the help overlay.

#### Scenario: Default key
- **WHEN** no override is set
- **THEN** `gx` runs `open_link` in Normal mode in every preset, and the other `g` bindings are unchanged

#### Scenario: Rebound
- **WHEN** the user binds `"L" = "open_link"` in `[normal]`
- **THEN** `L` opens the link picker and the help overlay lists `L` for it

#### Scenario: Unbound
- **WHEN** the user sets `"gx" = "none"`
- **THEN** `gx` does nothing and the help overlay does not list it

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

### Requirement: Room info action
The bindable action names SHALL include `toggle_room_info`. In Normal mode `gi` SHALL be bound to it by default, in every preset, as another continuation of the `g` prefix. It SHALL be rebindable and removable like any other action, and SHALL have a description in the help overlay.

#### Scenario: Defaults
- **WHEN** no override is set
- **THEN** `gi` toggles the room info banner in Normal mode and the other `g` bindings are unchanged

#### Scenario: Rebound
- **WHEN** the user binds `"I" = "toggle_room_info"` in `[normal]`
- **THEN** `I` toggles the banner and the help overlay lists `I` for it

#### Scenario: Unbound
- **WHEN** the user sets `"gi" = "none"`
- **THEN** `gi` does nothing and the help overlay does not list it
