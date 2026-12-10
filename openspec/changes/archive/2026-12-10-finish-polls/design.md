# Design

## Context

See proposal.md. `vote-in-polls` reads a button into `BlockAction { label, press }` and `Press { app_id, block_id, action_id, value }`; the picker (`app::app_actions`) lists the pressable ones and sends `Effect::BlockAction`. The Polls app puts `finish` in an `overflow` accessory of the question section: `{type: "overflow", actionId: "finish", options: [{text, value: "finish"}]}`. The web client (`OverflowElement` in `@rocket.chat/fuselage-ui-kit`) sends a `blockAction` with the element's `actionId` and the chosen option's `value` as `payload.value`; an option with a `url` also opens the link.

## Goals / Non-Goals

**Goals:**
- Finish a poll from the keyboard, with a guard against pressing it by accident.

**Non-Goals:**
- Link options, other menu semantics, creating polls.
- Knowing whether the user is the poll's creator: the Polls app refuses anyone else.

## Decisions

- **`BlockAction.menu: Vec<MenuOption>`** (`text`, `press`), empty for a button, filled for an overflow. The overflow keeps its `...` label for drawing and has no `press` of its own. Alternative: one `BlockAction` per option; rejected because the drawn row has one label and the options belong to one element.
- **Ids for a menu option:** `actionId` from the element, `appId` and `blockId` from the element else the block, `value` the option's string `value`, as for a button. An option with a `url`, a missing value or a menu with a `confirm` is skipped.
- **The picker's items carry a `confirm` flag** (true for a menu option). Buttons keep sending on the first Enter. State: `confirming: bool` on the picker, cleared by any key but Enter and by a live change of the list; the second Enter on the same row sends.
- **Confirm shown in the row and the status line:** the selected row reads `<option> - Enter again to confirm`, and the status says the same, so it works in a narrow terminal too.
- **List order** is the order of the blocks, so the finish entry of a poll comes first, before the options. Alternative: menus last; rejected, order as drawn is simpler to explain.

## Risks / Trade-offs

- [The overflow's real JSON differs from the docs: where `appId` sits, or the option shape] → Same two-place id lookup as for buttons; an option that cannot be read is not offered; the user checks it on a real poll.
- [A non-creator presses finish] → The app refuses, the client shows its "sent" text; the poll does not change. Acceptable, as in the web client.
- [Pressing Enter twice by habit finishes a poll] → That is the confirmation; moving or Esc cancels.
