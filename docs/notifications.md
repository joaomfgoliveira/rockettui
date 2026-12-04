# Desktop notifications

rockettui can raise a desktop notification when a message arrives live while you are not looking
at it. It runs `notify-send` (libnotify), so that program has to be installed. If it is missing,
the status line says so once and the app carries on.

## Settings

All keys are optional. This is the `[notifications]` table of `~/.config/rockettui/config.toml`
with every setting at its default:

```toml
[notifications]
enabled      = true
events       = ["direct", "mention"]
body         = "sender"
when_focused = false
```

- `enabled`: `false` turns notifications off.
- `events`: which kinds of message notify. A message has one kind, the most specific it fits:
  1. `mention`: names you (`@you`),
  2. `group_mention`: `@all` or `@here`,
  3. `thread`: a reply in a thread you follow,
  4. `direct`: any message in a direct message,
  5. `channel`: any other message in a channel you joined.

  `"all"` stands for every kind, including kinds added later.
- `body`: what the notification shows besides who and where.
  - `"none"`: a fixed text, nothing about the message.
  - `"sender"`: who wrote it, where, and why you are told ("mentioned you").
  - `"full"`: the message text. It goes to your desktop's notification daemon, which may show it on
    screen and keep it in a history, so it is opt-in.
- `when_focused`: `true` also notifies for the room you have open while the terminal has focus.
  The terminal counts as focused from the start, until it reports that it lost focus. A terminal
  that sends no focus reports (some multiplexer setups) therefore always counts as focused: set
  this to `true` if you want the open room to notify while you are away.

## What stays silent

- Your own messages and system messages.
- The open room while the terminal has focus (unless `when_focused`).
- `channel` and `thread` messages in a room the server mutes for you, or whose notification level
  is not "all". A mention or a direct message is not held back by the server's mute.
- A room that notified in the last 10 seconds.

The server's mute and level are read when the room list loads, so a change made elsewhere takes
effect after `:reload` or a restart.

## Example: everything, with the text

```toml
[notifications]
events = ["all"]
body   = "full"
```
