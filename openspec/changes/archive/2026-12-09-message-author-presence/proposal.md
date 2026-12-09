# Proposal

## Why

`dm-presence` shows who is around, but only next to direct-message names. In a busy channel you see authors, not whether they are there to answer. The status of everyone the server tells us about already arrives (the one `users.presence` list and the `user-status` stream), and `dm-presence` throws all of it away except the DM partners.

## What Changes

- A presence dot after the author of each normal message, in the room pane (compact and two-line layouts), the thread pane and the search/pinned/starred results, drawn like the sidebar's (same markers, same four styles, hollow when offline).
- In the compact layout the dot sits in a column right after the author column, which every row reserves whether or not a dot shows, so dots line up and nothing moves when a status arrives. In the two-line layout it follows the author name and reserves nothing.
- A new `config.toml` setting `author_presence` (default `true`) turns the author dots off; off means no dot and no reserved column. The sidebar and switcher dots are not affected.
- The client keeps the status of every user the server reports, no longer only DM partners. The list is fetched on every room-list load and reconnect, even with no DM, and live changes for anyone update the map.
- A user the server's full list does not name is offline; before the first answer, or after a failed one, nobody has a dot.
- System messages, deleted messages and unsent (own, pending) messages show no dot; the placeholder author `unknown` shows none either.
- **BREAKING** (spec only): the `dm-presence` requirements "Initial statuses", "Live updates" and "Presence is private" no longer say statuses of users without a DM are dropped.

Out of scope: mention autocomplete, member lists and search-result users (still listed unticked in the features list), and setting your own status.

## Capabilities

### New Capabilities
- `message-author-presence`: the dot after message authors, the reserved compact column, the on/off switch and which messages show a dot.

### Modified Capabilities
- `dm-presence`: keep and fetch the status of every user the server reports, not only DM users; offline for users missing from a full list.
- `theme`: the existing `sidebar.presence_*` elements and `presence` / `presence_offline` markers also style the dot after message authors.
- `configuration`: the new `author_presence` boolean setting.

## Impact

- `src/app/presence.rs`: keep everyone, remember whether the list was full, a lookup `status_of_user`; request without needing a DM.
- `src/api/map.rs`, `src/effect.rs`, `src/action.rs`, `src/app/update.rs`: the answer carries the full flag and every listed user; the stream handler keeps changes for anyone.
- `src/ui/wrap.rs` (`RowCtx`, `render_rows`, `body_width`), `src/app/mod.rs` (`row_ctx`): the dot and its reserved column, counted in the body width so the reducer's row model and the renderer agree.
- `src/config/settings.rs`, `README.md`: the `author_presence` setting, its parsing and its documentation.
- `src/config/theme.rs`: one shared helper for the dot slot width (sidebar and messages).
- Most compact message snapshots change by the reserved column (the marker width, 1 by default); `dev/` probe and local Docker server are unchanged.
- Memory: one small map entry per non-offline user on the server (the list holds only those).
