## ADDED Requirements

### Requirement: Images are drawn inline in the thread pane
When images can be shown (the same conditions as in the main flow), the thread pane SHALL draw the image attachments of its messages, the parent and the replies, under the message text with the same caption, box, sizing, reservation, failure and animation rules as in the main flow. The images of the open thread's messages SHALL be fetched like the room's, once per path and through the same cache, including replies that are not in the main flow. Placement SHALL follow the pane's own viewport and scroll, and the pane's images SHALL be freed when they leave the viewport's neighbourhood or the pane closes. The pane's rows SHALL NOT move when an image arrives.

#### Scenario: Reply with an image
- **WHEN** a thread is opened whose reply has a ready image attachment
- **THEN** the image is drawn under the reply's text inside the thread pane, with its caption above it

#### Scenario: Image arrives later
- **WHEN** the thread is opened before the image has been fetched
- **THEN** its box is reserved and drawn blank, and when the image arrives the same rows show it

#### Scenario: Reply outside the main flow
- **WHEN** a reply that is not shown in the main flow has an image
- **THEN** it is fetched once the thread is open and not before

#### Scenario: Scrolling the pane
- **WHEN** the user scrolls the thread pane so an image leaves the viewport and comes back
- **THEN** it is drawn in the same box again, and the main flow's images are not affected

#### Scenario: Closing the pane
- **WHEN** the thread pane is closed
- **THEN** its images are no longer drawn and the main flow shows its own images unchanged

#### Scenario: Terminal without images
- **WHEN** the terminal cannot show images or `inline_images` is off
- **THEN** the pane shows the caption only and nothing is fetched

### Requirement: Open the image at full size from the thread pane
`show_image` SHALL act on the message under the thread pane's cursor while the pane is focused in Normal mode, with the same behavior, notices and keys as in the main flow, and closing the overlay SHALL return to the pane with its cursor where it was.

#### Scenario: Open from the pane
- **WHEN** the thread pane is focused on a reply with a ready image and the user presses `gp`
- **THEN** the image opens in the overlay, and `Esc` returns to the pane at the same reply

#### Scenario: No image under the pane cursor
- **WHEN** the pane's cursor is on a message with no image and the user presses `gp`
- **THEN** a status notice says there is no image and nothing else changes
