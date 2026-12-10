# Design

## Context

See proposal.md. The Polls app (sampaiodiego/rocket.chat.app-poll) sends a message whose `msg` is the question and whose `blocks` are: a section with the question (and a `finish` overflow while open), an optional context line for the close time, a divider, then per option a section with a `vote` button, a context block with the vote bar and, unless confidential, a context block with the voters. Counts are markdown text inside those context blocks, not numbers, so they are not available as data. Link previews (`link-preview`) are the nearest existing feature: a per-message list read leniently from untrusted JSON, drawn under the body.

## Goals / Non-Goals

**Goals:**
- A poll is readable in the message list: question, options, bars and voters.
- No poll-specific code: the model is a generic read-only UI Kit subset, so other apps' blocks also show.
- Same safety habits as the rest of `wire.rs`: lenient, never panics, redacted `Debug`.

**Non-Goals:**
- Voting, finishing, creating polls (follow-up changes).
- Parsing vote counts or percentages out of the context text.
- Block types beyond `section`, `context`, `divider`; images, inputs, modals.

## Decisions

- **Generic blocks, not a `Poll` type.** Drawing what the server wrote needs no knowledge of the vote-graph format, which the app can change. Alternative: parse options and counts into a `Poll` struct; rejected because the counts only exist as text and the layout would break on an app update.
- **Read in `map.rs` into `Message.blocks: Vec<AppBlock>`** (`Text(String)`, `Rule`, `Action(String)` for a button or menu label), flattened at read time so the UI never sees raw JSON. Alternative: keep the `serde_json::Value` and flatten while drawing; rejected because it re-parses on every frame.
- **Draw like previews**: rows under the body, indented under the message, dim for context and action labels. A new `ui/app_blocks.rs` owns it so `messages.rs` only gains a call.
- **Row cap of 40** with a "N more" line, like the previews cap.
- **Duplicate question** is dropped by comparing the first section's text with the body, so a poll does not repeat its question.
- **Wire format of `mrkdwn`**: accept `mrkdwn`, `mrkdown` and `plain_text` for the `text.type`, since the docs spell it two ways; any text object with a string `text` is read.
- **Fixtures**: the local Docker server has no Polls app, so a seed script posts a poll-shaped `blocks` message through `chat.postMessage`. Whether that server version accepts `blocks` from a normal user is checked first (task 1.1); if it does not, tests use fixture JSON only and the manual check waits for a real poll.

## Risks / Trade-offs

- [The real `blocks` JSON differs from the app source: `blockId`, `appId`, extra fields] → Read only `type`, `text`, `fields`, `accessory`, `elements`; ignore the rest; add a fixture captured from a real poll when one is available.
- [Vote bars are text and may use wide or emoji characters] → Same sanitising and width handling as message text.
- [Other apps send large block messages] → Row cap, and unknown blocks draw nothing.
- [A poll looks voteable but is not] → Buttons are dim labels and the spec says nothing is sent; the follow-up change adds the key.
