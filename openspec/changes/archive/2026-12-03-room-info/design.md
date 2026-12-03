# Design

## Context

`rooms.get` is already loaded at startup (`src/api/mod.rs`), and its records carry `topic`, `description` and `announcement`, but `WireRoom` deserializes only `encrypted`, `teamMain`, `prid` and `lm`. `data::Room` holds what the sidebar needs and nothing about room info. The message pane (`src/ui/messages.rs`) draws a bordered block whose title is the room name and the threads hint, then the history inside. The app is Elm/TEA: a key resolves to an `Action`, the reducer updates `App` and may return an `Effect`, and `effect.rs` runs it and sends a result `Action` back. See proposal.md for the behavior.

## Goals / Non-Goals

**Goals:**
- Read the three fields once with the room list, and refresh them for the open room when the banner is shown.
- Draw the banner inside the pane without touching the history's scroll, cursor or unread divider logic.

**Non-Goals:**
- Subscribing to a stream for live topic changes.
- Markdown, links, or a theme element for the banner (it reuses the existing dim and label styles).
- Saving the flag in config or state.

## Decisions

**D1. Fields live on `Room` as an `Option`-free `RoomInfo`.** `data::Room` gets `info: RoomInfo { topic, description, announcement }`, each a `String` with empty meaning missing. The wire type reads them as `Option<String>` and the mapping trims and maps `None` to empty, so the UI has one rule for "leave this field out". Alternative: `Option<String>` all the way, which makes every call site test for both `None` and empty, since servers return `""` for a cleared topic.

**D2. One global flag on `App`, `room_info_shown: bool`.** Not per room: the user asked for a toggle, and a per-room map needs a place to be cleared and saved. It is never persisted, so there is no state-file change.

**D3. Refresh with a new effect, `Effect::LoadRoomInfo { room }`.** It calls `rooms.info` (`roomId` query) and answers `Action::RoomInfoLoaded { room, info }`; a failed request answers nothing, as `LoadMe` does. The result is addressed by room id and stored on that room's record, dropped if the room is gone, so a slow answer cannot paint another room's banner. The effect is returned in two places: when the flag turns on, and when a room is opened while it is on. The result overwrites `Room.info`, so the sidebar record and the banner share one copy. Alternative considered: subscribe to `stream-notify-room` `room-changed`. That needs a new subscription, a reconnect resubscribe and a parser for a payload that is not in the fixtures; a fetch on toggle gives the same freshness for the cases that matter (the user looks at the banner when they ask for it).

**D4. One banner function, used by the renderer and by the scroll math.** `ui::room_info::banner(app, width, height)` returns the banner rows (labelled, wrapped text, then a separator row), and both `ui::messages::render` and `app::messages::viewport` call it. The renderer takes that many rows off the top of the inner area and draws the history below; `viewport` subtracts the same rows from the height the scroll math uses, so the cursor never scrolls under the banner and the two cannot disagree. (Splitting only in the renderer would not do: the reducer derives the window from `viewport`, not from the drawn `Rect`.) The cap is 5 rows with the separator counted, so at most 4 text rows; it is further limited to the inner height minus a minimum of history rows (`MIN_HISTORY_ROWS`, 4), down to no banner. Texts are cut with `…` through the existing `fit_author` helper. Tests cover the pure function and render snapshots for both layouts.

**D5. Plain text path.** Texts go through `sanitize.rs` and are drawn as plain spans, never through `markdown.rs`. The redaction rule is kept the same way message bodies keep it: `RoomInfo` gets a hand-written `Debug` that prints lengths, not text, so a stray `{:?}` of a `Room` cannot leak the content (see `src/redaction.rs` for how message types do it).

**D6. Key and help.** `toggle_room_info` is added to the action list, the default `gi` binding of every preset, and the help overlay rows, the way `quote_message` was. It is a room-level action, so it is not listed in the per-message context popup.

**D7. Status message for "no info".** The status line is the existing channel for short notices (as `gR` refusals use). The flag still toggles, so that opening a room that does have info shows its banner without another press.

## Risks / Trade-offs

- [`rooms.info` shape differs between 8.9.1 and 9.0.0] → the user runs a probe against the local Docker server and the response is added as a fixture next to `fixtures/docker/rooms.json`; the wire type reads only the three fields and the mapping tolerates missing ones.
- [A banner eats rows on a small terminal] → capped at 5 rows and shrunk to keep a minimum of history rows, down to not drawn.
- [An announcement longer than the cap is cut and the rest cannot be read] → accepted for v1; an expanded view is a possible follow-up.
- [An extra request per room switch while the banner is on] → one small GET per switch the user triggers by hand, with the loaded copy shown meanwhile.
- [Room info is user-authored text, a possible secret or control sequence carrier] → sanitized and never logged, D5.
