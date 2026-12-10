# Proposal

## Why

Polls made with the Rocket.Chat Polls app are invisible in rockettui. The app posts an ordinary message whose question is in `msg` but whose options, vote counts and voters live only in the message's `blocks`, which the client ignores. A poll shows up as one line with the question and nothing to answer.

## What Changes

- Read the `blocks` of a message (UI Kit: `section`, `context` and `divider` blocks, with `button` and `overflow` accessories) into a small, lenient model.
- Draw them under the message body: section text, context text (the vote bars and voter names of a poll), a rule for a divider, and a dim label for a button or menu. The result reads as a poll without the client knowing anything about polls.
- Blocks stay up to date: a vote rewrites the message's `blocks` on the server, and the realtime update already replaces the message.
- Out of scope here, and a follow-up change: voting (a `blockAction` interaction call) and finishing a poll. Their request is not documented and has not been captured from a real server yet, so nothing is sent in this change.

## Capabilities

### New Capabilities
- `message-app-blocks`: draws the UI Kit blocks an app attached to a message (polls first of all), read-only, from the message data the server already sends.

### Modified Capabilities
<!-- none: no existing requirement changes -->

## Impact

- `src/api/wire.rs` and `src/api/map.rs`: read `blocks` from history, thread and realtime messages.
- `src/data/mod.rs`: `Message.blocks`.
- `src/ui/messages.rs` and a new `src/ui/app_blocks.rs`: drawing and snapshots.
- `dev/`: a seed script that posts a poll-shaped message to the local Docker server, since that server has no Polls app.
- No new crates and no new requests: blocks arrive with the messages the client already fetches.
