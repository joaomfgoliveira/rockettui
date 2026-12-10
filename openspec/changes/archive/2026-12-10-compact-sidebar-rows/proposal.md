# Proposal

## Why

Sidebar rows were wide and uneven: every row reserved a column for the presence dot, a `*` marker sat in front of unread rooms, and a DM showed both a dot and an `@`. On a narrow sidebar the names started far from the edge.

## What Changes

- A kind glyph is followed by a space (`# general`) instead of running into the name.
- A direct message has no kind glyph: it shows its presence dot and the name (`● alice`). Only direct messages reserve the dot's column, so the glyphs of the other kinds start where a DM's dot does.
- The built-in unread marker is empty; an unread room is told by its count, its style and its place under Unread. A theme can still set `markers.unread`.
- Rooms under Unread and Recent start one space in; rooms inside a folder start two.

## Capabilities

### New Capabilities

### Modified Capabilities
- `dm-presence`: the dot is followed by the name with no glyph, the column is reserved by DM rows only, and the "kind glyphs stay aligned" rule is replaced.
- `rooms`: a requirement for the layout of a room row, and the unread scenario no longer promises a marker.

## Impact

`src/ui/sidebar.rs` (`kind_glyph`, `row_item`, `room_line`), the default of `markers.unread` in `src/config/theme.rs`, a test line in `src/ui/switcher.rs`, and the snapshots that draw the sidebar. No keymap, action or config key changes.
