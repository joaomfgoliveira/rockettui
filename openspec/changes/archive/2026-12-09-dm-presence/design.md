# Design

## Context

DMs are listed by `room_line` in `src/ui/sidebar.rs`, which the room switcher shares. Realtime subscribes to `stream-room-messages`, `stream-notify-user` and `stream-notify-room` (`src/realtime/events.rs`); there is no presence data anywhere in `App` today. The app is Elm/TEA: one `App`, one `Action` enum, one reducer. See proposal.md for motivation and scope.

## Goals / Non-Goals

**Goals:**
- A dot per DM, kept current live, restyleable through the theme.
- A shape that message authors and mention autocomplete can reuse later: one presence map on `App`, keyed by username.

**Non-Goals:**
- Presence for users outside the DM list, custom status text, setting your own presence.

## Decisions

### Where the dot goes: between the kind glyph and the name
`● @alice` (and `  @alice` while unknown), before the glyph and not replacing the `@`, as the author asked. The glyph says what the room is and the dot says what the person is doing; merging them would hide the kind. Every room row reserves the dot's column, not only DM rows, so the glyphs of all kinds line up (a first version reserved it for DMs only and pushed their glyph two columns right of the `#` and `+` of the rows around them). Cost: two columns of every row. The room switcher shares the row, so it gets the same. The placeholder for an unknown status is as wide as the dot (like the unread marker), so names stay aligned.

### One map on `App`, keyed by username
`App.presence: HashMap<String, Status>`, where `Status` is `Online | Away | Busy | Offline`. Absent means unknown. DMs are named by the other user's username already (see the rooms spec), so no id mapping is needed for the sidebar. Alternative: store the status on `Room`. Rejected: the same user would later appear in message authors and autocomplete, and a room-bound field cannot serve them.

### Unknown stays unknown
A status string the client does not recognise maps to no entry, not to `Offline`. A wrong "offline" is worse than no dot, and it keeps the design safe if the server adds a status.

### Drop statuses on disconnect
While disconnected no updates arrive, so any dot would silently go stale. On connection loss the map is cleared, and the reconnect refetches (the same moment every room is subscribed again). Alternative: keep the old dots. Rejected: it shows confident wrong data exactly when the user's connection is bad.

### Initial fetch by REST, live updates by stream
One REST call seeds the map; the stream keeps it current. The stream does not replay current state, so the fetch is needed. The handler ignores a change for a username that has no DM.

### Which API: measured on 8.9.1 (task 1.1)
`dev/probe_presence.py` against the local 8.9.1 server found:
- **Initial statuses: `GET users.presence`** with no parameters answers `{users, full, success}`; each user has `_id`, `name`, `status`, `username`, `utcOffset`. It lists only users who are **not offline**, so a user it does not list is offline when `full` is true. `?ids=<id>` filters (one id measured; several ids were not). One request, usernames in the answer, nothing to map; the answer is cut down to the users of the listed DMs and the rest is dropped at once. Rejected: `users.getStatus?userId=` once per DM (explicit, but one request per DM and it needs each partner's id, which the client does not hold today).
- **Live updates: `stream-notify-logged`, event `user-status`**, subscribed once with `["user-status", false]`. The argument is a list that starts `[userId, username, code, statusText, ...]`. It is a broadcast of every user's changes; the handler drops everyone who has no DM. Rejected: `stream-user-presence`, which works too but needs a subscription with the partners' user ids (`{added: [...], removed: [...]}`) and re-subscribing when the DM list changes. Its event is the same data, with the user id as the event name.
- **Status code:** `0` offline, `1` online were measured. `2` away and `3` busy follow Rocket.Chat's own mapping but were **not measured**: in the probe alice had no live connection, so the server computed away, busy and offline all as `0`. An unknown code is ignored (unknown, not offline). The extended probe (D4/D5) pairs each code with the word REST reports; run it, or check at task 5.1.
- **`full`:** only its type was measured. Absence means offline only when `full` is `true`; with anything else the listed users are set and nobody is inferred offline.
- 9.0.0 could not be measured here (that stack would not start); the company server's version is unknown. Both API pieces are old and the handler tolerates a different shape by doing nothing.

### Theme: four elements and two markers
`sidebar.presence_online|away|busy|offline` for colour, and two glyphs: `presence` (`●`) for online, away and busy and `presence_offline` (`○`) for offline. Offline gets its own glyph so it is told apart without colour, which also makes it recede like the web client's grey dot. Away and busy still differ from online by colour alone; a glyph for each can be added later if wanted.

### The switcher comes free
`room_line` is shared, so the switcher shows the dot without extra work. The switcher's width budget must account for the dot.

## Risks / Trade-offs

- [The stream differs between server versions] → the spike settles it on both local versions; if they differ, support both behind one event-mapping function.
- [`●` and `○` are ambiguous-width in some terminals and may shift rows] → the width is counted through the same helper as other markers; check by eye in kitty, and both markers are configurable.
- [Presence for many DMs is a large request] → only the users of listed DMs are asked for; chunk the request if the list is long.
- [Presence can lag the server] → accepted; it is as live as the web client.

## Open Questions

- Should away and busy get their own glyphs too, for colour-blind users? Can be answered after the first use.
