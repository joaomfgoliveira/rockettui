# Tasks

## 1. Config

- [x] 1.1 Add `NotificationSettings` (`enabled`, `events` as a kind set with `all`, `body`, `when_focused`) to `src/config/settings.rs`, parse the `[notifications]` table with the existing reader and register the key; verify with unit tests for the defaults, `all`, an unknown kind, a bad `body`, a wrong type and an unknown key inside the table (a warning)

## 2. Data

- [x] 2.1 Read the server's per-room notification preferences (mute, desktop level) from `subscriptions.get` and the subscription update into a `NotifyPrefs` on `Room`, unknown or absent meaning "all"; verify with wire and mapping tests on fixtures
- [x] 2.2 Read the message's `mentions` list into `Message` (used only for kind detection); verify with a mapping test and that `Debug` still prints no text

## 3. Decision

- [x] 3.1 Add `app::notify` with the kind derivation (mention, group mention, followed thread, direct, channel; scan fallback when `mentions` is absent) and `decide`, including `events`, server prefs, own messages, focus and `when_focused`; verify with one unit test per spec scenario
- [x] 3.2 Add the per-room throttle (10 s, injectable clock, cleared on reconnect); verify with burst and two-room tests
- [x] 3.3 Build the notice content for the three body modes (sanitized, cut at 200 chars on a grapheme edge) with a redacting `Debug`; verify with tests for each mode, control characters and truncation
- [x] 3.4 Call `decide` at the top of `realtime::on_message`, before the early returns, so unloaded rooms and thread replies are covered; verify with reducer tests for an unloaded room and a thread reply

## 4. Focus

- [x] 4.1 Track terminal focus: enable focus reporting in `tui::init`, disable it in `restore` and the panic hook, map `FocusGained` / `FocusLost` to `Action::Focus(bool)` in `src/event.rs`, and store `App.focused` (default `false`); verify with a reducer test and by checking the sequences are paired on exit

## 5. Delivery

- [x] 5.1 Add the `Notifier` trait, the `notify-send` backend (no shell, detached streams, text after `--`) and `Effect::Notify`; verify with a fake notifier test and a test that text starting with `-` is passed as data
- [x] 5.2 Report a missing or failing service once in the status line, then drop later notices, with no message text in any error; verify with a reducer test

## 6. Documentation

- [x] 6.1 Document the `[notifications]` table in the config reference and the help text where settings are described; verify the documented example parses with no problems
- [x] 6.2 Run `cargo fmt`, `cargo clippy --all-targets` and `cargo test`; verify all pass

## Workflow follow-up

- The user runs a probe against the local Docker server to confirm the `mentions` and subscription preference field names on 8.9.1 and 9.0.0, and a live check in kitty.
- Archive the change and update the vault's `Features.md`.
