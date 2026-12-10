# Proposal

## Why

Polls are visible now (`message-app-blocks`) but the `[ Vote ]` labels do nothing: to vote, the user has to leave the terminal for the web client. Voting is the other half of the feature.

## What Changes

- Read the interactive elements of a message's blocks (a section's `button`, with the `appId`, `blockId`, `actionId` and `value` the server put on it) into the model, next to the label that is drawn today.
- New Normal-mode action `app_action` (`ga`) on the message under the cursor: a small picker lists the message's buttons by their option text (for a poll, the options), Enter sends the choice, Esc closes it.
- Sending a choice is the same call the web client makes: `POST /api/apps/ui.interaction/{appId}` with a `blockAction` body (`actionId`, `payload.blockId`, `payload.value`, `container {type: message, id}`, `mid`, `tmid`, `rid`, `triggerId`). The Polls app records or removes the vote and rewrites the message's blocks; the realtime update that already exists redraws it.
- Clear status text for the outcome ("Vote sent", "Could not send the vote"); no server text is ever shown.
- Out of scope: finishing a poll (the overflow menu), creating a poll, other block elements (selects, date pickers, inputs, modals), and any interaction that is not a button on a message.

## Capabilities

### New Capabilities
- `message-app-actions`: pressing a button of an app's message blocks from the keyboard, sent as a UI Kit `blockAction` interaction; polls are the first use.

### Modified Capabilities
- `message-app-blocks`: the label of a button is no longer "shown, never usable"; it stays drawn the same, but pressing `app_action` may act on it.

## Impact

- `src/data/mod.rs`, `src/api/map.rs`: `AppBlock::Text.action` becomes a small struct with the label and the ids needed to send it.
- `src/app/`: a picker state like `link_picker`, one action, the reducer arm and a status text.
- `src/effect.rs`, `src/api/mod.rs`: `Effect::BlockAction` and `ui_interaction`, with wiremock tests.
- `src/input/`, `src/app/help.rs`: the `app_action` name, default `ga`, help text, rebind test.
- Request format taken from the Rocket.Chat source (`ActionManager.emitInteraction` and `MessageBlockActionUserInteraction` in `@rocket.chat/ui-kit`), not yet seen against a live server with the Polls app.
