# Proposal

## Why

A room's topic, announcement, description or name changing shows only as `* changed the topic`. The new value, the part worth reading, is on the wire in the message's `msg` and is dropped.

## What Changes

- System messages for a changed topic, announcement, description, room name and privacy show the new value: `* changed the topic to: <text>`, `* renamed the room to <name>`.
- An empty new value reads as cleared: `* cleared the topic`.
- A changed room avatar gets its own line, `* changed the room avatar`, instead of the generic one.
- The shown value is flattened to one line (line breaks become spaces); the row still wraps like any other.
- Other system types keep their current text.

## Capabilities

### New Capabilities

### Modified Capabilities
- `message-history`: the system-message one-liner now carries the new value for room-setting changes.

## Impact

- `src/api/map.rs` (`kind_and_body`), its tests and the history snapshots if any cover these types.
- Realtime and history share this mapper, so both paths change together. No new requests.
