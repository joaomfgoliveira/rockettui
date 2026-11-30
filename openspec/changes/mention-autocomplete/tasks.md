# Tasks

## 1. Measure the server

- [ ] 1.1 Give the user the command to run against their own local Docker server (never the company one; the user runs it and shares only the non-secret shape) that lists a room's members with `channels.members`, `groups.members` and `im.members` with `roomId`, `count` and `offset`; record in design.md the paging parameter names, the per-page limit, the `total` field and the fields of a member (`username`, `name`) as measured on 8.9.1 and 9.0.0, and update the design where they differ; verify the design's "Decisions 4" matches what was measured

## 2. Members

- [x] 2.1 Add the member type (username, optional real name) with a `Debug` that prints only a count, and `Client::room_members(room, kind, private)`: the endpoint by room kind, paged with `roomId`, `count` and `offset` until the reported total or `MAX_MEMBERS`, sanitizing nothing here and sending no user text; verify with mock-server tests for each kind, paging across two pages, the cap, an empty room, and a rejected answer being an error
- [x] 2.2 Add `Effect::LoadMembers`, `Action::MembersLoaded` and `Action::MembersFailed` (their `Debug` prints counts and the room id only), and `App.members` keyed by room with the list, the fetch time, an in-flight flag and the last failure time; add `ensure_members(room)` that makes no request when one is in flight or a list or a failure is younger than the TTL constant (5 minutes), and keeps offering a stale list; verify reducer tests for the first request, no second request in flight or within the TTL, a refresh after the TTL with the old list still offered, a quiet failure that is not retried within the TTL, and a list for another room being kept apart

## 3. The box and its candidates

- [x] 3.1 Generalise the colon rule into a shared `starts_token(before, sigil)` (not after a letter or digit, not the same sigil, even backticks) that `colon_starts_shortcode` calls; verify the existing colon tests still pass and new unit tests cover `bob@example.com`, `@@`, a backtick, `(@`, `,#`, a newline before and the start of the draft
- [x] 3.2 Add the pure `candidates(app, kind, query)`: the room's members (or the history's authors while unknown or failed), `here` and `all`, never the user's own name, sanitized and filtered to valid mention names, matched on username and real name without regard to case, ordered by group first, match quality, recency in the room's history and then name; for `#` the sidebar rooms that are not direct messages ordered by match quality, then recent activity, then name; verify unit tests for each rule, a direct message room, a hostile name being dropped or sanitized, an empty search, no match, and a few thousand members staying fast
- [x] 3.3 Add `App.mention_box` and `app::mention`: `open_insert` from `@` and `#` in the room, thread and edit bars (not on a paste, not while the emoji box is open), calling `ensure_members` for `@`; the keys (name characters and the dot rule search, `Backspace`, `<C-n>`, `<C-p>`, arrows, `<Tab>`, `<S-Tab>`), `Enter` inserting `@name` or `#name` through `edit_input` with the space rule, `Esc` and `<C-c>` leaving the sigil, `Backspace` on an empty search taking it back, any other character and a paste falling through; keep the selection by name when the list arrives; verify reducer tests for every scenario of the spec's trigger, search, choose, fall-through and leave requirements, including the dot at the end of a sentence and `@ana.silva`
- [x] 3.4 Hand the keys, the paste and the key timeout of an open mention box to it in `update.rs` beside the emoji box's branches, close it when the mode leaves Insert, and keep only one box open; verify tests that no key reaches the keymap while it is open, that the emoji box and this box never open together, and that leaving Insert mode closes it

## 4. Drawing

- [x] 4.1 Draw the box above the live input bar (reusing the picker's anchoring), with a title, a search line, up to eight rows at a steady height and a dim "no match" line; each row in its kind's existing theme style (`messages.mention`, `messages.mention_group`, `messages.channel`), the real name dimmed, the selected row reversed; verify snapshot tests for people, rooms, no match, the selected row, a narrow screen and the smallest supported size, and tests that the three kinds use three different styles, that a `theme.toml` override on `messages.mention` changes the people rows, and that a hostile name is drawn sanitized

## 5. Safety and help

- [x] 5.1 Add redaction tests: a sentinel in a member's username and real name and in a room name appears in no `Debug` of the member list, the actions, the effect or the box state, in no failure notice and in no log line; update the Insert-mode help text for `@` and `#`; verify `cargo test` for the redaction and help snapshot tests
- [x] 5.2 Run `cargo fmt --check`, `cargo clippy` and `cargo test`; verify they pass
- [x] 5.3 Ask the user to check against their local Docker server: `@` in a room shows its members, the order and the colours, `@here` and `@all`, `#` shows the sidebar rooms, `@ana.` and a dot at the end of a sentence, `bob@example.com` not opening, a thread reply and an edit, `Esc` and `Backspace`, a big room, and that no second request is made while typing; the checks are theirs to run
- [ ] 5.4 Update the Features list in the Obsidian vault (tick "Mention autocomplete (@ and #)", refresh `Progress` and `Last updated`) when the change is archived

## Workflow follow-up

- Archive with `/openspec-archive-change` after the checks, and sync the specs.
