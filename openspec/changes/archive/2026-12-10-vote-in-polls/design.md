# Design

## Context

See proposal.md. `show-polls` reads blocks into `AppBlock::Text { text, dim, action: Option<String> }` and draws the label. The Rocket.Chat web client (`ActionManager.emitInteraction`, `useMessageBlockContextValue`) sends `POST /apps/ui.interaction/{appId}` with the `MessageBlockActionUserInteraction` of `@rocket.chat/ui-kit`: `{type: "blockAction", actionId, payload: {blockId, value}, container: {type: "message", id}, mid, tmid?, rid, triggerId}`. The Polls app answers a `vote` action with the option index as `value`, toggles the vote, and rewrites the message's `blocks`; the answer body is not needed. `docs/features/uikit/interactions.md` says payloads are not validated per type and that a `triggerId` the client made is only used by the client to match the answer, so a fresh random id is enough.

## Goals / Non-Goals

**Goals:**
- Vote on a poll from the keyboard with the same request the web client sends.
- No poll-specific code: any app button on a message works the same way.

**Non-Goals:**
- Finishing a poll (overflow menu), creating polls, selects, date pickers, inputs, modals and other interaction types.
- Reading the answer of the interaction: the server's message update carries the result.
- Confirmation dialogs (`confirm` on an element): an element with one is not offered, since the client cannot show the dialog yet.

## Decisions

- **A `BlockAction` struct in the model** (`label`, `app_id`, `block_id`, `action_id`, `value`) replaces the `Option<String>` label; the overflow mark stays a label with no action. Alternative: look elements up again in the raw JSON when pressed; rejected because the raw JSON is not kept.
- **Where the ids are read:** `appId` from the element, else from the block; `blockId` from the element, else from the block; `actionId` from the element; `value` as the element's `value` (a string for the Polls app, any JSON value kept as sent). If any is missing the element is not offered. The exact JSON of a real poll is checked by the user (task 4.1), because the docs show `appId` on elements and the server may also stamp it on blocks.
- **Picker state like `link_picker`:** names the message by room and id, holds the selected row, and rebuilds the list from the held message on every draw, so a live update never changes what Enter sends without the list changing too; closes when the message has nothing to press.
- **`ga` as the default key** (`g` chords left: `ga`, `gb`, `gd`, ...); action name `app_action`.
- **One request in flight per choice:** the picker closes on Enter; a second `ga` before the answer is allowed but sends its own interaction (the poll toggles, as in the web client).
- **Effect, not reducer I/O:** `Effect::BlockAction` runs `Api::ui_interaction` and answers with `Action::BlockActionDone(Result<(), ApiError>)`; the reducer sets a fixed status text. Errors and the answer body never reach the UI.
- **`triggerId`:** a random 17-character id from the generator the app already uses for message ids, not shared secrets.

## Risks / Trade-offs

- [The real element JSON differs from the docs] → Read ids from both element and block; add a fixture from the user's capture before archiving; if ids are missing the element is simply not offered and the status says so.
- [A vote toggles: pressing the same option twice removes it] → Same as the web client; the redrawn counts show the state.
- [A dev server has no Polls app, so the request cannot be exercised locally] → wiremock tests for the exact body; the user runs it against their own client (they run live checks, never me, and never against the company server from this repo's tooling).
- [An app can answer with a modal or view] → The answer is ignored; only the success status is read.

## Open Questions

- Whether to offer the overflow `finish` entry in a later change, with a confirmation step.
