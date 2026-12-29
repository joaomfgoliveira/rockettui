## Why

In a live conversation the user cannot tell that someone is writing an answer, and colleagues cannot tell the same about them. The web client shows both.

## What Changes

- Show who is typing in the open room, and in the open thread, on the bottom border of that pane.
- Tell the server when the user is typing, as the web client does, so others see it.
- New `config.toml` setting `send_typing` (default `true`); `false` sends nothing and still shows others.

## Capabilities

### New Capabilities

- `typing-indicators`: receiving, showing and sending "is typing" notices.

### Modified Capabilities

None.

## Impact

Realtime client (a new subscription for the open room, and its first client method call after login), reducer, event-loop timer, pane borders, settings catalog, and a read of the server's `UI_Use_Real_Name` setting. No new dependencies.

This is the first thing the app tells other people without the user pressing send, hence the setting.
