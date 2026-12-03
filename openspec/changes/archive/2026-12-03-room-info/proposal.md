# Proposal

## Why

A room's topic, description and announcement say what the room is for and what the team currently needs to know (a deploy freeze, the sprint goal). rockettui reads none of them: the web client shows them in the room header, here the only trace is the system line `* changed the topic`, which does not even say what the topic became. The user has to leave the terminal to see them.

## What Changes

- **Banner.** `gi` in Normal mode (action `toggle_room_info`) shows or hides a banner at the top of the message pane, inside its border, above the messages. It lists the room's topic, then its announcement, then its description, one labelled block each, and leaves out a field that is empty or missing.
- **Size.** The banner is at most 5 rows tall. Longer text wraps and is cut with `…` at the cap. On a pane too short to keep a useful part of the history, the banner shrinks or is not drawn.
- **State.** The toggle is global, not per room: once on, the banner stays on while the user switches rooms. It is off at startup and is not saved across restarts.
- **Not part of the message list.** The banner is drawn outside the scrolled history. It is never selected, `j`/`k`/`gg`/`G` ignore it, and the unread divider and the cursor do not move because of it.
- **Freshness.** `rooms.get` is loaded at startup, so the banner would go stale. When the banner is turned on, and when a room is opened while it is on, the client asks `rooms.info` for that room and shows the answer. Until the answer arrives the banner shows what the loaded room record already has. A failed request keeps that and shows nothing else.
- **Nothing to show.** A room with none of the three fields (a DM, usually) draws no banner. `gi` there leaves the state on and shows a short status message.
- **Plain text.** The three texts are sanitized like a message body and drawn as plain text, never as Markdown. They are never logged or formatted into errors.
- Out of scope: Markdown or link opening inside the banner, editing the topic, per-room remembered state, live updates from a stream, an expanded view for text past the cap.

## Capabilities

### New Capabilities
- `room-info`: reading a room's topic, description and announcement, the banner that shows them, its toggle, its size limits and how it stays fresh.

### Modified Capabilities
- `keymap`: a new bindable action `toggle_room_info`, `gi` in Normal mode in every preset.

## Impact

- `src/api/wire.rs`, `src/api/mod.rs`, `src/data/mod.rs`: read `topic`, `description` and `announcement` from `rooms.get`, add a `rooms.info` call, and keep a `RoomInfo` on `Room`. Never printed or logged.
- `src/app/mod.rs`, `src/action.rs`, `src/effect.rs`: the banner flag, the action, and the refresh effect with its result action.
- `src/ui/messages.rs`, `src/ui/layout.rs`: the banner above the history and the rows it takes.
- `src/config/keymap.rs`, `src/app/help.rs`: the action and its help row.
- A probe against the local Docker server (run by the user) confirms the `rooms.info` response shape on 8.9.1 and 9.0.0.
- Features list in the Obsidian vault is updated when the change is archived.
