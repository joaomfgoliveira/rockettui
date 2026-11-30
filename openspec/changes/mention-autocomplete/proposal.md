# Proposal

## Why

Mentioning someone or pointing at a room today means knowing the exact username or channel name by heart and typing it all. Every chat client opens a list when you type `@` or `#`; rockettui already does it for `:` (the emoji box), so the same gesture should work for people and rooms.

## What Changes

- Typing `@` in Insert mode, where a mention could start, opens a box above the input bar, already searching. What the user types next goes to its search line, and `Enter` puts `@username ` in the draft in place of the `@`.
- Typing `#` does the same for rooms and puts `#room ` in the draft.
- `@` offers the people in the open room: its member list is fetched once from the server (`channels.members`, `groups.members` or `im.members`, by room kind), kept for a few minutes and filtered locally on every key. While the list is on its way, or if it cannot be had, the box offers the people seen in the loaded history instead. `@here` and `@all` are always offered, the user's own name never is.
- `#` offers the rooms in the sidebar (never direct messages), matching the rule that the client does not join rooms for the user.
- Each row is drawn in the style of its kind, reusing the four existing theme elements: another person (`messages.mention`), `@here` and `@all` (`messages.mention_group`), a room (`messages.channel`). No new theme element is added, so a user's `theme.toml` recolours the box with nothing new to configure.
- The sigil follows the same shape rules as the colon: not after a letter or digit (so `bob@example.com` stays plain), not inside backticks, and a paste never opens the box. A character that cannot be part of a name closes the box and goes into the draft, `Esc` leaves the bare sigil, and `Backspace` on an empty search takes the sigil back.
- It works in the room's input bar, in a thread's input bar and while editing a message.

Out of scope: searching users outside the open room (`users.autocomplete`), slash commands, a setting to turn the trigger off, colouring rooms by their type (public, private, team), showing presence next to a name.

## Capabilities

### New Capabilities
- `mention-autocomplete`: opening the mention box from `@` or `#` in Insert mode, who and what it offers and in which order, what each key does, what is put in the draft, how each kind is drawn, and how the room's member list is fetched, kept and bounded.

### Modified Capabilities

None. The highlighting of mentions in text stays in `message-mentions`, the theme elements stay in `theme`, and the box behaves as `emoji-insert` does without changing it.

## Impact

- `src/app/` (a new `mention.rs`: the box state, the trigger, the keys, the candidates and their order; `update.rs` hands `@` and `#` to it and gives it the keys and the paste), `src/api/mod.rs` (a bounded member-list request), `src/effect.rs` and `src/action.rs` (a load effect and its answer), `src/data/` (a member type whose `Debug` prints no names), `src/ui/` (the box, anchored above the live input bar like the emoji box), `src/app/help.rs` (Insert-mode help text).
- A new request per room, made only when the user types a qualifying `@`. It carries the room id and paging numbers and nothing the user typed.
- Features list in the Obsidian vault is updated on archive.
