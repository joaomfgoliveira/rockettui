# Proposal

## Why

Polls can be seen and voted on, but the poll's creator still has to open the web client to close it: the Polls app puts "finish" in an overflow menu on the question, and `ga` only offers buttons.

## What Changes

- Read the options of an `overflow` menu (text and `value`, with the element's `actionId` and the ids the server put on the element or block) next to the buttons already read.
- `ga` lists a menu's options too, in the order the message draws them, by the option's text (for a poll, "Finish the poll").
- A menu option needs a second Enter before it is sent: the first Enter asks "press Enter again to confirm", moving or Esc cancels. Buttons still send on the first Enter.
- Sent as the same UI Kit `blockAction` as a button, with the option's `value` as the interaction value (what the web client sends for an overflow selection). The Polls app lets only the creator finish; for anyone else the app answers by its own means and the client shows its fixed "sent" text.
- Out of scope: menu options that are links (`url`), other menus, and any other element type.

## Capabilities

### New Capabilities
<!-- none -->

### Modified Capabilities
- `message-app-actions`: menu options are pressable, with a confirmation step.
- `message-app-blocks`: an overflow mark is no longer "never pressable".

## Impact

- `src/data/mod.rs`, `src/api/map.rs`: `BlockAction` gains the menu's options.
- `src/app/app_actions.rs`, `src/ui/app_action_picker.rs`: items with a confirm flag, the confirm step and its row.
- No new request: the interaction call is the one from `vote-in-polls`.
