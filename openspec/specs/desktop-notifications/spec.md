# desktop-notifications Specification

## Purpose

Lets the user know about messages that matter while rockettui is not in front of them, by raising desktop notifications for the kinds of message the user chose.

## Requirements

### Requirement: Notification kinds
A live message SHALL have exactly one kind: `mention` when it names the user, else `group_mention` when it addresses `@all` or `@here`, else `thread` when it is a reply in a thread the user follows, else `direct` when it is in a direct message, else `channel`. A reply in a thread the user does not follow, and that names no one, SHALL have no kind and raise nothing.

#### Scenario: A DM that names the user
- **WHEN** a message in a DM contains `@` followed by the user's name
- **THEN** its kind is `mention`, not `direct`

#### Scenario: An at-all in a channel
- **WHEN** a message in a joined channel contains `@all`
- **THEN** its kind is `group_mention`, not `channel`

#### Scenario: Reply in a thread the user does not follow
- **WHEN** a reply arrives in a thread the user does not follow, in a channel or a DM, and it names no one
- **THEN** it raises no notification, whatever `events` holds

#### Scenario: Mention in a thread the user does not follow
- **WHEN** a reply in a thread the user does not follow names the user
- **THEN** its kind is `mention`

#### Scenario: Plain channel message
- **WHEN** a message in a joined channel names nobody and is not a followed-thread reply
- **THEN** its kind is `channel`

### Requirement: Chosen kinds raise a notification
A live message SHALL raise one desktop notification when notifications are enabled and its kind is in the configured `events`. The default `events` SHALL be `direct` and `mention`. The value `all` SHALL stand for every kind, including kinds added later. A message whose kind is not chosen SHALL raise nothing.

#### Scenario: Default kinds
- **WHEN** `events` is not set and a DM arrives
- **THEN** one notification is raised

#### Scenario: Kind not chosen
- **WHEN** `events` is not set and a plain channel message arrives
- **THEN** no notification is raised

#### Scenario: All kinds
- **WHEN** `events = ["all"]` and a plain channel message arrives in an unmuted room
- **THEN** one notification is raised

#### Scenario: Disabled
- **WHEN** `enabled = false` and a message of a chosen kind arrives
- **THEN** no notification is raised

### Requirement: Server preferences are respected
A message of kind `channel` or `thread` SHALL NOT raise a notification in a room the server mutes for the user, or whose server notification level excludes it. Kinds `direct`, `mention` and `group_mention` SHALL follow the chosen kinds only.

#### Scenario: Muted channel
- **WHEN** `events = ["all"]` and a plain message arrives in a room the server mutes for the user
- **THEN** no notification is raised

#### Scenario: Mention in a muted channel
- **WHEN** `events` includes `mention` and a message naming the user arrives in a muted room
- **THEN** one notification is raised

### Requirement: Messages the user already sees are silent
A message SHALL NOT raise a notification when the user wrote it, or when it arrives in the open room while the terminal has focus, unless `when_focused` is `true`. The terminal SHALL be assumed to have focus from the start, until it reports that it lost it. A terminal that never reports focus is therefore treated as focused.

#### Scenario: Own message
- **WHEN** a message written by the user arrives through the stream
- **THEN** no notification is raised

#### Scenario: Open room with focus
- **WHEN** a mention arrives in the open room and the terminal has focus
- **THEN** no notification is raised

#### Scenario: Open room without focus
- **WHEN** a mention arrives in the open room and the terminal has lost focus
- **THEN** one notification is raised

#### Scenario: Focus override
- **WHEN** `when_focused = true` and a mention arrives in the open room while the terminal has focus
- **THEN** one notification is raised

#### Scenario: Just started
- **WHEN** the app has just started, the terminal has reported no focus event, and a mention arrives in the open room
- **THEN** no notification is raised

#### Scenario: Focus regained
- **WHEN** the terminal lost focus, then regained it, and a mention arrives in the open room
- **THEN** no notification is raised

### Requirement: Updates of a message are silent
Only a message seen for the first time SHALL raise a notification. A live update of a message that already arrived (an edit, a reaction, a new reply count on a thread parent, or a second delivery of a message the room holds) SHALL raise nothing.

#### Scenario: Edit
- **WHEN** a message that notified is edited and the edit arrives through the stream
- **THEN** no further notification is raised

#### Scenario: Reaction
- **WHEN** someone reacts to a message and the update arrives through the stream
- **THEN** no notification is raised

#### Scenario: Duplicate delivery
- **WHEN** the same message id arrives twice
- **THEN** at most one notification is raised

### Requirement: Burst throttling
Notifications SHALL be throttled per room: after one is raised for a room, further notifications for that room SHALL be held back for a fixed interval, and a room's throttle SHALL NOT affect any other room.

#### Scenario: A burst
- **WHEN** ten qualifying messages arrive in one room within the interval
- **THEN** one notification is raised

#### Scenario: Two rooms
- **WHEN** qualifying messages arrive in two rooms within the interval
- **THEN** each room raises one notification

### Requirement: Notification content
A notification SHALL carry the author and the room as its title, except with `body = "none"`, which SHALL show a fixed title and text that name nothing. Its body SHALL follow the configured `body`: `none` a fixed text, `sender` a short line saying why it was raised (such as that the user was mentioned), and `full` the message text, sanitized like a message body and cut to a bounded length. The default SHALL be `sender`.

#### Scenario: Sender body
- **WHEN** `body = "sender"` and a mention arrives
- **THEN** the notification says who wrote it and where, and that the user was mentioned, without the message text

#### Scenario: Full body
- **WHEN** `body = "full"` and a mention arrives
- **THEN** the notification body is the message text, with control characters removed

#### Scenario: Long text
- **WHEN** `body = "full"` and the message is longer than the bound
- **THEN** the body is cut at the bound and ends with an ellipsis

#### Scenario: No body
- **WHEN** `body = "none"`
- **THEN** the notification shows a fixed text only

### Requirement: Delivery failure is not fatal
When the desktop notification service is missing or refuses a notification, the app SHALL keep running and SHALL tell the user once per session in the status line. It SHALL NOT retry in a loop.

#### Scenario: Service missing
- **WHEN** no notification service is available and a notification is due
- **THEN** the status line says so once, and later notifications are dropped silently

### Requirement: Notifications never leak content into logs
The message text, the author and the room name SHALL NOT be logged, and SHALL NOT appear in any error or `Debug` output, whatever the `body` setting is.

#### Scenario: Delivery fails with full body
- **WHEN** `body = "full"` and delivery fails
- **THEN** the status line and any error text name the failure class only, not the message
