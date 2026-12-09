# Proposal

## Why

Typing `@` to mention someone is the moment you want to know whether they are around: a mention of someone offline is read later, a mention of someone online is answered. The box of people lists the room's members but says nothing about them, while the message list and the sidebar already show who is there, and the client already holds everyone's status.

## What Changes

- A presence dot in the box of people (the `@` box above the input bar), after the name, in one aligned column before the real name: `> alice   ● Alice Anderson`. Drawn like everywhere else (same markers, same four styles, hollow when offline).
- Every entry of the box of people reserves the dot cell, including `@here`, `@all` and people whose status is not known, so nothing moves when a status arrives. `@here` and `@all` never have a dot. The box of rooms (`#`) has no dots and no column.
- The selected entry keeps the dot's status style while the rest of its row is reversed, so the dot stays readable.
- The existing `author_presence` setting also turns these dots off; off means no dot and no reserved column, so the box is as it was.
- A status change while the box is open redraws the dots without moving the entries or the selection.
- **Not part of this change:** message search results already show author dots through the shared message rows (`message-author-presence`), so there is nothing to do there. There is no member list screen yet (the "Member list and inviting members" feature is separate), so presence there belongs to that feature.

## Capabilities

### New Capabilities

None.

### Modified Capabilities
- `mention-autocomplete`: the box of people draws a presence dot per person in a reserved column.
- `message-author-presence`: the requirement that turns the dots off now also covers the box of people.
- `configuration`: the `author_presence` setting is described as covering the box of people too.

## Impact

- `src/ui/mention_box.rs`: `entry_line` and its name-column arithmetic gain the dot cell; one lookup into `app.presence` per person entry.
- `src/config/settings.rs` (doc comment) and `README.md`: the setting's wording.
- No new state, request, setting, theme element or marker: `app.presence`, `Theme::presence_cell` and `author_presence` exist already.
- The mention box snapshots change by the reserved column.
