# Design

## Context

The box of people is drawn by `ui::mention_box::entry_line`: a marker (`> ` for the selected entry), the name in the style of its kind padded to the widest name of all the entries (`name_col`, so the column does not move while the list scrolls), two blanks, then the real name dimmed. An `Entry` has a kind (`Person`, `Group` for `@here` and `@all`, `Room`), the sanitized name and an optional real name. For a person the name is the username, which is the key of `app.presence`. The map already holds everyone's status, is cleared on a disconnect, and `Theme::presence_cell(status, blank)` draws the dot and its padding, `Theme::presence_width()` gives the cell's width. Both are used by the sidebar and by the message rows.

## Goals / Non-Goals

**Goals:**
- The same dot, markers, styles and setting as the message authors, in the box of people.
- No movement when a status arrives, no change to the entries, order or selection.

**Non-Goals:**
- A member list screen (does not exist; separate feature).
- Search results (already covered through the shared message rows).
- A new setting, theme element or marker.

## Decisions

**A dot cell between the name column and the real name.** The line becomes `mark name<pad to name_col> ␣ cell real`, where the cell is `presence_cell` (the wider marker plus a space). With the default markers the real name moves one column right compared with before (the gap grows from 2 to 3). A person's status is `app.presence.get(&entry.name)`; `Group` and `Room` entries get a blank cell or none (below). Placement matches the author dots, which the user chose to sit after the name.

**Which entries reserve the cell.** Every entry of the box of people (`Person` and `Group`), so `@here`, `@all` and unknown people keep the real names of the others aligned. The box of rooms has none: the cell is reserved only when the box's sigil is `@`, which `mention::view` already tells. Dots show only for `Person` entries with a known status.

**Setting.** `author_presence` (existing) switches the dots: off means no cell, so the line is built exactly as before this change. Reusing it was the user's choice; the setting's description in `configuration` and `message-author-presence` is widened to say so. The sidebar and the switcher remain outside it.

**Narrow boxes.** `entry_line` takes the cell only when `room >= name_col + 1 + cell_width`, the room being the width left after the marker. Below that the line is drawn as without dots, so the existing truncation of long names and real names (`fit_author`) is untouched. The check is per box (all entries share it), not per entry, so alignment never differs between rows.

**The selected entry.** It is reversed as a whole; the dot span keeps its status style and adds no `REVERSED`, so the dot is not turned into a block of colour and stays readable. The padding spans in the cell are drawn in the selected row's style so the reversed bar has no hole.

**Live updates.** The box already redraws from `app` on every frame, and `mention::view` is built from members and history, not from presence, so a status change does not touch the entries or the selection. A test locks this in.

## Risks / Trade-offs

- **Real names move one column** compared with today. Mitigation: it is the price of a reserved cell, as for the message authors; the setting restores the old layout exactly, and a test compares the two.
- **Wide custom markers** (up to 4 columns) make the cell wider and the narrow-box rule kick in earlier. Mitigation: that rule and a test with a 4-column marker.
- **A hostile or odd name** never gets a dot lookup problem: the name was made safe before it reached the entry, and an unknown name simply has no status.
- **Names the history offers when the member list is unknown** are plain usernames too, so they get dots the same way.

## Migration Plan

None: no config key, state or request is added. The setting's documentation is reworded.

## Open Questions

- None open: the placement (after the name, aligned) and the setting (reuse `author_presence`) were decided with the user.
