## MODIFIED Requirements

### Requirement: Author dots can be turned off
A setting (see `configuration`) SHALL turn the dots after authors, and the dots of the box of people of the mention box (see `mention-autocomplete`), on or off. While it is off, no message and no entry of the box shows a dot and no column is reserved, so every layout is exactly as it was without these dots. The setting SHALL NOT change the dots of the sidebar or the room switcher.

#### Scenario: Off
- **WHEN** author dots are turned off
- **THEN** message rows and the box of people have no dot and no reserved column, and the sidebar dots stay

#### Scenario: On
- **WHEN** author dots are on (the default)
- **THEN** message rows and the box of people draw the dots as described above
