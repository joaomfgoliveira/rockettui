# Proposal

## Why

`gi` shows a room's topic, announcement and description in a banner, but the choice is forgotten at every restart: the banner starts hidden and has to be turned on again each time. People who want the announcement always in view should be able to turn it on once.

## What Changes

- Turning the banner on or off with `gi` is remembered across restarts: the next start brings it back as it was left.
- The choice is one flag for the whole client (as today), kept in a tiny file in the client's own state directory (`$XDG_STATE_HOME/rockettui`, next to the emoji box's file). Only `on` or `off` is written, never a room, a topic or any text.
- A missing, unreadable or unrecognised file means off, as before. A failed write shows nothing and changes nothing else.
- The room info is still read fresh from the server when the banner comes back on at startup.
- Out of scope: remembering anything per room, a config option that forces the banner on, and other panels.

## Capabilities

### New Capabilities
<!-- none -->

### Modified Capabilities
- `room-info`: the banner is no longer hidden at every start, and its state is saved across restarts.

## Impact

- `src/effect.rs`: load and save of the flag file, `Effect::LoadRoomInfoFlag` and `Effect::SaveRoomInfoFlag`, with tests on temporary directories.
- `src/action.rs`, `src/app/room_info.rs`, `src/app/update.rs`, `src/lib.rs`: the result action, saving on toggle, loading at startup.
- No new dependency, no new request, no setting.
