# rockettui

A terminal client for [Rocket.Chat](https://rocket.chat), written in Rust with
[ratatui](https://ratatui.rs) and navigated with Neovim-style modal keybindings. Read and send
messages, with live incoming ones, entirely from the keyboard.

It is a personal side project, built for fun and to learn Rust, async and TUI architecture. It
acts as a normal client with your own account and is not a replacement for the official one.

## What it does

- Rooms: channels, private groups, discussions, teams and DMs, with favorites, custom folders,
  unread counts and mention badges.
- Reading: history with paging, live messages, edits and deletes, reconnect with gap recovery,
  markdown (inline, blocks, tables), reactions, quotes, threads, link previews.
- Writing: multi-line input, edit and delete your own messages, quote, thread replies, `@` and `#`
  autocomplete, emoji box, per-room drafts.
- Search in the open room, and on the server with results you can open in context.
- Attachments: inline images and video in kitty-compatible terminals, or open them with your own
  program. Desktop notifications.
- Everything is rebindable and themeable.

Not supported, on purpose: end-to-end encrypted rooms (shown as "encrypted, not supported"),
calls, uploads, admin features and mouse-first use. See [`docs/objective.md`](docs/objective.md).

## Requirements

- Rust 1.88 or newer (edition 2024).
- A Rocket.Chat server and a Personal Access Token for your account (see below).
- Optional: a kitty-compatible terminal for inline images and video, `ffmpeg` and `ffprobe` for
  video, `notify-send` for desktop notifications, `xdg-open` (or your own program) for opening
  attachments and links.

## Run

```sh
cargo run --release
```

or `cargo install --path .` and run `rockettui`.

### Credentials

rockettui logs in with a user id and a Personal Access Token. Create the token in the Rocket.Chat
web client under your profile (My Account, Personal Access Tokens). It can be revoked at any time.

Give it the server URL, user id and token through environment variables:

```sh
export ROCKETTUI_SERVER_URL="https://chat.example.com"
export ROCKETTUI_USER_ID="..."
export ROCKETTUI_TOKEN="..."
```

or in `~/.config/rockettui/config.toml` (`server_url`, `user_id`, `token`). Environment variables
win over the file, key by key. If the token is in the file, keep it private with
`chmod 600 ~/.config/rockettui/config.toml`; rockettui warns if the file is readable by others. An
`http://` URL to a remote host also warns, because the token would travel in clear text.

The token is never logged or printed, and neither are message contents.

## Configuration

Three optional TOML files live in `~/.config/rockettui/` (`$XDG_CONFIG_HOME` is honored). Without
them the defaults apply. If a file is invalid, rockettui shows every problem on an error screen,
then exits with code 1 and repeats the report on stderr; it never starts half configured.

### `config.toml`

Most of the plain settings below can also be changed from inside the app with `:settings`: `j`/`k`
move, `Space` (or `l`/`h`) toggles or cycles, `Enter` types a number or text, `Esc` closes. A change
is checked the way startup checks the file, then written to `config.toml` (the file is created with
mode 600 if it is missing; comments and other keys are left as they were). Most settings apply at
once, `keymap_preset` included. The settings page and the keymap page (see `keymap.toml` below)
are the only times rockettui writes to the config directory, apart from the theme picker, which
writes only the `theme` key (see `theme.toml` below). `theme.toml` and the `[open]`,
`[notifications]` and `[emoji_aliases]` tables are edited by hand.

```toml
server_url = "https://chat.example.com"   # or ROCKETTUI_SERVER_URL
# user_id = "..."                         # or ROCKETTUI_USER_ID
# token   = "..."                         # or ROCKETTUI_TOKEN

keymap_preset            = "vim"          # "vim" or "vim-extras" (adds Tab / Shift-Tab pane cycling)
sidebar_width            = 28             # 10-60
history_size             = 50             # 1-1000, messages loaded per page
timestamp_format         = "%H:%M"        # strftime-style, local time
message_layout           = "compact"      # "compact" or "two_line"
key_timeout_ms           = 1000           # 100-5000, wait for the rest of a key sequence
mark_read_delay_ms       = 1500           # 0-60000, how long a room stays open before it is marked read
message_grouping_seconds = 180            # 0-3600, 0 turns grouping off
follow_on_send           = "always"       # or "if_at_bottom"
link_preview             = "compact"      # "off", "compact" or "normal"
author_presence          = true           # a presence dot after each message author and in the @ box
send_typing              = true           # tell others when you are typing; false still shows them
inline_images            = true
image_max_rows           = 12             # 3-40
animate_images           = true
inline_video             = true
ffmpeg                   = "ffmpeg"
ffprobe                  = "ffprobe"

[open]                                    # programs for opening attachments and links
# image   = ["feh"]
# video   = ["mpv", "--force-window"]
# link    = ["firefox", "--new-tab"]
# default = ["xdg-open"]

[notifications]
enabled      = true
events       = ["direct", "mention"]      # also: group_mention, thread, channel, all
body         = "sender"                   # "none", "sender" or "full"
when_focused = false

[emoji_aliases]                           # shortcode (no colons) -> text shown
# partyparrot = "🦜"
```

Desktop notifications are described in [`docs/notifications.md`](docs/notifications.md) and link
previews in [`docs/link-previews.md`](docs/link-previews.md).

### `keymap.toml`

Bindings are layered on top of the chosen preset, per mode, in Vim notation. `"none"` removes a
binding.

```toml
[normal]
"J"     = "move_down"
"<C-d>" = "none"
```

The tables are `[normal]`, `[insert]`, `[command]` and `[video]`. `:help` lists every binding of
your active keymap, and `?` explains the selected object.

The normal, insert and command bindings can also be changed from inside the app with `:keymap`.
`Tab` and `Shift-Tab` switch between the three modes, `j`/`k` move, and `/` filters by action name.
On an action, `Enter` records the keys that replace its own (press them, then pause), `a` records
an extra key, `h`/`l` choose one of its keys and `x` removes it, and `r` goes back to the preset.
`Ctrl-c` cancels a recording, and `Esc` and `Enter` can themselves be recorded. A change is checked
the way startup checks `keymap.toml`, written to it (other rows, `cmd:` rows, `[video]` and comments
stay as they were; a missing file is created with mode 600) and applies at once. A key that another
action held moves, and the page says which action lost it. `[video]` and `cmd:` bindings are edited
by hand.

### Themes

Type `:theme` for a list of ready-made themes: `j`/`k` move and preview each one live, `Enter` keeps
it and saves the choice as `theme = "<name>"` in `config.toml`, `Esc` puts the previous one back.
`:theme nord` applies a theme by name. The built-in themes are `catppuccin-latte`,
`catppuccin-macchiato`, `catppuccin-mocha`, `dracula`, `gruvbox-dark`, `nord`, `solarized-dark` and
`tokyo-night`. They set accents, borders and the cursor rows, not your terminal's background.

Your own `theme.toml` (below) is the theme named `rockettui`, and the default, so nothing changes
until you pick another one. rockettui never writes `theme.toml`. To add a theme, put a file in the
same format at `~/.config/rockettui/themes/<name>.toml` (lowercase letters, digits and `-`); it
appears in the list. A file with a bad name or value, or the name of a built-in theme, is skipped and
the picker says why. An unknown `theme` in `config.toml` falls back to `rockettui`.

### `theme.toml`

This file is the `rockettui` theme and applies only while that theme is active. Per-element styles grouped by pane, with optional `fg`, `bg` and `modifiers`. Colors are named
ANSI colors (`cyan`, `light-blue`), a 256-color index or `#rrggbb`.

```toml
author_palette = ["cyan", "#ff8800", "light-green"]

[sidebar.cursor]
fg = "black"
bg = "cyan"

[border.focused]
fg = "light-blue"

[sidebar.presence_online]       # the dot beside a direct message and after a message author; also presence_away,
fg = "cyan"                     # presence_busy and presence_offline (green, yellow, red, dim)

[markers]
unread   = "*"
presence         = "*"          # the dot of an online, away or busy user (colour tells which)
presence_offline = "o"          # the dot of an offline user (default: a hollow dot)
```

Border style and marker strings (fold, unread, encrypted, bullet, quote, presence and so on) are
set here too.

## Using it

Modes work as in Vim: Normal, Insert and Command.

| Key | Does |
|-----|------|
| `j` `k`, `gg` `G`, `Ctrl-d` `Ctrl-u` | move, jump, half page; a count repeats (`5j`) |
| `Ctrl-w` then `h` `j` `l` | move focus between panes |
| `Enter` | open the room under the cursor |
| `i` `a` `o` | write a message; `Esc` or `Ctrl-c` back to Normal |
| `Ctrl-k` | quick room switcher |
| `:` | command mode |
| `?` | help for the selected object |

Useful commands: `:q` (`:q!` to quit with undelivered messages), `:reconnect`, `:reload`,
`:search <text>`, `:help`, `:markdown`.

Most other actions are `g` sequences (`gt` thread, `gq` quote, `gx` open a link, `ga` press a button such as a poll option, `gi` room info,
`gT` thread list, and more). `:help` has the full, current list.

## Develop

```sh
cargo test
cargo clippy
```

A throwaway local Rocket.Chat in Docker, with seeded users, rooms and a token, is described in
[`dev/README.md`](dev/README.md). Use it for anything that talks to a server.

The architecture is Elm/TEA: one `App` state, one `Action` enum, one channel and one reducer.
Source layout: `src/app` (state and reducer), `src/api` (REST), `src/realtime` (DDP over
WebSocket), `src/ui` (drawing), `src/config` (config, keymap and theme), `src/data` (domain types).

### Specs and changes

What the app does today is in [`openspec/specs/`](openspec/specs/), one spec per capability. Work
in flight is in `openspec/changes/`. A behavior change goes through an OpenSpec change so the
specs stay current; trivial fixes and refactors can be edited directly.

## License

[MIT](LICENSE)
