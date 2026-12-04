# Proposal

## Why

Rockettui starts with `App.focused = false` and only learns the terminal has focus from a focus event. Kitty (and other terminals) send focus events only when focus *changes*, never at launch. So after starting the app, until the user switches away and back once, every message in the open room raises a desktop notification for a room they are looking at.

## What Changes

- The app SHALL assume the terminal has focus at start. A focus-lost event turns it off, a focus-gained event turns it on again.
- The "cannot report focus" rule changes: a terminal that never reports focus is treated as focused, so the open room stays silent unless `when_focused = true`.
- No other notification rule changes (kinds, throttle, server mute, content).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `desktop-notifications`: the requirement "Messages the user already sees are silent" changes how focus is assumed when the terminal has not reported it.

## Impact

- `src/app/mod.rs`: the initial value of `focused`.
- `src/app/notify.rs` tests that rely on the default (they set `focused` explicitly in the focus scenarios, the rest need a check).
- `openspec/specs/desktop-notifications/spec.md` through the delta.
- Trade-off: a terminal that does not report focus (some multiplexer setups) will no longer notify for the open room while the user is away. They can set `when_focused = true` to get those back.
- Not addressed here: notifications that arrive late. That is a separate, still open thread.
