# Design

## Context

See `proposal.md` for the why. Facts from `dev/probe_quote.py` on the 8.9.1 dev server (output keys and flags only, no texts):

- A message sent as `[ ](permalink) text` becomes a quote **only when the permalink starts with the server's `Site_Url`**. Then the stored message has one attachment with the keys `attachments`, `author_icon`, `author_name`, `md`, `message_link`, `text`, `ts`. With a link on another host (the address the client connects to, when it differs from `Site_Url`), the text is stored as plain text and there is no attachment.
- It works the same with `tmid`, so a quote from the thread pane needs nothing extra. `chat.update` with the link kept keeps the quote.
- `chat.sendMessage` with a hand-built `attachments` entry answers 200 but the server empties the array. A client cannot send the attachment itself.
- On the dev server `Site_Url` is not the host the client connects to, so the client must not use its own `server_url` for the link.

Existing code this builds on:

- `Message` already carries `attachments`, `tmid`, `refs`; `src/api/map.rs` maps `WireAttach`. Draft text lives in `InputBuffer`, keyed by `DraftKey { room, thread }` in `App.drafts`, with the live one in `App.input` and `InputTarget` choosing room or thread.
- A send is `Effect::SendMessage { room, id, text: SendText, reconcile, tmid, tshow }` answered by `MessageSent` or `SendFailed`; `SendText` redacts its `Debug`.
- The thread reply is the model to follow: its own draft, its own title in the input bar, refusal on system and deleted messages and encrypted rooms.

## Goals / Non-Goals

**Goals:**
- Read side that works whatever the send mechanism turns out to be.
- A quote as part of the draft, so every existing draft rule (per room, per thread, memory only, quit warning) applies without a second mechanism.
- Nothing about a quote in logs, `Debug` or errors.

**Non-Goals:**
- Jumping to the quoted message, several quotes on one message, quoting in encrypted rooms.
- Rebuilding the quoted message from its permalink: the read side draws only what the attachment carries.
- A new theme element: the quote rows reuse the existing quote style of block markdown.

## Decisions

**1. The send is the text with a permalink prefix.** `[ ](permalink) text` through the same `chat.sendMessage` call as any message, with `tmid` when the draft is a thread reply. The permalink is `<Site_Url>/<kind>/<room>?msg=<id>`, where the path kind and room come from the quoted message's room (`channel`, `group` or `direct`, as the web UI builds it). No attachment is sent and no new endpoint is needed. Alternative rejected: sending the attachment ourselves (the server empties it) or a DDP method (not needed).

**2. `Site_Url` is read from the server, not from the config.** Measured on 8.9.1 (Q10): `Site_Url` is a public setting a normal user can read, but `settings.public` ignores a filter on `_id` and pages at 100, so the client reads the list page by page until the setting shows up (four pages on the dev server, at most twenty are read). It asks the first time the user quotes and keeps the answer in memory for the session; a failed answer is asked again at the next quote. If it cannot be had, quoting says so and nothing is sent. Using `server_url` as a fallback is rejected: on the dev server it sends a link the server does not recognise, and the message would silently turn into plain text with a stray link.

**3. A pending quote is a field of the draft, not an `InputTarget`.** `InputTarget` says where a draft goes (room or thread); a quote only adds a prefix to what goes there. The quote is kept next to the draft text under the same `DraftKey`, moves with it on the same switches and is cleared with the take of the text on send. Alternative: a new `InputTarget::Quote`. Rejected: it would multiply with the thread target and need its own switching rules.

**4. What the pending quote holds.** The quoted message's room and id (for the permalink) and its author and text (for the optimistic row and the input bar title). A small `Quote` type whose `Debug` prints only lengths, used on `Message` and in the draft; `SendText` stays the only way text reaches an `Effect`. The optimistic row has `body` = the user's text and the `Quote` set, so it draws like the server's copy; the text that goes to the server is the prefix plus the body, built when the effect is made.

**5. Read side.** `WireAttach` gains `message_link`, `author_name` and `text`; `map` keeps a `Quote` on `Message` only when the link and the text are both present, and removes the leading `[ ](<same link>) ` from `body` so the body is the user's own text. Drawing adds rows above the body in `ui/messages.rs` with the quote style of block markdown and a plain-text marker, cut at three rows by the same wrapping helper used for bodies. Quote rows count in the message height like any other row, so `msg_views` and scrolling need no special case. Link opening works on the stripped body, so the quote link is not listed.

**6. Edit.** The edit input is the stripped body. Saving sends the same prefix in front of the new text with `chat.update`, which keeps the quote (Q9d). Dropping the link is not offered, so no edit can remove a quote by accident. Removing a quote is not part of this change.

**7. Keys.** `quote_message` (`gq`, Normal) and `cancel_quote` (`<C-q>`, Insert) are new action names, so nothing existing is renamed. The context popup and the help overlay list them from the live keymap, as for the other actions.

## Risks / Trade-offs

- [The server may recognise the link differently on 9.0.0 or on the company server, for example a proxy changes `Site_Url`] → The probe is run on 9.0.0 (task 1.2); the text of a quote that was not recognised would show a stray link, so a send whose answer has no quote attachment sets a status message.
- [Reading `Site_Url` takes a few requests, because the endpoint cannot filter] → Once per session, on the first quote, bounded at twenty pages.
- [A quote is a snapshot, so a quoted message edited or deleted later still shows its old text] → That is how the web client behaves; accepted.
- [Quote text is message content] → `Debug` prints lengths only, no logging, no error text, kept in memory only like drafts.
- [Stripping the leading link by hand could hide a real link] → Only the exact link of the message's own quote, with its following space, is removed.

## Migration Plan

No data or config migration. The two new action names are additive. Roll back by reverting the change; nothing is written to disk.
