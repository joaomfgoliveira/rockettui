# Proposal

## Why

The sidebar lists direct messages by username, but gives no hint whether that person is around. The web client shows a coloured dot next to each DM. Knowing at a glance who is online decides whether to write now or leave a message, and it is the cheapest first step to presence everywhere else (message authors, mention autocomplete) because it needs the smallest set of users.

## What Changes

- Show a presence dot for each direct message in the sidebar (online, away, busy, offline), coloured by the theme.
- Seed the statuses of the DM users from the server when the room list loads, and keep them current from the server's live presence stream, including after a reconnect.
- Draw no marker for a DM whose status is not known yet (before the first answer, or when the server gives none), rather than showing it offline.
- Show the dot only, not the custom status text.
- Add theme elements and a marker string for the dot, so the glyph and colours can be restyled and fall back to ASCII.
- The room switcher draws the same row as the sidebar, so it shows the dot too.

Out of scope for this change (tracked in the features doc): presence next to message authors, in mention autocomplete, member lists and search results; setting your own presence; custom status text.

## Capabilities

### New Capabilities
- `dm-presence`: which presence status a direct message shows in the sidebar, where it comes from (initial fetch and live stream), what is shown while it is unknown, and that it is never logged.

### Modified Capabilities
- `theme`: new presence style elements and a presence marker string, following the existing marker rules (sanitized, width-capped).

## Impact

- `src/api` (presence request and wire type), `src/realtime` (subscribe to and map the presence stream), `src/action.rs` and `src/app` (a presence map on `App`, one new `Action`, reducer arm), `src/ui/sidebar.rs` (`room_line`, shared with the switcher), `src/config/theme.rs` (new keys and marker).
- No new dependencies expected.
- Which stream carries presence depends on the server version; the design settles this after a check against the local Docker server (8.9.1 and 9.0.0), never the company server.
- Usernames and statuses are private data: nothing here logs them.
