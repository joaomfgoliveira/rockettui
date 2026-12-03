# Design

## Context

Live messages reach the reducer through `app::realtime::on_message`, which returns early for a room whose history is not loaded and for a thread reply that is not shown in the channel. Both cases must still notify, so the decision cannot live behind those returns. `own_username` is known from `LoadMe`, and `Message` does not carry the server's `mentions` list. The subscription (`WireSub`, `WireSubDoc`) carries the unread flags but none of the per-room notification preferences (mute, level). Starting an external program is already solved for attachments and videos (`open_program` in `src/effect.rs`: no shell, detached streams, early-exit watch). The app is Elm/TEA: the reducer returns an `Effect`, `effect.rs` runs it. See proposal.md for the behavior and the specs for the requirements.

## Goals / Non-Goals

**Goals:**
- One pure decision function from (message, room, settings, focus, clock) to "notify or not", fully unit-testable without a desktop.
- Delivery behind a small trait, so the program that shows the notification can be swapped or faked.
- Decide before `on_message`'s early returns, so unloaded rooms and thread replies are covered.

**Non-Goals:**
- Per-room overrides in the config (the list of kinds is global; the table shape leaves room for a later `rooms` sub-table).
- Notification actions, sounds, images, in-app history.
- Windows and macOS delivery in this change.

## Decisions

**D1. The decision is a pure function in `app::notify`.** `decide(&App, &Message) -> Option<Notice>` where `Notice { room, kind, title, body }`. It is called at the top of `realtime::on_message`, before any early return, for every live message of a joined room. It reads `own_username`, the room record, the settings, the focus flag and the per-room throttle map, and returns a value; the reducer turns `Some(notice)` into `Effect::Notify(notice)`. Alternative: decide in the effect runner. That hides the rules behind async code and makes them untestable without a desktop.

**D2. Kind is derived from data the app can verify.** `mention` and `group_mention` come from the message's `mentions` list when the wire has it (a new `WireMessage` field, read only for this), and from a word-bounded scan of the body for `@own_username`, `@all` and `@here` when it does not. `thread` is a reply (`tmid` set) in a thread the room's `threads` state or the follow state says the user follows. `direct` is `RoomKind::Direct`. Everything else is `channel`. The probe in the proposal's Impact confirms which source each server version gives; the scan is the fallback and is tested on both.

**D3. Server preferences come from the subscription.** `WireSub` gains the notification fields the server keeps per subscription (the mute flag and the desktop level: all, mentions, nothing, or the account default); `Room` gets a small `NotifyPrefs`. They are read only from `subscriptions.get` when the room list loads (a change made elsewhere takes effect on `:reload` or restart; the live subscription update is not read for this), and are used only for `channel` and `thread`. `direct`, `mention` and `group_mention` follow `events` alone, so a mention in a muted room still reaches the user, as the spec says. The exact field names and the meaning of the account default are confirmed by the probe before the type is written, and an unknown or absent level is treated as "all", which can only make the app louder than the server, never silent for a mention.

**D4. Terminal focus is app state.** `App.focused: bool`, default `false` (so a terminal that cannot report focus is "unfocused" and never suppresses a notification). `tui::init` enables focus reporting (`EnableFocusChange`), the input task maps `Event::FocusGained` and `Event::FocusLost` to `Action::Focus(bool)`, and `restore` and the panic hook disable it. A terminal that ignores the sequence simply never sends the events.

**D5. Throttle is a map on `App`.** `notified_at: HashMap<RoomId, Instant>` with a fixed 10-second interval. The decision consults and updates it, and takes the clock from the existing time source so tests do not sleep. The map is bounded by the number of joined rooms and is cleared on reconnect. Alternative: replace-in-place notifications through the daemon's id. That needs `--print-id` parsing and per-daemon behavior; a throttle is the same user-visible result for a burst.

**D6. Delivery through a trait with a `notify-send` backend.** `trait Notifier { fn show(&self, title: &str, body: &str) -> Result<(), NotifyError> }`, with `NotifySend` spawning `notify-send` through the same no-shell, detached-streams route as `open_program`, passing title and body as separate arguments after `--` so text starting with `-` cannot become a flag. `NotifyError` has `Missing` and `Failed` and no payload, so no text can end up in an error. The effect answers `Action::NotifyFailed(class)` on the first failure only; the reducer shows the status line once and sets a flag that drops later notices. Alternative: the `notify-rust` crate (D-Bus). It adds a dependency tree and Linux-only code for a feature a one-line process spawn covers; the trait leaves that door open.

**D7. Content is built from sanitized pieces.** Title: author and room name, each through `sanitize`. Body by mode: `none` fixed text, `sender` a fixed phrase per kind ("mentioned you", "sent you a message", "replied in a thread", "wrote in the channel"), `full` the body through `sanitize`, then cut at 200 characters on a grapheme edge with an ellipsis. Strings are built for the call and dropped; `Notice` has a hand-written `Debug` printing lengths only, like `RoomInfo` and `InputBuffer`.

**D8. Config types follow the existing reader.** `Settings.notifications: NotificationSettings { enabled, events: EventSet, body: BodyMode, when_focused }`, parsed in `settings.rs` with the same `Reader` and problem reporting as the other keys. `EventSet` is a small bitset of the five kinds; `all` sets every bit, so a kind added later is covered with no config change. `notifications` joins `KNOWN_KEYS`; unknown keys inside the table are reported as problems, per the spec.

## Risks / Trade-offs

- [`mentions` is absent or shaped differently between 8.9.1 and 9.0.0] → body scan as fallback; the user runs a probe against the local Docker server and the responses become fixtures.
- [Subscription preference field names or defaults are misread, so muted rooms notify or mentions go silent] → read from fixtures first; unknown means "all"; tests for mute, level and the mention-in-muted-room exception.
- [`body = "full"` puts message text into the desktop's notification history and onto the screen] → opt-in, default `sender`; documented in the config reference.
- [`notify-send` is not installed] → reported once in the status line, then silent; never fatal.
- [A terminal without focus reporting treats the open room as unfocused, so the user is notified about the room they are reading] → accepted and documented; `when_focused` covers the other direction.
- [A chatty `channel` kind with `events = ["all"]`] → the per-room throttle and the server's mutes; per-room overrides are a later step.
- [A notification program invoked with message text as arguments] → no shell, `--` before the text, arguments passed as separate values.

## Migration Plan

No data migration. The `[notifications]` table is new and optional; without it behavior matches the defaults. Rollback is removing the change: an existing `[notifications]` table would then be an unknown key, which is tolerated on a normal start.

## Open Questions

- Whether the throttle interval should become a setting. It is a constant here (10 seconds); promoting it later does not change the specs.
