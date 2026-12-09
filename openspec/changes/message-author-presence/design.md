# Design

## Context

`dm-presence` keeps `Presence { by_user }` and drops everything but the DM partners at both entry points (`PresenceLoaded`, `PresenceChanged`). The REST answer is cut down by `map::presence(resp, requested)`, which also makes a DM partner the server did not list offline when the list is `full`. Messages are drawn by `ui::wrap::render_rows`, the one function behind the room pane, the thread pane and the results lists; `body_width` mirrors its width arithmetic and is what the reducer's row model uses, so the two cannot disagree as long as both read the same `RowCtx`. The author is the username (`Message.author`, falling back to the literal `unknown`), which is also the key of the presence map.

## Goals / Non-Goals

**Goals:**
- A dot before every real author, aligned like the sidebar's, reusing its markers and styles.
- One map and one lookup for the sidebar, the switcher and the messages.
- No layout shift when a status arrives, and no change to row counts.

**Non-Goals:**
- Mention autocomplete, member lists, search-result users, setting one's own status.
- New theme keys, a user-facing switch to turn the dots off.
- Persisting statuses.

## Decisions

**Keep everyone, plus a `complete` flag.** `Presence` gains `complete: bool`, set from the REST answer's `full`. The new lookup `status_of_user(name)` returns the map entry, else `Offline` when `complete`, else `None`. The answer lists only non-offline users, so the map stays as small as the number of people online; nobody has to enumerate the offline ones. Both the sidebar (`status_of`) and the messages call this lookup, so the "not listed means offline" rule moves from the mapper into one place and `map::presence` loses its `requested` argument. Alternative: keep dropping non-DM users and ask per visible author. Rejected: a request per room open, and a dot that appears late.

**The effect stops carrying usernames.** `Effect::LoadPresence` becomes a unit variant and the `Usernames` newtype goes, since there is nothing to filter by. It is emitted on every `RoomsLoaded` and reconnect, DMs or not. `PresenceLoaded` carries `{ users, complete }`; `PresenceChanged` is unchanged but no longer filtered by `has_dm`. A load replaces the map; a disconnect clears it and the flag.

**The dot slot is one theme helper.** `Theme::presence_slot()` is `max(width(presence), width(presence_offline)) + 1`, today computed inline in `ui::sidebar::room_line`. The sidebar and `wrap` both call it, so the two cannot drift when a marker is changed to ASCII.

**Where the dot sits in the layouts.** After the author, not before (the first plan put it before and was changed after trying it).
- Compact: `time ␣ author pad ␣ dot-cell body`, where the dot cell is `Theme::presence_width()` (the wider marker plus a space) in a fixed column right after the author column, so dots line up whatever the name length. The prefix is the old one plus the marker width (one column by default), in `render_rows`, `body_width` and the hanging indent. `compact_columns` returns `(col, slot)`, the slot being 0 when the author column is dropped or the setting is off. The body keeps `MIN_BODY` at every width: the author cap is `width - (time_col + 1 + 1 + slot + MIN_BODY)`.
- Two-line: the header is `author ␣ dot ... time`. Nothing is reserved: the gap before the right-aligned time absorbs the dot and a status change moves no text. A deleted message has no dot, so its header is unchanged. The body indent stays 2.
- The thread pane uses the two-line layout; the results lists use whichever the setting says.

**The setting.** `author_presence` in `config.toml`, a boolean defaulting to `true`, parsed like `inline_images` (`reader.boolean`; a wrong type is a config error naming the key). It lives in `Settings`, is copied into `RowCtx` by `App::row_ctx`, and when off makes `author_status` return `None` and `compact_columns` return slot 0, so the layout is byte for byte what it was before. It leaves the sidebar and switcher dots alone, which are the `dm-presence` feature, and the data is still fetched (the sidebar needs it). Alternative: one switch for all dots. Not chosen: the request was for the author dots only.

**Which messages draw a dot.** `kind == Normal`, not `Unconfirmed`-styled (own pending sends), and `author != "unknown"`. The placeholder becomes a named constant in `api::map` so the check does not repeat a string literal. A real user called `unknown` loses their dot; accepted, noted in the spec as the placeholder rule. Everything else draws spaces in the reserved slot.

**`RowCtx` gets the presence.** Fields `presence: &'a Presence` and `author_presence: bool`, filled by `App::row_ctx` (the only place one is built), so the row model and the renderer read the same data. It is `Copy` like the rest. Statuses affect only spans' style and text of the slot, never a width, which is what keeps scroll and heights stable on a live change.

**Alternatives for the placement.** Before the name was tried first and dropped: it shifted every author two columns right. Colouring the name collides with the author palette.

## Risks / Trade-offs

- **Size of the list on a big server.** `users.presence` returned a handful of users on the 8.9.1 test server; the company server may list hundreds or thousands online. One call per load/reconnect, a small map, but untested at scale. Mitigation: none yet; if it is slow, ask per room instead. Check with the user's own server count, not by contacting it.
- **Snapshot churn.** Every compact message row gains the marker width after the author column, so most compact snapshots change at once and bodies rewrap one column narrower. Mitigation: do the layout change in one task and review the diffs as "one column inserted after the author" before accepting.
- **`complete` honesty.** "Not listed means offline" rests on `full` meaning "the list is complete", measured as `true` on 8.9.1 with all users listed but never against a server that paginates. Mitigation: treat a missing `full` as not complete (already the rule), and re-check in the live task.
- **Cache of rendered rows.** If any list caches `Vec<Line>` by message id, a live status change would not repaint. Mitigation: a task checks `messages.rs`, `thread.rs`, `results.rs` for such a cache and covers it with a test.
- **Privacy.** More usernames and statuses are held in memory than before. They stay in memory only, behind the existing redacting `Debug`, and are dropped on disconnect.

## Migration Plan

None for users: no config or on-disk change. The spec change is merged at archive: `dm-presence` requirements are modified, `message-author-presence` is new, and `theme` gets one added requirement.

## Open Questions

- Are the `away` and `busy` codes right? Still taken from Rocket.Chat's convention (see the archived `dm-presence` design); the live check shows them on authors too.
- Should the user's own messages show a dot? Assumed yes (the server lists us as online); easy to drop if it looks odd.
- Should one setting also turn off the sidebar dots? Assumed no; add a separate key if wanted.
