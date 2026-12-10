# Spec Delta

## MODIFIED Requirements

### Requirement: Sidebar sections
The sidebar SHALL group rooms into Unread, Folders and the rest, with the rest ordered by most recent activity. Folders SHALL be Favorites (favorited rooms without a category) followed by the user's custom categories. Empty folders SHALL be omitted, and Folders SHALL fold and unfold. A room that is unread appears in Unread rather than in its folder. The Unread section SHALL keep the same order whether or not its rooms have mentions.

#### Scenario: Unread room
- **WHEN** a subscription has unread messages
- **THEN** the room is shown in Unread with its unread count after the name, and with the unread marker when the theme sets one

#### Scenario: Mentions do not reorder
- **WHEN** a room in Unread gains a mention
- **THEN** it keeps its place in the section and only its badge changes

## ADDED Requirements

### Requirement: Room row layout
A room row SHALL show its kind glyph followed by one space, then the name (`# general`); a direct message SHALL show no glyph (see `dm-presence`). Rooms under Unread and Recent SHALL start one space in, and rooms inside a folder two. The built-in unread marker SHALL be empty, so an unread room is told by its count and style; `markers.unread` SHALL still set one.

#### Scenario: Channel
- **WHEN** the sidebar lists the channel `general`
- **THEN** its row reads `# general`

#### Scenario: Indent
- **WHEN** a room is listed under Unread and another inside a folder
- **THEN** the second starts one column to the right of the first

#### Scenario: Theme sets an unread marker
- **WHEN** `theme.toml` sets `markers.unread` to `!! `
- **THEN** unread rows start with `!! `
