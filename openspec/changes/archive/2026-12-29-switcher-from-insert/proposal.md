## Why

Changing room while writing meant leaving Insert mode first.

## What Changes

- `<C-k>` is bound to `switch_room` in Insert mode too.
- A room chosen from the input bar leaves the user typing in that room's bar.

## Capabilities

### Modified Capabilities

- `room-switcher`: opens from Insert mode.
- `keymap`: default Insert binding for `switch_room`.

## Impact

`src/input/keymap.rs`, `src/app/switcher.rs`.
