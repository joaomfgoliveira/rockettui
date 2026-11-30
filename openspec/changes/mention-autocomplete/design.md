# Design

## Context

See proposal.md for motivation. What the code has today:

- **The emoji box from a colon** (`app::react`, `ui::picker`): `open_insert` runs after an `InsertChar` of `:`, checks `colon_starts_shortcode`, and sets `App.emoji_box` with `Target::Insert`. While it is `Some`, `update.rs` sends every key to `react::key`, which for the insert target runs `insert_key` (name characters are the search, movement keys move, `Enter` replaces the colon, `Esc` leaves it, anything else falls through into the draft). The box is drawn above the live input bar; `edit_input` writes into whichever bar (room, thread, edit) is live.
- **Mentions in text** (`ui::mention`): a token is `@name`, `@here`, `@all` or `#name`, styled by `Kind` from four theme elements. The draft already highlights by shape, so a typed `@bob` is coloured without any change here.
- **No people data.** The client has no `users.*` or members call. It knows the sidebar rooms (`app.rooms`), the messages loaded per room (authors) and the user's own name. A request per room kind already exists for history (`channels.history`, `groups.history`, `im.history`), chosen by `history_method`.
- **Elm shape.** One `App`, one `Action`, one reducer; I/O is an `Effect` whose answer is an `Action`. `Action::Clock(secs)` keeps `App`'s idea of the time.

## Goals / Non-Goals

**Goals:**
- Typing `@` or `#` opens a searchable box that behaves like the emoji box: same keys, same fall-through, same placement, same safety rules.
- `@` knows the whole room, without a request per keystroke.
- Each kind is drawn in the colour the user already chose for it in text.

**Non-Goals:**
- Searching people outside the open room, a setting to turn the trigger off, colouring rooms by type, presence, slash commands.

## Decisions

**1. A second box state, not a new target of the emoji box.**
`App.mention_box: Option<MentionBox>` holds the sigil kind, the search and the selection. The emoji box has a grid, categories and skin tones that mentions have none of, and its `Target` is about what happens to the choice, not what is listed. A new `app::mention` module owns the trigger, the keys and the candidates, and copies the *pattern* of `react::insert_key` (name characters search, movement keys move, `Enter` inserts, anything else falls through). `update.rs` gives the keys and the paste to it right beside the emoji box's branch, and `open_insert` for each is called from the same `InsertChar` hook; `@` and `#` never reach the emoji trigger and `:` never reaches this one, so at most one box is open. Alternative: add `Target::Mention` to `EmojiBox`. It would put a list, a different style per row and a different insertion into code written around a grid, for no shared logic beyond the key table.

**2. The trigger rule is the colon's, generalised.**
`colon_starts_shortcode(before)` becomes a shared `starts_token(before, sigil)`: the character before is not a letter or digit, is not the same sigil, and there is an even number of backticks. `@` after `bob` (an email), `@@` and `` `@ `` therefore stay plain. The colon's function keeps its name and calls the shared one, so its tests stand.

**3. Name characters, and the dot.**
The search takes letters, digits, `_` and `-`, as the emoji search does. A username may contain `.`, and a sentence may end right after a mention (`thanks @bob.`). So `.` joins the search only if the search with it still has an entry; otherwise it is an ordinary character and falls through (the box closes, the draft gets `@bob` text and the dot). This keeps `@ana.silva` working and `@bob.` from being swallowed.

**4. The member list is fetched once per room and filtered locally.**
`Effect::LoadMembers { room, kind, private }` answers with `Action::MembersLoaded { room, members }` or `Action::MembersFailed { room }`. The request is `GET channels.members`, `groups.members` or `im.members` (by `history_method`'s rule: direct message, private, else channel) with `roomId`, `count` and `offset`, paged until `MAX_MEMBERS` (a few thousand) or the reported total. The member type holds username and optional real name; its `Debug` prints counts only. Measured on the author's local Docker server for `channels.members`: the page is `{members, count, offset, total, success}` with `roomId`, `count` and `offset` as the query, and a member has `_id`, `_updatedAt`, `avatarETag`, `name`, `status` and `username` (the client keeps `username` and `name` only). A failure is `{success: false, error, errorType}`; the server also accepts `roomName`, which the client does not use. Not measured yet: the per-page limit (pages of 100 are asked for and the offset advances by what arrived, so any limit works), `groups.members` and `im.members` (assumed to share the shape) and the server version; the manual check at the end of the tasks confirms them. Alternative: `users.autocomplete` per keystroke. It finds people outside the room but needs a debounce, stale-answer handling and sends partial text to the server on every key.

**5. Cache, refresh and failure live in `App`, keyed by room.**
`App.members: HashMap<RoomId, RoomMembers>` with the list (when known), the time it was fetched (`Clock` seconds), whether a request is in flight, and the time of the last failure. Opening the box of people calls `ensure_members(room)`: no request when one is in flight, when a list is younger than the TTL (a few minutes), or when a failure is younger than the same TTL. A stale list is still offered at once and replaced when the new one arrives. Typing never requests anything: only the opening of the box does. The cache lives in memory only and is never written to disk (names are private data and a stale roster on disk would only mislead).

**6. The fallback is the history's authors.**
Until the list is known, or if it never will be (a failure, a room that forbids it), the people offered are the distinct authors of the messages loaded for that room, newest first. When the list arrives, the candidates are rebuilt and the selected entry is kept by *name*, not by index, so the box does not jump under the user's finger.

**7. Candidates, matching and order are one pure function.**
`candidates(app, kind, query) -> Vec<Entry>` is pure and unit-tested. Entries carry a `Kind` (person, group, room), the name to insert and an optional real name. Rules: drop the user's own name; add `here` and `all` for people; sanitize and drop names that are not valid mention names (so a hostile name cannot become text in the draft); match case-insensitively on username and on real name; order as the spec says (group first, then match quality, then recency in the room's history, then alphabetical; rooms by match quality, then recent activity, then name). `#` offers `app.rooms` that are not direct messages. Sorting is by a small tuple key, cheap for thousands of entries; the box shows only as many rows as fit.

**8. Colour comes from the theme that already exists.**
`ui::mention::Kind` already maps a kind to `messages.mention`, `messages.mention_group` and `messages.channel`. The box maps its entry kinds onto it, so no theme element is added and the user's `theme.toml` recolours both text and box. A real name is the same style dimmed. The selected row uses the picker's existing selected style (reverse video over the kind's style), so it stands out in any theme. Alternative: new `mention_box.*` elements. They would be user-facing vocabulary to document and keep stable, for a choice the user already made.

**9. Drawing and size.**
`ui::mention_box` draws a bordered list above the live input bar, ending at the bar's top edge, with a title (`Mention` or `Room`), a search line and up to eight rows, at a steady height while open; "no match" is a dim line. The anchoring helper of `ui::picker` is reused, not copied. It must fit the smallest supported size (title and search line at minimum).

**10. Insertion is the emoji box's, with a space rule.**
`Enter` goes through `edit_input` (so room, thread and edit bars work the same): remove the typed sigil, insert `@name` or `#name`, and add one space unless the next character is whitespace. No picks are counted (there is no "frequently used" for mentions in this change).

**11. Privacy.**
The member type, `Action::MembersLoaded` and the box state print only counts in `Debug`; an error carries no name (`MembersFailed` has only the room id, which is already treated as non-secret elsewhere). A redaction test puts a sentinel in a member's name, real name and a room name and checks every `Debug` and rendered notice. The request sends the room id and paging numbers only.

## Risks / Trade-offs

- [The members endpoints differ from what I expect on 8.9.1 or 9.0.0] -> The first task measures them on the user's local Docker server, and the design is updated before the client code depends on a shape. The fallback keeps the box working if the call is refused.
- [A room with many thousands of members] -> A cap on people read; the list may be partial, and the user can still type any name by hand. Matching is local and cheap.
- [Permissions: a user may not be allowed to list a room's members] -> That is a failed request: quiet, remembered for the TTL, and the history fallback is offered.
- [The roster goes stale during a long session] -> A few minutes' TTL and a refresh on the next opening; people who join later can still be typed by hand.
- [A username that is not a valid mention name, or hostile text] -> Sanitized and filtered before it is an entry, so the draft can only receive a plain name.
- [`.` handling surprises] -> It is the one non-obvious rule; it has its own scenarios and tests.

## Migration Plan

No settings, no data on disk, no keymap action (the sigils are triggers, as the colon is). Rollback is removing the change.

## Open Questions

- The exact paging parameters and response fields of the members endpoints (the first task measures them).
- Whether "a few minutes" should be 5 or 10 (a constant either way); the user's use decides.
