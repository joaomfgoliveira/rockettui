# link-preview Specification

## Purpose

Shows what a link is about, from the title and description the Rocket.Chat server already fetched for it, under the message that holds the link, without the client contacting any other host.

## Requirements

### Requirement: Previews come from the server only
A preview SHALL be built only from the link metadata the server attaches to the message. The client SHALL NOT request any link's URL, or any image or other resource named by that metadata, to build a preview. A link the server sent no metadata for, or metadata with neither a title nor a description, SHALL have no preview and SHALL show no placeholder.

#### Scenario: Server metadata
- **WHEN** a message arrives with a link whose metadata has a title
- **THEN** a preview is drawn from that title and no request is made to the link's host

#### Scenario: No metadata
- **WHEN** a message has a link and the server sent no metadata for it
- **THEN** the message shows no preview and nothing else changes

#### Scenario: Server has previews off
- **WHEN** the server attaches no link metadata to any message
- **THEN** no preview is drawn anywhere

### Requirement: Which links have a preview
Previews SHALL be listed in the order of the message's links and de-duplicated by target as in `link-open`. Only a link that `link-open` lists, one that may be opened, SHALL have a preview. A message that is a system message or a deleted line SHALL have none.

#### Scenario: Same order as the picker
- **WHEN** a message has two links with metadata
- **THEN** their previews are drawn in the order the `gx` picker lists the links

#### Scenario: Link that cannot be opened
- **WHEN** the server sends metadata for a `javascript:` or `file:` target
- **THEN** no preview is drawn for it

#### Scenario: Same target twice
- **WHEN** a message repeats one URL
- **THEN** it has one preview

### Requirement: Compact preview
With `link_preview = "compact"`, each preview SHALL be one line under the message text: a marker, the title and the host of the link, in the preview style. The title SHALL be the server's `ogTitle`, else `twitterTitle`, `oembedTitle` or its page title, in that order; with none, only the host is shown. A line wider than the messages pane SHALL be cut with an ellipsis and SHALL NOT wrap. At most 3 compact previews SHALL be drawn for one message, then a line `+N more`.

#### Scenario: Title and host
- **WHEN** a message links to `https://example.com/post/1` whose title is `Example Post`
- **THEN** a line `> Example Post - example.com` is drawn under the message

#### Scenario: Only a description
- **WHEN** the metadata has a description but no title
- **THEN** the compact line shows the host only

#### Scenario: A site that gives only oEmbed data
- **WHEN** the metadata of a video link has an `oembedTitle` and no Open Graph or page title
- **THEN** the compact line shows that title and the host

#### Scenario: Narrow pane
- **WHEN** the line is wider than the pane
- **THEN** it is cut with an ellipsis and takes one row

#### Scenario: Many links
- **WHEN** a message has five links with metadata
- **THEN** three previews are drawn followed by `+2 more`

### Requirement: Normal preview
With `link_preview = "normal"`, each preview SHALL be a card under the message text: the quote gutter, the title in bold, the host dim, and the description wrapped to the pane width and cut at 3 lines with an ellipsis. The title SHALL be chosen as in compact mode, and the description SHALL be the `ogDescription`, else `twitterDescription` or `description`; a part the server did not send SHALL be left out. At most 3 cards SHALL be drawn for one message, then a line `+N more`.

#### Scenario: Full card
- **WHEN** the metadata has a title and a long description
- **THEN** the card shows the title, the host and the description cut at 3 lines

#### Scenario: Title only
- **WHEN** the metadata has a title and no description
- **THEN** the card has the title and the host only

#### Scenario: Many links
- **WHEN** a message has four links with metadata
- **THEN** three cards are drawn followed by `+1 more`

### Requirement: Off
With `link_preview = "off"` no preview SHALL be drawn and a message SHALL take the same rows as without the feature.

#### Scenario: Turned off
- **WHEN** the setting is `off` and a message has a link with metadata
- **THEN** the message is drawn as without the feature

### Requirement: Previews are untrusted text
Every title, host and description SHALL be sanitized like other server text before it is drawn: control characters and direction or invisible characters removed or made harmless. A title SHALL be cut at 200 characters and a description at 500 before layout. The host SHALL be taken from the link's target, never from the metadata.

#### Scenario: Hostile title
- **WHEN** a title holds an escape sequence or a right-to-left override
- **THEN** nothing of it reaches the terminal as a control or direction change

#### Scenario: Misleading host
- **WHEN** the metadata title says `github.com` and the link goes to `evil.example`
- **THEN** the host shown is `evil.example`

#### Scenario: Very long text
- **WHEN** a description is 5000 characters
- **THEN** only its first 500 are laid out, then cut at 3 lines

### Requirement: Previews follow the message
A preview SHALL belong to its message: it SHALL be redrawn from the new metadata when the message is edited live, SHALL go when the message is deleted, and SHALL take part in scrolling and in the cursor's row calculation so that the cursor never lands on a preview row of its own. A preview SHALL appear in the messages pane, in threads and in search results context wherever the message is drawn in full.

#### Scenario: Edit changes the link
- **WHEN** a message is edited and its link is replaced by another with metadata
- **THEN** the new link's preview is drawn and the old one is gone

#### Scenario: Cursor
- **WHEN** the user moves the cursor over a message with a preview
- **THEN** the cursor goes from message to message and the preview rows belong to their message

#### Scenario: In a thread
- **WHEN** a thread reply has a link with metadata
- **THEN** its preview is drawn under the reply

### Requirement: Previews are never logged
A log line, a status notice or the `Debug` output of a message or of a preview SHALL NOT hold a title, a description or a URL; `Debug` SHALL show only the number of previews.

#### Scenario: Debug output
- **WHEN** a message with previews is printed with `Debug`
- **THEN** only the number of previews is shown
