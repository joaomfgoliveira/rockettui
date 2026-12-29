## 1. Receive

- [x] 1.1 Decode `<rid>/user-activity` into an action, names sanitized and redacted in `Debug`; verify with event tests (start, stop, thread, garbage)
- [x] 1.2 Subscribe to the open room's event, move it on room change, resubscribe after reconnect; verify with fake-server tests
- [x] 1.3 Keep typers with a 15 s expiry, ignore own name, clear on disconnect; arm the loop's wake-up; verify with reducer tests

## 2. Show

- [x] 2.1 Draw the line on the bottom border of the messages and thread panes, themed; verify with render tests for one, two, many and a narrow pane

## 3. Name

- [ ] 3.1 Confirm against the local server how to read `UI_Use_Real_Name` (the user runs any call that needs the token); record it in design.md
- [x] 3.2 Load the setting and the own real name; no name to send when unknown; verify with API and reducer tests

## 4. Send

- [x] 4.1 Add `send_typing` to settings, catalog and settings page; verify with config tests
- [x] 4.2 Send the method over the websocket through `RtHandle`, discarded when not live; verify with fake-server tests
- [x] 4.3 Derive start, 5 s renewal and every stop condition of the spec; verify with one reducer test per scenario

## 5. Check

- [x] 5.1 `cargo test` and `cargo clippy` pass
- [ ] 5.2 User check against the local Docker server with a second account in the web client, both directions, room and thread, on 8.9.1 and 9.0.0

## Workflow follow-up

- Update `Features.md` when the change is archived.
