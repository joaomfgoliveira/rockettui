# clipboard-image-paste Specification

## Purpose

Lets the user put an image from the system clipboard into the draft from the keyboard, shown as a chip, so it can be sent with the message.

## Requirements

### Requirement: Paste an image from the clipboard
The `paste_clipboard` action, bound by default to `<C-v>` in Insert mode and `p` in Normal mode with the input bar focused, SHALL read the system clipboard. When it holds an image, the draft SHALL receive an `[Image #N]` chip at the cursor, where N is the next number in the draft starting at 1. In Normal mode `p` SHALL NOT change the mode. The key SHALL be rebindable.

#### Scenario: Image on the clipboard
- **WHEN** the clipboard holds a PNG and the user presses `<C-v>` in Insert mode
- **THEN** the draft shows `[Image #1]` at the cursor and the cursor is after it

#### Scenario: Second image
- **WHEN** the draft already holds `[Image #1]` and the user pastes another image
- **THEN** the draft shows `[Image #2]` as well

### Requirement: Text paste is the fallback
When the clipboard holds no image, `<C-v>` in Insert mode SHALL paste the clipboard text exactly as a terminal paste does. `p` in Normal mode SHALL show the status message "No image on the clipboard" and change nothing.

#### Scenario: Text on the clipboard
- **WHEN** the clipboard holds only text and the user presses `<C-v>` in Insert mode
- **THEN** the text is inserted as a paste and no chip is added

### Requirement: Chips are single units
A chip SHALL be one unit of the draft: cursor motions step over it whole, and one delete (backspace, delete, word delete) next to it SHALL remove it whole and its image with it. Typing SHALL NOT be able to produce or split a chip. Removing a chip SHALL NOT renumber the others.

#### Scenario: Delete a chip
- **WHEN** the cursor is just after `[Image #1]` and the user presses backspace
- **THEN** the chip and its image are gone from the draft

#### Scenario: Typed lookalike
- **WHEN** the user types the characters `[Image #1]`
- **THEN** they are plain text and send as text

### Requirement: Chips belong to the draft
Images SHALL live with the draft in memory only: switching room or thread SHALL keep and restore them with the draft text, and clearing the draft SHALL drop them. Images SHALL NOT be written to disk by rockettui.

#### Scenario: Switch room
- **WHEN** the draft holds a chip and the user opens another room and comes back
- **THEN** the draft still holds the chip

### Requirement: Clipboard tool and limits
The clipboard SHALL be read by the external tool for the session type: `wl-paste` under Wayland, `xclip` under X11. A missing tool SHALL show a status message naming the tool to install. An image over the size cap SHALL be refused with a status message and no chip added. No image bytes SHALL be logged or printed, and the `Debug` of every type that holds them SHALL print lengths only.

#### Scenario: Tool missing
- **WHEN** the user pastes and `wl-paste` is not installed
- **THEN** the status bar says to install `wl-clipboard` and the draft is unchanged

#### Scenario: Too large
- **WHEN** the clipboard image is larger than the cap
- **THEN** the status bar says it is too large and no chip is added
