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
`@ ● alice`, not replacing the `@`. The glyph says what the room is and the dot says what the person is doing; merging them would hide the kind and make a DM with unknown status look like another kind. Cost: two more columns per DM row. The placeholder for an unknown status is as wide as the dot (like the unread marker), so names stay aligned.

### One map on `App`, keyed by username
`App.presence: HashMap<String, Status>`, where `Status` is `Online | Away | Busy | Offline`. Absent means unknown. DMs are named by the other user's username already (see the rooms spec), so no id mapping is needed for the sidebar. Alternative: store the status on `Room`. Rejected: the same user would later appear in message authors and autocomplete, and a room-bound field cannot serve them.

### Unknown stays unknown
A status string the client does not recognise maps to no entry, not to `Offline`. A wrong "offline" is worse than no dot, and it keeps the design safe if the server adds a status.

### Drop statuses on disconnect
While disconnected no updates arrive, so any dot would silently go stale. On connection loss the map is cleared, and the reconnect refetches (the same moment every room is subscribed again). Alternative: keep the old dots. Rejected: it shows confident wrong data exactly when the user's connection is bad.

### Initial fetch by REST, live updates by stream
One REST call for the usernames of the open DMs seeds the map; the stream keeps it current. The stream does not replay current state, so the fetch is needed. Subscribing to every user is not needed: the handler ignores a change for a username that has no DM.

### Which stream: decided by a spike, task 1
Rocket.Chat servers differ in how they publish presence (a dedicated user-presence stream on newer servers, `stream-notify-logged` `user-status` on older ones), and in the REST endpoint for the initial fetch. This is recorded from memory, not verified. The user runs a check against the local Docker server (8.9.1 and 9.0.0) and reports the non-secret result; this section is then updated with the stream, event shape and endpoint. Nothing else in this design depends on the answer: only `src/realtime/events.rs` and `src/api` change with it. The company server is never contacted.

### Theme: four elements and one marker
`sidebar.presence_online|away|busy|offline` for colour and a `presence` marker for the glyph, default `●`. One marker with four styles, not four markers, so the ASCII fallback is a single setting and the status is told by colour alone. Accessibility trade-off: colour is the only cue; the user can set different glyphs later if wanted.

### The switcher comes free
`room_line` is shared, so the switcher shows the dot without extra work. The switcher's width budget must account for the dot.

## Risks / Trade-offs

- [The stream differs between server versions] → the spike settles it on both local versions; if they differ, support both behind one event-mapping function.
- [`●` is ambiguous-width in some terminals and may shift rows] → the width is counted through the same helper as other markers; check by eye in kitty, and the marker is configurable.
- [Presence for many DMs is a large request] → only the users of listed DMs are asked for; chunk the request if the list is long.
- [Presence can lag the server] → accepted; it is as live as the web client.

## Open Questions

- Should `Busy` get a different glyph by default for colour-blind users? Can be answered after the first use.
