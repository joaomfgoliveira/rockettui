# Tasks

## 1. Spike: which presence API the server speaks

- [x] 1.1 Write the check commands for the user to run against their local Docker server (8.9.1 and 9.0.0) only, and ask for the non-secret result (endpoint that answers, stream name, event shape with usernames replaced). Verify the answer is recorded in design.md under "Which API". (Measured on 8.9.1; 9.0.0 would not start locally, and away and busy codes are still to be confirmed at 5.1.)
- [x] 1.2 Save a fixture of the REST answer under `src/api/fixtures/users_presence.json` with fake usernames (the stream event's shape is written inline in the `events.rs` tests), and verify no real name or token is in either.

## 2. Data and state

- [x] 2.1 Add `Status` (`Online | Away | Busy | Offline`) with a parse from the server string that maps unknown values to none, and verify with unit tests for each status and an unknown one.
- [x] 2.2 Add `App.presence` keyed by username and an `Action` that sets or clears entries, with a reducer arm; verify with reducer tests (set, update, ignore a user with no DM, clear).
- [x] 2.3 Give the presence types a redacting `Debug` (no usernames, no statuses) and verify with a test in the style of `src/redaction.rs`.

## 3. Fetching and live updates

- [x] 3.1 Add the REST request (`GET users.presence`, one call with no parameters) and its wire type, with the user's own token, cutting the answer down to the DM users; verify with a test over the fixture, including a user who is not listed, a status word that is not known and a failed request that leaves known statuses alone.
- [x] 3.2 Request statuses when the room list loads and after a reconnect, as an `Effect`; verify with an app test that the effect is emitted with only DM usernames.
- [x] 3.3 Subscribe to the presence stream chosen in 1.1 (`stream-notify-logged` `user-status`) and map its events to the action in `src/realtime/events.rs`; verify with `src/realtime/tests.rs` cases for a change, a malformed event and a user with no DM.
- [x] 3.4 Clear the map when the connection is lost; verify with a reducer test that dots go away on disconnect and return after the refetch.

## 4. Drawing and theme

- [x] 4.1 Add the `presence` and `presence_offline` markers (default `●` and `○`, 4 columns max, sanitized) and the four `sidebar.presence_*` elements with their defaults to `src/config/theme.rs`; verify with theme tests for defaults, a custom colour, an invalid colour and a wide marker.
- [x] 4.2 Draw the dot in `room_line` for DMs before the kind glyph (hollow when offline), with a same-width placeholder when the status is unknown, counting its width in the truncation budget; verify with snapshot tests for each status, unknown, a long name that truncates, and a channel row (no dot).
- [x] 4.3 Verify the room switcher shows the same dot with a snapshot test.
- [x] 4.4 Document the new theme keys and marker where the other theme keys are documented, and verify the documented example loads without a warning.

## 5. Integration

- [ ] 5.1 With the local Docker server (run by the user), verify: dots appear on load, flip when a second account changes status, vanish on a dropped connection and return on reconnect. Check the dot width by eye in kitty.
- [ ] 5.2 Run `cargo test`, `cargo clippy` and `openspec validate dm-presence --strict`, and verify all pass.

## Workflow follow-up

- Archive the change with `/openspec-archive-change`, then tick the DM sidebar line in `Features.md` and refresh the count and date.
