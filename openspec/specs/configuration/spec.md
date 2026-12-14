# configuration Specification

## Purpose

Defines how rockettui loads and validates its configuration files and which user settings `config.toml` offers.

## Requirements

### Requirement: Config location and defaults
The app SHALL read `config.toml`, `keymap.toml` and `theme.toml` from `~/.config/rockettui/`, honoring `$XDG_CONFIG_HOME`. Any or all files MAY be absent, and the app SHALL then use built-in defaults.

#### Scenario: No config files
- **WHEN** the app starts with no config files present
- **THEN** it starts normally with defaults

### Requirement: Invalid config refuses to start
If a present config file is invalid, the app SHALL NOT start normally. It SHALL show an in-TUI error screen listing every problem found across all three files (file, line and column when available, key, message), and any key press SHALL quit with exit code 1, and the full report SHALL also be printed to stderr.

#### Scenario: Several mistakes at once
- **WHEN** `config.toml` has an out-of-range value and `theme.toml` has a bad color
- **THEN** one error screen lists both and a keypress exits non-zero

### Requirement: Unknown keys are tolerated
Unknown keys and sections SHALL be ignored on a normal start, and listed as warnings on the error screen only when a real error is also present. Connection and permission warnings are a separate channel, printed to stderr on exit.

#### Scenario: Extra key
- **WHEN** `config.toml` contains an unknown key and nothing else is wrong
- **THEN** the app starts normally

### Requirement: Display settings
`config.toml` SHALL support `keymap_preset` (`vim` or `vim-extras`), `sidebar_width` (10-60), `history_size` (1-1000, default 50), `timestamp_format` (strftime-style, default `%H:%M`), `message_layout` (`compact` by default, or `two_line`), `key_timeout_ms` (100-5000, default 1000) and `mark_read_delay_ms` (0-60000, default 1500; `0` marks an open room read at once) and `message_grouping_seconds` (0-3600, default 180; `0` turns message grouping off, see `message-grouping`). Out-of-range or invalid values SHALL be config errors.

#### Scenario: Sidebar width
- **WHEN** the user sets `sidebar_width = 40`
- **THEN** the sidebar is 40 columns wide

#### Scenario: Invalid width
- **WHEN** the user sets `sidebar_width = 5`
- **THEN** the error screen reports the value and the allowed range

#### Scenario: Grouping gap
- **WHEN** the user sets `message_grouping_seconds = 120`
- **THEN** messages of one author more than 2 minutes apart have their own headers

#### Scenario: Invalid grouping gap
- **WHEN** the user sets `message_grouping_seconds = 100000`
- **THEN** the error screen reports the value and the allowed range

#### Scenario: Mark read delay
- **WHEN** the user sets `mark_read_delay_ms = 5000`
- **THEN** an open unread room is marked read after 5 seconds

#### Scenario: Invalid mark read delay
- **WHEN** the user sets `mark_read_delay_ms = 100000`
- **THEN** the error screen reports the value and the allowed range

### Requirement: Timestamps in local time
The app SHALL render message timestamps in the system local time using the configured format. A message header SHALL show only its time; a message that continues a group (see `message-grouping`) has no header and so shows no time of its own. A divider line with the date as `YYYY-MM-DD` in the local time zone SHALL be drawn above the first message of each day, including the first message of the list, wherever the messages pane or the results list shows messages.

#### Scenario: Grouped message
- **WHEN** a message continues the one before it
- **THEN** it shows no time and the group's header shows the time of its first message

#### Scenario: Custom format
- **WHEN** `timestamp_format = "%H:%M:%S"`
- **THEN** message rows show hours, minutes and seconds

#### Scenario: Divider for the first message
- **WHEN** a room's messages are shown
- **THEN** a divider with the date of the first message is above it

#### Scenario: Divider when the day changes
- **WHEN** a message written on 2026-11-24 follows one written on 2026-11-23
- **THEN** a `2026-11-24` divider is drawn between them

#### Scenario: No divider within a day
- **WHEN** two neighbouring messages were written on the same local day
- **THEN** no divider is drawn between them

#### Scenario: Cursor skips dividers
- **WHEN** the user moves the message cursor over a day change
- **THEN** it goes from message to message and the divider is not highlighted

### Requirement: Follow on send
`config.toml` SHALL support `follow_on_send` accepting `always` (default; jump to the newest message after sending) or `if_at_bottom` (follow only if the newest row was already visible before the send). Other values SHALL be config errors.

#### Scenario: Default
- **WHEN** the user sends a message while scrolled up and the setting is default
- **THEN** the messages pane jumps to the newest message

### Requirement: Emoji aliases
`config.toml` SHALL support an `[emoji_aliases]` table mapping a shortcode name written without colons to the text shown for that emoji, in a reaction and in message text, for example `partyparrot = "🦜"`. An alias value SHALL be accepted only when sanitizing would not change it and it is at most 8 display columns wide; an invalid name or value SHALL be a config error that names the entry. Without the table no alias applies.

#### Scenario: Alias for a custom emoji
- **WHEN** `[emoji_aliases]` sets `partyparrot = "🦜"`
- **THEN** a `:partyparrot:` reaction is drawn as that glyph

#### Scenario: Value too wide
- **WHEN** an alias value is wider than 8 columns
- **THEN** the error screen reports the entry and the allowed width

#### Scenario: Control characters
- **WHEN** an alias value contains a control character
- **THEN** the error screen reports the entry

#### Scenario: Name with colons
- **WHEN** an alias name is written as `:partyparrot:`
- **THEN** the error screen reports that the name is written without colons

#### Scenario: Alias in message text
- **WHEN** `[emoji_aliases]` sets `partyparrot = "🦜"` and a message says `:partyparrot:`
- **THEN** the message is drawn with 🦜

### Requirement: Inline image settings
`config.toml` SHALL support `inline_images` (boolean, default `true`) and `image_max_rows` (3-40, default 12). With `inline_images = false` no attachment image is fetched or drawn inline and `[attachment: name]` is shown as without the feature. `image_max_rows` is the tallest an inline image may be, in rows. Invalid or out-of-range values SHALL be config errors.

#### Scenario: Turned off
- **WHEN** the user sets `inline_images = false`
- **THEN** a room with image attachments shows only their captions and requests no image

#### Scenario: Taller boxes
- **WHEN** the user sets `image_max_rows = 20`
- **THEN** an image that needs more than 12 rows may take up to 20

#### Scenario: Invalid rows
- **WHEN** the user sets `image_max_rows = 100`
- **THEN** the error screen reports the value and the allowed range

### Requirement: Animated image setting
`config.toml` SHALL support `animate_images` (boolean, default `true`). With `animate_images = false` an animated image attachment is shown as its first frame, inline and in the full-size view. A value that is not a boolean SHALL be a config error.

#### Scenario: Turned off
- **WHEN** the user sets `animate_images = false`
- **THEN** a gif shows its first frame and no redraw timer runs for it

#### Scenario: Invalid value
- **WHEN** the user sets `animate_images = "no"`
- **THEN** the error screen reports the key and that true or false is expected

### Requirement: Attachment opener settings
`config.toml` SHALL support an `[open]` table with the optional keys `image`, `video`, `audio`, `link` and `default`, each a non-empty array of strings: the program and its arguments. The program SHALL be the key for the kind of attachment, or `link` for a link, else `default`, else `xdg-open` (`open` on macOS). An empty array, an empty program name, a non-string entry or a NUL character SHALL be config errors. Values SHALL NOT go through a shell and SHALL run only when an attachment or a link is opened.

#### Scenario: Video player
- **WHEN** the user sets `[open]` with `video = ["mpv", "--force-window"]`
- **THEN** opening a video runs `mpv --force-window <file>`

#### Scenario: Fallback
- **WHEN** only `default = ["xdg-open"]` is set and the user opens an audio file
- **THEN** `xdg-open <file>` runs

#### Scenario: Nothing set
- **WHEN** the table is absent
- **THEN** the platform's opener (`xdg-open` on Linux) is used

#### Scenario: Empty list
- **WHEN** the user sets `video = []`
- **THEN** the error screen reports the key and that a program is required

#### Scenario: Not an array
- **WHEN** the user sets `video = "mpv"`
- **THEN** the error screen reports the key and that an array of strings is expected

#### Scenario: Link program
- **WHEN** the user sets `link = ["firefox", "--new-tab"]` and opens a link
- **THEN** `firefox --new-tab <url>` runs, and an attachment still uses its own key or `default`

#### Scenario: Link falls back
- **WHEN** only `default = ["xdg-open"]` is set and the user opens a link
- **THEN** `xdg-open <url>` runs

### Requirement: Inline video settings
`config.toml` SHALL support `inline_video` (boolean, default `true`) and `ffmpeg` and `ffprobe` (strings, default `ffmpeg` and `ffprobe`): the program names or paths used to decode video. With `inline_video = false` no video box is drawn or loaded and a video keeps only its caption. The programs SHALL be run directly, never through a shell, and only when a video is loaded or played. A value of the wrong type, an empty program name or one with a NUL character SHALL be a config error.

#### Scenario: Turned off
- **WHEN** the user sets `inline_video = false`
- **THEN** a room with videos shows only their captions and runs no program

#### Scenario: Another ffmpeg
- **WHEN** the user sets `ffmpeg = "/opt/ffmpeg/bin/ffmpeg"`
- **THEN** that program decodes videos

#### Scenario: Invalid value
- **WHEN** the user sets `ffmpeg = ""` or `inline_video = "yes"`
- **THEN** the error screen reports the key and what is expected

### Requirement: Notification settings
`config.toml` SHALL support a `[notifications]` table with `enabled` (boolean, default `true`), `events` (a list of `direct`, `mention`, `group_mention`, `thread`, `channel` or `all`, default `["direct", "mention"]`), `body` (`none`, `sender` or `full`, default `sender`) and `when_focused` (boolean, default `false`).

#### Scenario: Defaults
- **WHEN** `config.toml` has no `[notifications]` table
- **THEN** notifications are enabled for direct messages and mentions, with the `sender` body, and are silent for the open room while the terminal has focus

#### Scenario: Every kind
- **WHEN** the user sets `events = ["all"]`
- **THEN** every notification kind is chosen

#### Scenario: Full body
- **WHEN** the user sets `body = "full"`
- **THEN** notifications carry the message text

### Requirement: Invalid notification settings
An unknown kind, an unknown `body` or a value of the wrong type in `[notifications]` SHALL be a config error that names the key and the allowed values. An unknown key inside the table SHALL be tolerated like any unknown key.

#### Scenario: Unknown kind
- **WHEN** the user sets `events = ["direct", "everything"]`
- **THEN** the error screen names `events` and lists the allowed kinds

#### Scenario: Invalid body
- **WHEN** the user sets `body = "text"`
- **THEN** the error screen names `body` and lists `none`, `sender` and `full`

### Requirement: Link preview setting
`config.toml` SHALL support `link_preview` accepting `off`, `compact` (default) or `normal`, which chooses how the title and description the server attached to a link are shown under its message (see `link-preview`). Any other value or a value of the wrong type SHALL be a config error that names the key and lists the allowed values.

#### Scenario: Default
- **WHEN** `config.toml` has no `link_preview`
- **THEN** previews are drawn in compact mode

#### Scenario: Normal cards
- **WHEN** the user sets `link_preview = "normal"`
- **THEN** each preview is drawn as a card

#### Scenario: Off
- **WHEN** the user sets `link_preview = "off"`
- **THEN** no preview is drawn

#### Scenario: Invalid value
- **WHEN** the user sets `link_preview = "big"`
- **THEN** the error screen names `link_preview` and lists `off`, `compact` and `normal`

### Requirement: Author presence setting
`config.toml` SHALL support `author_presence`, a boolean defaulting to `true`, which turns the presence dots after message authors and in the mention box of people on or off (see `message-author-presence` and `mention-autocomplete`). A value of the wrong type SHALL be a config error that names the key and says a boolean is expected. The setting SHALL NOT affect the dots of the sidebar or the room switcher.

#### Scenario: Default
- **WHEN** `config.toml` has no `author_presence`
- **THEN** message authors and the people in the mention box show dots

#### Scenario: Off
- **WHEN** the user sets `author_presence = false`
- **THEN** message rows and the box of people show no dot and reserve no column

#### Scenario: Wrong type
- **WHEN** the user sets `author_presence = "yes"`
- **THEN** the error screen names `author_presence` and says it must be true or false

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

### Requirement: Theme setting
`config.toml` SHALL accept an optional `theme` string naming the active theme, defaulting to `rockettui`. A name that is not an available theme SHALL be reported as a problem and the app SHALL fall back to `rockettui` instead of refusing to start. The setting SHALL be saved with the same atomic, comment-preserving writer as the other settings.

#### Scenario: Valid name
- **WHEN** `config.toml` has `theme = "nord"` and `nord` exists
- **THEN** the app starts with the `nord` theme

#### Scenario: Unknown name
- **WHEN** `config.toml` has `theme = "nrod"`
- **THEN** a problem names the key and lists the available themes, and the app starts with `rockettui`

#### Scenario: Default
- **WHEN** `config.toml` has no `theme` key
- **THEN** the app starts with `rockettui`

### Requirement: Auto reload setting
`config.toml` SHALL support `auto_reload` (boolean, default `true`). With `auto_reload = false` the app SHALL NOT reload when a config file changes (see `config-reload`); `:config reload` still works. A value that is not a boolean SHALL be a config error. The setting SHALL take effect on the next reload and on the next file change, without a restart.

#### Scenario: Default
- **WHEN** `config.toml` does not set `auto_reload`
- **THEN** the app reloads when a config file changes

#### Scenario: Invalid value
- **WHEN** `config.toml` has `auto_reload = "yes"`
- **THEN** the config is invalid and the error names `auto_reload`
