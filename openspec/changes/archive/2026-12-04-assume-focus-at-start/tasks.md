# Tasks

## 1. Assume focus at start

- [x] 1.1 Start `App.focused` as `true` in `App::new` (`src/app/mod.rs`), with a doc comment saying terminals send focus events only on change, never at launch. Verify with a new test in `src/app/notify.rs`: a fresh app with a mention arriving in the open room raises nothing (scenario "Just started").
- [x] 1.2 Rewrite `the_open_room_is_silent_only_while_focused` in `src/app/notify.rs`: its "no focus report: unfocused" assertion becomes "no focus report: focused, silent", and the lost-focus part sets `focused = false` explicitly. Verify `cargo test notify` passes.
- [x] 1.3 Add a test for "Focus regained" (`Focus(false)` then `Focus(true)`, then the open room stays silent), next to `focus_actions_set_the_flag`. Verify it passes.
- [x] 1.4 Run the whole suite and fix any other test that relied on the old default (any test that has a room open and expects a notification must set `focused = false`). Verify `cargo test` and `cargo clippy` are clean.

## 2. Docs and live check

- [x] 2.1 Update any user-facing text that says an unreported focus counts as unfocused (check `README`, the config docs and the `[notifications]` comments for `when_focused`). Verify with `grep -rni "report focus\|unfocused" README* docs src/config` showing no stale claim.
- [ ] 2.2 Live check by the user on their local Docker server in kitty (not the company server): start the app, leave a room open, have a second account send a message, expect no popup; alt-tab away, send another, expect a popup. Record the result here.

## Workflow follow-up

- Archive the change with `/openspec-archive-change` once 1.x and 2.2 are done.
- Features list: this is a bug fix with no new user-visible feature, so the Obsidian `Features.md` needs no new line unless the notifications entry should mention focus.
