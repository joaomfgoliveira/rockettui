# Proposal

## Why

rockettui only shows what happens while the user is looking at it. A mention or a DM that arrives while the terminal is in another workspace goes unseen until the user switches back and finds the unread marker. The web client and the mobile app both raise desktop notifications; a terminal client that is meant to be used daily needs the same, and the user needs to choose which kinds of message are worth an interruption.

## What Changes

- **Notifications.** When a message arrives live, the client may raise a desktop notification: the title says who and where, the body says why (or shows the text, see below).
- **Kinds.** Each message has one kind: `direct` (a message in a DM), `mention` (it names the user), `group_mention` (`@all` / `@here`), `thread` (a reply in a thread the user follows) and `channel` (any other message in a joined channel). A message that fits several kinds is notified once, as the most specific one: `mention`, then `group_mention`, then `thread`, then `direct`, then `channel`.
- **Config.** A `[notifications]` table in `config.toml`:
  - `enabled` (default `true`),
  - `events`, a list of kinds, default `["direct", "mention"]`; `"all"` stands for every kind, including kinds added later,
  - `body`, `none`, `sender` or `full`, default `sender`,
  - `when_focused`, default `false`: whether the open room notifies while the terminal has focus.
  An invalid entry is a config error, reported like every other setting.
- **Server preferences.** `channel` and `thread` respect the server's per-room mute and notification level: a room the server mutes never notifies for them.
- **Never for own messages** and never for a message the user has already read (the open room while the terminal is focused, unless `when_focused` is on).
- **Burst control.** Notifications are throttled per room, so ten messages in a minute do not raise ten banners.
- **Delivery.** Through the desktop's notification service. A missing service is reported once in the status line and does not stop the app.
- **Privacy.** With `body = "full"` the message text leaves the process for the desktop's notification daemon; that is the user's choice and the default is `sender`. Text is sanitized and truncated. Message contents are still never logged or formatted into errors.
- Out of scope: per-room overrides, notification actions (reply, open the room), sounds, notification history inside the app, images in notifications, keyword alerts.

## Capabilities

### New Capabilities
- `desktop-notifications`: which messages raise a desktop notification, the kinds and their precedence, suppression rules, throttling, the body modes and delivery.

### Modified Capabilities
- `configuration`: the `[notifications]` table, its keys, defaults and validation.

## Impact

- `src/config/settings.rs`: the `[notifications]` table, its types and validation.
- `src/data/mod.rs`, `src/api/`: read the per-room notification preferences (mute, level) from the subscriptions data.
- `src/app/`: a notification decision in the reducer for an incoming message, producing an effect; terminal focus state.
- `src/effect.rs`: a notify effect that spawns the desktop notification program.
- `src/tui.rs`, `src/event.rs`: terminal focus reporting (`FocusGained` / `FocusLost`).
- A probe against the local Docker server (run by the user) confirms the subscription fields that carry the room's mute and notification level on 8.9.1 and 9.0.0.
- Features list in the Obsidian vault is updated when the change is archived.
