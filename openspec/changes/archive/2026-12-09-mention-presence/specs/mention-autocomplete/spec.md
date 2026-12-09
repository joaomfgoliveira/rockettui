## ADDED Requirements

### Requirement: Presence dot in the box of people
While author dots are on (see `configuration`), each person in the box of people SHALL show a presence dot after the name, in one column that starts after the widest name of all the entries and ends before the real name, when the person's status is known. The dot SHALL be the one the sidebar uses for the same status: the same markers and the same four styles, hollow for offline. `@here` and `@all` SHALL never show a dot. The box of rooms SHALL show no dot and have no such column.

#### Scenario: Online person
- **WHEN** `alice` is online and the box of people lists her
- **THEN** her entry reads the name, then the dot in the online style, then her real name

#### Scenario: Offline person
- **WHEN** `bob` is offline
- **THEN** his entry shows the hollow dot in the offline style

#### Scenario: Group entries
- **WHEN** the box lists `here` and `all`
- **THEN** neither has a dot

#### Scenario: Rooms
- **WHEN** the user types `#`
- **THEN** the box of rooms shows no dot and no extra column

### Requirement: The dot cell is reserved for every person
While author dots are on, every entry of the box of people, including `@here`, `@all` and people whose status is not known, SHALL reserve the cell of the dot, plus one space, so the real names line up in one column and nothing moves when a status arrives or changes. The width SHALL come from the theme's presence markers, as in the sidebar. A box too narrow for the widest name and the cell SHALL leave the cell out and be drawn as without dots.

#### Scenario: Mixed entries
- **WHEN** the box lists a person with a known status, one with none, and `here`
- **THEN** all their real names, where they have one, start in the same column

#### Scenario: Status arrives
- **WHEN** the status of a listed person arrives while the box is open
- **THEN** the dot appears and no text moves

#### Scenario: Narrow box
- **WHEN** the box is too narrow for the widest name and the dot cell
- **THEN** no dot is drawn and the entries are as they were without dots

### Requirement: The selected entry keeps the dot's style
The selected entry SHALL be reversed as before, but its dot SHALL keep the style of its status, so the status can still be told on the selected row.

#### Scenario: Selected person
- **WHEN** the selected entry is a busy person
- **THEN** the rest of the row is reversed and the dot is in the busy style

### Requirement: Live dots in the box
While the box of people is open, a status change reported by the server SHALL redraw the dot of that person without any key press, SHALL NOT change which entries are offered, their order or the selected entry, and SHALL NOT change the number of rows.

#### Scenario: Goes away while open
- **WHEN** the box is open and the server reports that a listed person is away
- **THEN** that entry's dot changes to the away style and the selection stays where it was
