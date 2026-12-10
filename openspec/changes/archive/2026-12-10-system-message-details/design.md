# Design

## Context

`kind_and_body` in `src/api/map.rs` maps a system `t` to a fixed one-liner; `au`/`ru` already append `msg`. History, realtime, thread and send paths all go through `map::message`, so one change covers them. See proposal.md.

## Goals / Non-Goals

**Goals:** show the new value for topic, announcement, description, rename and privacy; show clears; keep one row's worth of text.

**Non-Goals:** the old value, archive/unarchive, role changes, and updating the room-info banner (it has its own refresh path).

## Decisions

- **Texts**: `room_changed_topic|announcement|description` give `* changed the <thing> to: <value>`, or `* cleared the <thing>` when `msg` is blank. `r` gives `* renamed the room to <name>`. `room_changed_privacy` gives `* changed the room to <value>` (the server sends `Private`/`Public` in `msg`). `room_changed_avatar` gives `* changed the room avatar`. A blank `msg` on `r` or privacy falls back to the old text.
- **Flattening**: split on whitespace and rejoin with single spaces, so a multi-line description stays a single-line body. Control characters are already handled by the existing sanitizing of bodies.
- **No truncation**: the row wraps, as every body does.

## Risks / Trade-offs

- The privacy value is the server's own word, not localized by us; shown as sent.
- A long announcement makes a tall system row. Accepted; it is what the user asked to see.
