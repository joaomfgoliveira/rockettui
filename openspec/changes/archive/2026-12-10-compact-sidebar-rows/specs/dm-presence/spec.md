# Spec Delta

## MODIFIED Requirements

### Requirement: Presence dot on direct messages
Each direct message row in the sidebar SHALL show a presence dot before the name, as in `● alice`, when the other user's status is known. A direct message row SHALL show no kind glyph. The dot SHALL be drawn by the client from the status, never taken from the server's text. Rows of other kinds (channels, groups, discussions, teams) SHALL NOT show a dot.

#### Scenario: Online DM
- **WHEN** the other user of a DM is online
- **THEN** the DM row shows the dot in the online style before the name, and no `@`

#### Scenario: Channel
- **WHEN** a room is a channel, group, discussion or team
- **THEN** its row shows no presence dot

### Requirement: Unknown status draws no dot
A DM whose status has not been received yet, or that the server gave none for, SHALL be drawn with no dot and SHALL NOT be shown as offline. The space the dot would take SHALL stay reserved on the DM row (see Dot column).

#### Scenario: Before the first answer
- **WHEN** the sidebar is first drawn and no presence has arrived
- **THEN** DM rows show no dot and their names start where they will start once the dot is there

#### Scenario: Status arrives
- **WHEN** the first status for a DM arrives
- **THEN** the dot appears and the name does not move

## REMOVED Requirements

### Requirement: Kind glyphs stay aligned
**Reason**: Only direct messages reserve the dot's column now, and a DM has no glyph, so there is nothing for the other kinds' glyphs to line up with but the dot column itself.
**Migration**: See the new requirement Dot column.

## ADDED Requirements

### Requirement: Dot column
Only direct message rows SHALL reserve the column of the presence dot. The glyph of every other kind SHALL start in the column where a DM's dot starts, in the sidebar and in the room switcher, whether or not a status is known.

#### Scenario: Mixed rows
- **WHEN** a section lists a channel and a DM with a known status
- **THEN** the channel's `#` is in the same column as the DM's dot
