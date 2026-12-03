# Proposal

## Why

Rocket.Chat users answer a message in the channel by quoting it. The quoted message is drawn above the reply, so the conversation stays readable without opening a thread. rockettui has thread replies (`gR`) but no quote: a quote someone else sends shows up as a plain message with the quoted part missing, and the user cannot quote back from the keyboard.

## What Changes

- **Read side.** A message that carries a quote attachment (`message_link`, `author_name`, `text`) is drawn with the quoted author and text as a quote block above its own body, in both layouts, in the main flow and in the thread pane. A message without one, or with an attachment missing those fields, is drawn as before.
- **Send side.** `gq` in Normal mode (action `quote_message`) quotes the message under the cursor. The input bar title shows `quoting @user`, `<C-q>` in Insert mode (action `cancel_quote`) drops the quote, and `Enter` sends the draft text with the permalink of the quoted message in front of it, which the user never sees in the draft. The quote belongs to its draft: the room's input or one thread's reply, kept in memory only and cleared after the send.
- **Where it works.** From the main flow and from the thread pane. Refused with a status message on a system message, a deleted message and in an encrypted room, as `gR` does.
- **How a quote is stored.** Measured on 8.9.1: the server builds the quote attachment itself when the message text starts with `[ ](permalink)` and the permalink starts with the server's `Site_Url` setting. The client sends that prefix, hides it from the user, and reads the quote back as an attachment. A link on another host, or an attachment sent by the client, is ignored or emptied by the server.
- Out of scope: jumping to the quoted message, quoting several messages at once, quoting in encrypted rooms.

## Capabilities

### New Capabilities
- `message-quote`: drawing the quote of a message, quoting a message from the keyboard, the pending quote of a draft and how it is sent.

### Modified Capabilities
- `keymap`: two new bindable actions, `quote_message` (`gq` in Normal mode) and `cancel_quote` (`<C-q>` in Insert mode), in every preset.
- `context-help`: the context popup lists the quote action on a message it can quote.

## Impact

- `src/api/wire.rs`, `src/api/map.rs`, `src/data/mod.rs`: read the quote attachment fields and keep them on `Message`; never printed or logged.
- `src/app/send.rs`, `src/app/mod.rs`, `src/app/edit.rs`, `src/api/mod.rs`: a pending quote per draft, the permalink prefix added on send, hidden on display and kept on edit, and the server's `Site_Url` read once per connection.
- `src/ui/messages.rs`, `src/ui/thread.rs`, `src/ui/input.rs`: the quote block and the input bar title.
- `src/config/keymap.rs`, `src/action.rs`, `src/app/context.rs`, `src/app/help.rs`: the two actions and their help rows.
- `dev/probe_quote.py` already exists as the probe behind these findings.
- Features list in the Obsidian vault is updated when the change is archived.
