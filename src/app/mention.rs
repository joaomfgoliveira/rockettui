//! Mention autocomplete: the box that `@` and `#` open in Insert mode, as the colon opens the emoji
//! box (see `react`). This file holds the pieces shared with the colon's trigger and, later, the
//! box itself.
//!
//! Pure: no I/O. Names (usernames, real names, room names) are private data: nothing here logs or
//! formats one.

use crate::app::App;
use crate::data::{Member, RoomId};
use crate::effect::Effect;
use crate::input::key::Chord;

/// How long a room's member list (or the failure to get one) is kept before the next opening of
/// the box asks again: five minutes.
pub const MEMBERS_TTL_SECS: i64 = 300;

/// What is known of one room's members. Private: only the box reads it.
#[derive(Clone, Default)]
pub struct RoomMembers {
    /// The list, when one arrived. A stale list stays until a newer one replaces it.
    pub list: Option<Vec<Member>>,
    /// When the list arrived (`App.clock_secs`).
    pub fetched_at: i64,
    /// True while a request for this room is on its way.
    pub in_flight: bool,
    /// When the last request failed, `None` after a success.
    pub failed_at: Option<i64>,
}

impl std::fmt::Debug for RoomMembers {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "RoomMembers(<{}>)",
            self.list.as_ref().map_or(0, Vec::len)
        )
    }
}

/// Ask for the members of `room` unless that is pointless: a request is already on its way, the
/// list is younger than `MEMBERS_TTL_SECS`, or the last request failed less than that long ago.
/// A list older than that is still offered by the caller while the new one is on its way. Called
/// when the box of people opens, never on a key typed in it.
pub fn ensure_members(app: &mut App, room: &RoomId) {
    let Some(known) = app.rooms.iter().find(|r| r.id == *room) else {
        return;
    };
    let (kind, private) = (known.kind, known.private);
    let now = app.clock_secs;
    let entry = app.members.entry(room.clone()).or_default();
    let fresh = |at: i64| now.saturating_sub(at) < MEMBERS_TTL_SECS;
    if entry.in_flight
        || entry.failed_at.is_some_and(fresh)
        || (entry.list.is_some() && fresh(entry.fetched_at))
    {
        return;
    }
    entry.in_flight = true;
    app.effects.push(Effect::LoadMembers {
        room: room.clone(),
        kind,
        private,
    });
}

/// The members of `room` arrived: keep them, replacing an older list.
pub fn on_members_loaded(app: &mut App, room: RoomId, members: Vec<Member>) {
    let now = app.clock_secs;
    let entry = app.members.entry(room).or_default();
    entry.list = Some(members);
    entry.fetched_at = now;
    entry.in_flight = false;
    entry.failed_at = None;
}

/// The request failed: say nothing, keep any older list, and do not ask again for a while.
pub fn on_members_failed(app: &mut App, room: RoomId) {
    let now = app.clock_secs;
    let entry = app.members.entry(room).or_default();
    entry.in_flight = false;
    entry.failed_at = Some(now);
}

/// Which box: `@` offers people, `#` offers rooms.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sigil {
    At,
    Hash,
}

impl Sigil {
    /// The character that opens the box and starts the mention.
    pub fn char(self) -> char {
        match self {
            Sigil::At => '@',
            Sigil::Hash => '#',
        }
    }
}

/// What an entry is: each kind has its own theme style (`ui::mention::Kind`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntryKind {
    Person,
    /// `@here` or `@all`.
    Group,
    Room,
}

/// One line of the box. The name is what goes in the draft after the sigil; the real name is
/// only shown. Both are untrusted text that has been made safe (see `candidates`). Never
/// printed: the `Debug` shows nothing of it.
#[derive(Clone, PartialEq)]
pub struct Entry {
    pub kind: EntryKind,
    pub name: String,
    pub real: Option<String>,
}

impl std::fmt::Debug for Entry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Entry({:?})", self.kind)
    }
}

/// The longest name the box offers, in characters.
const MAX_NAME_CHARS: usize = 64;

/// True when `name` can follow a sigil as a plain mention: not empty, not long, and made only of
/// letters, digits, `.`, `_` and `-`. A name that is not (control characters, spaces, terminal
/// escape sequences) is never offered, so the draft only ever receives a plain word.
pub fn is_mention_name(name: &str) -> bool {
    !name.is_empty()
        && name.chars().count() <= MAX_NAME_CHARS
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

/// How well `query` (already lower case) matches an entry: 0 when the name begins with it, 1 when a
/// word of the real name does, 2 when either holds it somewhere. `None` when it does not match.
/// An empty query matches everything at 0.
fn match_tier(name: &str, real: Option<&str>, query: &str) -> Option<u8> {
    let name = name.to_lowercase();
    let real = real.map(str::to_lowercase);
    if name.starts_with(query) {
        return Some(0);
    }
    if real
        .as_deref()
        .is_some_and(|r| r.split_whitespace().any(|w| w.starts_with(query)))
    {
        return Some(1);
    }
    (name.contains(query) || real.as_deref().is_some_and(|r| r.contains(query))).then_some(2)
}

/// The authors of the normal messages loaded for `room`, newest first, once each. The first is
/// the most recent speaker.
fn history_authors(app: &App, room: &RoomId) -> Vec<String> {
    let mut seen: Vec<String> = Vec::new();
    for message in app
        .messages
        .get(room)
        .map_or(&[][..], Vec::as_slice)
        .iter()
        .rev()
    {
        if message.kind == crate::data::MessageKind::Normal
            && !message.author.is_empty()
            && !seen.contains(&message.author)
        {
            seen.push(message.author.clone());
        }
    }
    seen
}

fn is_own(app: &App, username: &str) -> bool {
    app.own_username
        .as_deref()
        .is_some_and(|own| own.eq_ignore_ascii_case(username))
}

/// The entries of the box for `sigil` and `query` (the text typed in the search), in the order the
/// box shows them. Pure.
///
/// `@`: the members of the open room (the people who wrote its loaded messages while the list is
/// not known), without the user's own name, and `here` and `all` first when they match. `#`: the
/// rooms that are not direct messages. A name that is not a plain mention name is dropped. Matching
/// ignores case and looks at the username and the real name; entries are ordered by how well they
/// match, then (people) by how recently they wrote in the room, then by name; rooms by how well
/// they match, then by recent activity, then by name.
pub fn candidates(app: &App, sigil: Sigil, query: &str) -> Vec<Entry> {
    let query = query.to_lowercase();
    match sigil {
        Sigil::At => people(app, &query),
        Sigil::Hash => rooms(app, &query),
    }
}

fn people(app: &App, query: &str) -> Vec<Entry> {
    let mut out: Vec<Entry> = ["here", "all"]
        .into_iter()
        .filter(|name| match_tier(name, None, query).is_some())
        .map(|name| Entry {
            kind: EntryKind::Group,
            name: name.to_string(),
            real: None,
        })
        .collect();
    let Some(room) = app.current_room.as_ref() else {
        return out;
    };
    let recent = history_authors(app, room);
    let known = app.members.get(room).and_then(|m| m.list.as_ref());
    let pool: Vec<(String, Option<String>)> = match known {
        Some(list) => list
            .iter()
            .map(|m| (m.username.clone(), m.name.clone()))
            .collect(),
        None => recent.iter().map(|a| (a.clone(), None)).collect(),
    };
    let mut people: Vec<(u8, usize, String, Entry)> = pool
        .into_iter()
        .filter(|(username, _)| is_mention_name(username) && !is_own(app, username))
        .filter_map(|(username, real)| {
            let real = real
                .map(|n| crate::ui::sanitize::sanitize_line(&n).trim().to_string())
                .filter(|n| !n.is_empty());
            let tier = match_tier(&username, real.as_deref(), query)?;
            let rank = recent
                .iter()
                .position(|a| *a == username)
                .unwrap_or(usize::MAX);
            let key = username.to_lowercase();
            Some((
                tier,
                rank,
                key,
                Entry {
                    kind: EntryKind::Person,
                    name: username,
                    real,
                },
            ))
        })
        .collect();
    people.sort_by(|a, b| (a.0, a.1, &a.2).cmp(&(b.0, b.1, &b.2)));
    out.extend(people.into_iter().map(|(_, _, _, entry)| entry));
    out
}

fn rooms(app: &App, query: &str) -> Vec<Entry> {
    let mut rooms: Vec<(u8, std::cmp::Reverse<i64>, String, Entry)> = app
        .rooms
        .iter()
        .filter(|r| r.kind != crate::data::RoomKind::DirectMessage && is_mention_name(&r.name))
        .filter_map(|r| {
            let tier = match_tier(&r.name, None, query)?;
            Some((
                tier,
                std::cmp::Reverse(r.last_activity),
                r.name.to_lowercase(),
                Entry {
                    kind: EntryKind::Room,
                    name: r.name.clone(),
                    real: None,
                },
            ))
        })
        .collect();
    rooms.sort_by(|a, b| (a.0, a.1, &a.2).cmp(&(b.0, b.1, &b.2)));
    rooms.into_iter().map(|(_, _, _, entry)| entry).collect()
}

/// The open mention box: which kind, what has been typed and which entry is selected. The entries
/// are derived from these and the app on every draw (`view`), so a live change (the member list
/// arriving) shows up without any plumbing.
#[derive(Clone, PartialEq, Eq)]
pub struct MentionBox {
    pub sigil: Sigil,
    pub query: String,
    /// Index of the selected entry; `resync` keeps it on the entry named `anchor` when the entries
    /// change under it.
    pub selected: usize,
    anchor: Option<String>,
}

/// Redacting `Debug`: the typed search and the selected name are never printed, only lengths.
impl std::fmt::Debug for MentionBox {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MentionBox")
            .field("sigil", &self.sigil)
            .field("query_len", &self.query.chars().count())
            .field("selected", &self.selected)
            .finish()
    }
}

/// What the drawer shows for the open box.
#[derive(Clone, PartialEq)]
pub struct View {
    pub sigil: Sigil,
    pub query: String,
    pub entries: Vec<Entry>,
    /// Index into `entries`, in range whenever there are any.
    pub selected: usize,
}

/// Redacting `Debug`: the typed search is never printed, and entries print only their kind.
impl std::fmt::Debug for View {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("View")
            .field("sigil", &self.sigil)
            .field("entries", &self.entries)
            .field("selected", &self.selected)
            .finish()
    }
}

/// The view of the open box, derived from the app. `None` when no box is open.
pub fn view(app: &App) -> Option<View> {
    let open = app.mention_box.as_ref()?;
    let entries = candidates(app, open.sigil, &open.query);
    let selected = selected_in(open, &entries);
    Some(View {
        sigil: open.sigil,
        query: open.query.clone(),
        entries,
        selected,
    })
}

/// Where the selection is in `entries`: on the anchored entry when it is still there, otherwise
/// the stored index kept inside the list.
fn selected_in(open: &MentionBox, entries: &[Entry]) -> usize {
    let by_name = open
        .anchor
        .as_deref()
        .and_then(|name| entries.iter().position(|e| e.name == name));
    by_name.unwrap_or_else(|| open.selected.min(entries.len().saturating_sub(1)))
}

/// A sigil was just typed into the draft: open the box when it could start a mention. The sigil
/// stays in the draft until the box ends. `@` also asks for the members of the open room.
pub fn open_insert(app: &mut App, sigil: Sigil) {
    if app.mode != crate::app::Mode::Insert || app.mention_box.is_some() || app.emoji_box.is_some()
    {
        return;
    }
    let before = app.input.text_before_cursor();
    let Some(before) = before.strip_suffix(sigil.char()) else {
        return;
    };
    if !starts_token(before, sigil.char()) {
        return;
    }
    app.matcher.reset();
    if sigil == Sigil::At
        && let Some(room) = app.current_room.clone()
    {
        ensure_members(app, &room);
    }
    app.mention_box = Some(MentionBox {
        sigil,
        query: String::new(),
        selected: 0,
        anchor: None,
    });
}

/// True for a character a name search is made of (the dot is decided in `key`).
fn is_name_char(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '-')
}

/// A key while the box is open: it never reaches the keymap. Name characters are the search, the
/// movement keys move, `Enter` puts the mention in the draft, `Esc` and `<C-c>` leave the sigil,
/// `Backspace` on an empty search takes it back, and any other character closes the box and goes
/// into the draft after what was typed. Nothing else does anything.
pub fn key(app: &mut App, chord: Chord) {
    use crossterm::event::{KeyCode, KeyModifiers};
    let ctrl = |c: char| chord.code == KeyCode::Char(c) && chord.mods == KeyModifiers::CONTROL;
    if ctrl('c') || (chord.code == KeyCode::Esc && chord.mods.is_empty()) {
        app.mention_box = None;
    } else if let Some(step) = step_of(chord) {
        move_selection(app, step);
    } else if chord.code == KeyCode::Enter {
        insert_selected(app);
    } else if chord.code == KeyCode::Backspace {
        let Some(open) = app.mention_box.as_mut() else {
            return;
        };
        if open.query.pop().is_none() {
            app.mention_box = None;
            crate::app::update::edit_input(app, crate::app::input_buf::InputBuffer::backspace);
        } else {
            open.selected = 0;
            open.anchor = None;
        }
    } else if let KeyCode::Char(c) = chord.code
        && chord.mods.is_empty()
        && !c.is_control()
    {
        type_char(app, c);
    }
}

/// A character typed while the box is open.
fn type_char(app: &mut App, c: char) {
    let Some(open) = app.mention_box.as_ref() else {
        return;
    };
    // A dot belongs to the name only while something still matches with it (`ana.silva`), and
    // otherwise ends the mention like any punctuation (`thanks @bob.`).
    let dot_fits = c == '.' && !candidates(app, open.sigil, &format!("{}.", open.query)).is_empty();
    if is_name_char(c) || dot_fits {
        if let Some(open) = app.mention_box.as_mut()
            && open.query.chars().count() < crate::app::MAX_CMDLINE
        {
            open.query.push(c);
            open.selected = 0;
            open.anchor = None;
        }
    } else {
        fall_through(app, &c.to_string());
    }
}

/// A paste while the box is open: if every character could be part of a name the search takes it,
/// otherwise the box closes and the draft receives the search and then the pasted text.
pub fn paste(app: &mut App, text: &str) {
    if !text.is_empty() && text.chars().all(|c| is_name_char(c) || c == '.') {
        if let Some(open) = app.mention_box.as_mut() {
            let room = crate::app::MAX_CMDLINE.saturating_sub(open.query.chars().count());
            open.query.extend(text.chars().take(room));
            open.selected = 0;
            open.anchor = None;
        }
    } else {
        fall_through(app, text);
    }
}

/// Close the box and put what was typed in the search and then `text` in the draft: what plain
/// typing would have made.
fn fall_through(app: &mut App, text: &str) {
    let Some(open) = app.mention_box.take() else {
        return;
    };
    crate::app::update::edit_input(app, |input, _| {
        input.insert_str(&open.query);
        input.insert_str(text);
    });
}

/// A movement of the selection.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    Next,
    Prev,
}

/// `<C-n>`, `<Down>` and `<Tab>` go to the next entry; `<C-p>`, `<Up>` and `<S-Tab>` to the
/// previous one. The entries are one column, so left and right do nothing.
fn step_of(chord: Chord) -> Option<Step> {
    use crossterm::event::{KeyCode, KeyModifiers};
    let ctrl = |c: char| chord.code == KeyCode::Char(c) && chord.mods == KeyModifiers::CONTROL;
    let bare = chord.mods.is_empty();
    match chord.code {
        _ if ctrl('n') => Some(Step::Next),
        _ if ctrl('p') => Some(Step::Prev),
        KeyCode::Down | KeyCode::Tab if bare => Some(Step::Next),
        KeyCode::Up if bare => Some(Step::Prev),
        // `normalize` turns BackTab into Tab with SHIFT.
        KeyCode::Tab if chord.mods == KeyModifiers::SHIFT => Some(Step::Prev),
        KeyCode::BackTab => Some(Step::Prev),
        _ => None,
    }
}

/// Move the selection one entry, wrapping at the ends, and remember which entry it is on.
fn move_selection(app: &mut App, step: Step) {
    let Some(shown) = view(app) else {
        return;
    };
    let count = shown.entries.len();
    if count == 0 {
        return;
    }
    let next = match step {
        Step::Next => (shown.selected + 1) % count,
        Step::Prev => (shown.selected + count - 1) % count,
    };
    if let Some(open) = app.mention_box.as_mut() {
        open.selected = next;
        open.anchor = Some(shown.entries[next].name.clone());
    }
}

/// `Enter`: put the selected entry in the draft in place of the typed sigil, followed by one space
/// unless whitespace already follows the cursor, and close the box. With nothing selected only
/// the box closes and the sigil stays.
fn insert_selected(app: &mut App) {
    let chosen = view(app).and_then(|v| v.entries.get(v.selected).cloned().map(|e| (v.sigil, e)));
    app.mention_box = None;
    let Some((sigil, entry)) = chosen else {
        return;
    };
    let text = format!("{}{}", sigil.char(), entry.name);
    crate::app::update::edit_input(app, |input, view| {
        let before = input.text_before_cursor();
        if before.ends_with(sigil.char()) {
            input.backspace(view);
        }
        let before = input.text_before_cursor();
        let after = input.text();
        let next = after
            .get(before.len()..)
            .and_then(|rest| rest.chars().next());
        input.insert_str(&text);
        if !next.is_some_and(char::is_whitespace) {
            input.insert_str(" ");
        }
    });
}

/// Keep the open box in step with the app: close it when the draft is no longer being edited, and
/// keep the selection on the same entry when the entries change (the member list arriving). The
/// reducer calls this after every action.
pub fn close_if_stale(app: &mut App) {
    if app.mention_box.is_none() {
        return;
    }
    if app.mode != crate::app::Mode::Insert {
        app.mention_box = None;
        return;
    }
    if let Some(shown) = view(app)
        && let Some(open) = app.mention_box.as_mut()
    {
        open.selected = shown.selected;
    }
}

/// True when `sigil` typed after `before` (the draft up to it) could start a token, a shortcode for
/// `:` or a mention for `@` and `#`: the character before it is not a letter, a digit or the same
/// sigil, and it is not inside inline code or a fenced block (an odd number of backticks before
/// it). So `bob@example.com`, `10:30`, `@@` and `` `@ `` stay plain text.
pub fn starts_token(before: &str, sigil: char) -> bool {
    let after_word = before
        .chars()
        .next_back()
        .is_some_and(|c| c.is_alphanumeric() || c == sigil);
    !after_word && before.matches('`').count().is_multiple_of(2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sigil_starts_a_token_at_the_start_and_after_space_or_punctuation() {
        for sigil in ['@', '#', ':'] {
            assert!(starts_token("", sigil), "{sigil}");
            assert!(starts_token("thanks ", sigil), "{sigil}");
            assert!(starts_token("(", sigil), "{sigil}");
            assert!(starts_token("a,", sigil), "{sigil}");
            assert!(starts_token("line\n", sigil), "{sigil}");
            assert!(starts_token("`code` ", sigil), "{sigil}");
        }
    }

    #[test]
    fn a_sigil_does_not_start_a_token_after_a_word_itself_or_inside_code() {
        // An email, a time and a path.
        assert!(!starts_token("bob", '@'));
        assert!(!starts_token("10", ':'));
        assert!(!starts_token("issue", '#'));
        // The same sigil twice: only the first can open.
        assert!(!starts_token("@", '@'));
        assert!(!starts_token("#", '#'));
        assert!(!starts_token("std:", ':'));
        // Inside inline code or a fenced block.
        assert!(!starts_token("`code ", '@'));
        assert!(!starts_token("```\nfn ", '#'));
        // A different sigil right before is fine.
        assert!(starts_token("#", '@'));
        assert!(starts_token("@", '#'));
    }

    // ---- the member list cache --------------------------------------------------------------

    use crate::action::Action;
    use crate::app::update::update;
    use crate::test_util::app_80x24;

    fn pending(app: &mut App) -> Vec<Effect> {
        std::mem::take(&mut app.effects)
            .into_iter()
            .filter(|e| matches!(e, Effect::LoadMembers { .. }))
            .collect()
    }

    fn member(name: &str) -> Member {
        Member {
            username: name.to_string(),
            name: None,
        }
    }

    fn clock(app: &mut App, secs: i64) {
        update(app, Action::Clock(secs));
    }

    fn loaded(app: &mut App, room: &RoomId, names: &[&str]) {
        update(
            app,
            Action::MembersLoaded {
                room: room.clone(),
                members: names.iter().map(|n| member(n)).collect(),
            },
        );
    }

    #[test]
    fn the_first_opening_asks_once_with_the_rooms_kind_and_nothing_else() {
        let mut app = app_80x24();
        app.effects.clear();
        let room = app.rooms[0].id.clone();
        let (kind, private) = (app.rooms[0].kind, app.rooms[0].private);
        ensure_members(&mut app, &room);
        assert_eq!(
            pending(&mut app),
            [Effect::LoadMembers {
                room: room.clone(),
                kind,
                private
            }]
        );
        // On its way: no second request.
        ensure_members(&mut app, &room);
        assert!(pending(&mut app).is_empty());
        // A room the client does not know is never asked about.
        ensure_members(&mut app, &RoomId("nope".to_string()));
        assert!(pending(&mut app).is_empty());
    }

    #[test]
    fn a_list_is_kept_for_the_ttl_then_asked_for_again_while_the_old_one_is_offered() {
        let mut app = app_80x24();
        let room = app.rooms[0].id.clone();
        clock(&mut app, 1_000);
        ensure_members(&mut app, &room);
        app.effects.clear();
        loaded(&mut app, &room, &["bob"]);
        clock(&mut app, 1_000 + MEMBERS_TTL_SECS - 1);
        ensure_members(&mut app, &room);
        assert!(pending(&mut app).is_empty(), "still fresh");
        clock(&mut app, 1_000 + MEMBERS_TTL_SECS);
        ensure_members(&mut app, &room);
        assert_eq!(pending(&mut app).len(), 1, "stale: asked again");
        let kept = &app.members[&room];
        assert_eq!(kept.list.as_ref().map(Vec::len), Some(1), "old list stays");
        assert!(kept.in_flight);
        // The new list replaces it and restarts the clock.
        loaded(&mut app, &room, &["bob", "carol"]);
        assert_eq!(app.members[&room].list.as_ref().map(Vec::len), Some(2));
        assert!(!app.members[&room].in_flight);
        ensure_members(&mut app, &room);
        assert!(pending(&mut app).is_empty());
    }

    #[test]
    fn a_failure_is_quiet_kept_for_the_ttl_and_keeps_an_older_list() {
        let mut app = app_80x24();
        let room = app.rooms[0].id.clone();
        clock(&mut app, 50);
        ensure_members(&mut app, &room);
        app.effects.clear();
        update(&mut app, Action::MembersFailed { room: room.clone() });
        assert!(app.status_msg.is_none(), "no notice");
        assert!(!app.members[&room].in_flight);
        clock(&mut app, 50 + MEMBERS_TTL_SECS - 1);
        ensure_members(&mut app, &room);
        assert!(pending(&mut app).is_empty(), "not retried within the TTL");
        clock(&mut app, 50 + MEMBERS_TTL_SECS);
        ensure_members(&mut app, &room);
        assert_eq!(pending(&mut app).len(), 1, "retried after it");
        // A success clears the failure; a later failure keeps the list that arrived.
        loaded(&mut app, &room, &["bob"]);
        assert!(app.members[&room].failed_at.is_none());
        update(&mut app, Action::MembersFailed { room: room.clone() });
        assert_eq!(app.members[&room].list.as_ref().map(Vec::len), Some(1));
    }

    #[test]
    fn lists_of_different_rooms_are_kept_apart_and_print_no_names() {
        let mut app = app_80x24();
        let (a, b) = (app.rooms[0].id.clone(), app.rooms[1].id.clone());
        loaded(&mut app, &a, &["SENTINEL-bob"]);
        loaded(&mut app, &b, &["SENTINEL-carol", "SENTINEL-dave"]);
        assert_eq!(app.members[&a].list.as_ref().map(Vec::len), Some(1));
        assert_eq!(app.members[&b].list.as_ref().map(Vec::len), Some(2));
        let shown = format!(
            "{:?}{:?}{:?}",
            app.members[&a],
            member("SENTINEL-bob"),
            Action::MembersLoaded {
                room: a.clone(),
                members: vec![member("SENTINEL-bob")],
            }
        );
        assert!(!shown.contains("SENTINEL"), "{shown}");
        assert!(shown.contains("<1>"));
    }

    // ---- the candidates ---------------------------------------------------------------------

    use crate::data::{Message, MessageKind, Room, RoomKind, Unread};

    fn room(name: &str, kind: RoomKind, activity: i64) -> Room {
        Room {
            id: RoomId(format!("id-{name}")),
            name: name.to_string(),
            kind,
            encrypted: false,
            private: false,
            unread: Unread::default(),
            last_seen: None,
            last_activity: activity,
            threads: Default::default(),
            info: Default::default(),
            notify: Default::default(),
        }
    }

    /// An app whose open room is `general` and whose user is `me`.
    fn people_app() -> App {
        let mut app = app_80x24();
        app.rooms = vec![
            room("general", RoomKind::Channel, 10),
            room("ops", RoomKind::Channel, 30),
            room("dev-chat", RoomKind::Channel, 20),
            room("bob", RoomKind::DirectMessage, 99),
        ];
        app.current_room = Some(app.rooms[0].id.clone());
        app.own_username = Some("me".to_string());
        app.messages.clear();
        app
    }

    fn say(app: &mut App, author: &str, ts: i64) {
        let room = app.current_room.clone().unwrap();
        let message = Message {
            id: format!("m{ts}"),
            room_id: room.clone(),
            author: author.to_string(),
            ts,
            body: "hi".to_string(),
            ..crate::test_util::sample_message("x")
        };
        app.messages.entry(room).or_default().push(message);
    }

    fn set_members(app: &mut App, members: &[(&str, Option<&str>)]) {
        let room = app.current_room.clone().unwrap();
        let members = members
            .iter()
            .map(|(u, n)| Member {
                username: (*u).to_string(),
                name: n.map(str::to_string),
            })
            .collect();
        on_members_loaded(app, room, members);
    }

    fn names(entries: &[Entry]) -> Vec<&str> {
        entries.iter().map(|e| e.name.as_str()).collect()
    }

    #[test]
    fn mention_names_are_plain_words() {
        for ok in ["bob", "ana.silva", "dev-chat", "a_b", "João", "x1"] {
            assert!(is_mention_name(ok), "{ok}");
        }
        for bad in [
            "",
            "a b",
            "a@b",
            "x\u{1b}[31m",
            "\u{2066}x",
            "line\nbreak",
            &"x".repeat(65),
        ] {
            assert!(!is_mention_name(bad), "{bad:?}");
        }
    }

    #[test]
    fn the_box_of_people_offers_the_members_the_groups_and_not_the_user() {
        let mut app = people_app();
        set_members(&mut app, &[("bob", None), ("carol", None), ("me", None)]);
        let all = candidates(&app, Sigil::At, "");
        assert_eq!(names(&all), ["here", "all", "bob", "carol"]);
        assert_eq!(all[0].kind, EntryKind::Group);
        assert_eq!(all[2].kind, EntryKind::Person);
        // The user's own name is left out whatever its case.
        app.own_username = Some("BOB".to_string());
        assert_eq!(
            names(&candidates(&app, Sigil::At, "")),
            ["here", "all", "carol", "me"]
        );
    }

    #[test]
    fn the_groups_are_first_and_only_when_they_match() {
        let mut app = people_app();
        set_members(&mut app, &[("alan", None), ("hera", None)]);
        assert_eq!(
            names(&candidates(&app, Sigil::At, "a"))[..2],
            ["all", "alan"]
        );
        assert_eq!(names(&candidates(&app, Sigil::At, "he")), ["here", "hera"]);
        assert_eq!(
            names(&candidates(&app, Sigil::At, "zzz")),
            Vec::<&str>::new()
        );
    }

    #[test]
    fn matching_ignores_case_and_looks_at_the_real_name() {
        let mut app = people_app();
        set_members(&mut app, &[("bob", Some("Roberto Dias")), ("carol", None)]);
        let found = candidates(&app, Sigil::At, "ROB");
        assert_eq!(names(&found), ["bob"]);
        assert_eq!(found[0].real.as_deref(), Some("Roberto Dias"));
        // A word of the real name that is not the first.
        assert_eq!(names(&candidates(&app, Sigil::At, "dia")), ["bob"]);
    }

    #[test]
    fn people_are_ordered_by_match_then_recency_then_name() {
        let mut app = people_app();
        set_members(
            &mut app,
            &[
                ("joana", None),
                ("anabela", None),
                ("ana", None),
                ("bob", None),
                ("carol", None),
            ],
        );
        // Prefix before inside.
        assert_eq!(
            names(&candidates(&app, Sigil::At, "ana")),
            ["ana", "anabela", "joana"]
        );
        // Recent speakers first: carol spoke last, then bob; the rest by name.
        say(&mut app, "bob", 1);
        say(&mut app, "carol", 2);
        assert_eq!(
            names(&candidates(&app, Sigil::At, ""))[2..],
            ["carol", "bob", "ana", "anabela", "joana"]
        );
    }

    #[test]
    fn without_the_member_list_the_people_of_the_history_are_offered() {
        let mut app = people_app();
        say(&mut app, "bob", 1);
        say(&mut app, "carol", 2);
        say(&mut app, "bob", 3);
        say(&mut app, "me", 4);
        // A system message's author is not a speaker.
        let room = app.current_room.clone().unwrap();
        app.messages.get_mut(&room).unwrap().push(Message {
            kind: MessageKind::System,
            author: "ghost".to_string(),
            ..crate::test_util::sample_message("sys")
        });
        assert_eq!(
            names(&candidates(&app, Sigil::At, "")),
            ["here", "all", "bob", "carol"]
        );
        // A failed request leaves it that way.
        on_members_failed(&mut app, room);
        assert_eq!(
            names(&candidates(&app, Sigil::At, "")),
            ["here", "all", "bob", "carol"]
        );
    }

    #[test]
    fn a_direct_message_offers_the_other_person() {
        let mut app = people_app();
        app.current_room = Some(app.rooms[3].id.clone());
        set_members(&mut app, &[("bob", None), ("me", None)]);
        assert_eq!(
            names(&candidates(&app, Sigil::At, "")),
            ["here", "all", "bob"]
        );
    }

    #[test]
    fn a_hostile_name_is_dropped_and_a_real_name_is_made_safe() {
        let mut app = people_app();
        set_members(
            &mut app,
            &[
                ("ok", Some("Fine \u{1b}[31mName\u{7}")),
                ("bad name", None),
                ("esc\u{1b}[2J", None),
                ("", None),
            ],
        );
        let found = candidates(&app, Sigil::At, "");
        assert_eq!(names(&found), ["here", "all", "ok"]);
        let real = found[2].real.as_deref().unwrap();
        assert!(
            !real.contains('\u{1b}') && !real.contains('\u{7}'),
            "{real:?}"
        );
        assert!(real.contains("Fine"));
    }

    #[test]
    fn the_box_of_rooms_offers_the_rooms_that_are_not_direct_messages() {
        let app = people_app();
        let all = candidates(&app, Sigil::Hash, "");
        // Most recent activity first; the direct message is not a room.
        assert_eq!(names(&all), ["ops", "dev-chat", "general"]);
        assert!(all.iter().all(|e| e.kind == EntryKind::Room));
        // Matching: the beginning before the inside.
        assert_eq!(names(&candidates(&app, Sigil::Hash, "dev")), ["dev-chat"]);
        assert_eq!(names(&candidates(&app, Sigil::Hash, "CHAT")), ["dev-chat"]);
        assert!(candidates(&app, Sigil::Hash, "bob").is_empty());
    }

    #[test]
    fn a_room_name_that_is_not_a_plain_word_is_not_offered() {
        let mut app = people_app();
        app.rooms.push(room("two words", RoomKind::Channel, 5));
        app.rooms.push(room("esc\u{1b}[2J", RoomKind::Channel, 5));
        assert_eq!(
            names(&candidates(&app, Sigil::Hash, "")),
            ["ops", "dev-chat", "general"]
        );
    }

    #[test]
    fn an_entry_prints_nothing_of_itself() {
        let entry = Entry {
            kind: EntryKind::Person,
            name: "SENTINEL-user".to_string(),
            real: Some("SENTINEL-real".to_string()),
        };
        assert!(!format!("{entry:?}").contains("SENTINEL"));
    }

    #[test]
    fn a_few_thousand_members_are_filtered_quickly() {
        let mut app = people_app();
        let many: Vec<(String, Option<String>)> = (0..5_000)
            .map(|i| (format!("user{i}"), Some(format!("Name {i}"))))
            .collect();
        let list: Vec<(&str, Option<&str>)> = many
            .iter()
            .map(|(u, n)| (u.as_str(), n.as_deref()))
            .collect();
        set_members(&mut app, &list);
        let started = std::time::Instant::now();
        for _ in 0..20 {
            assert_eq!(candidates(&app, Sigil::At, "user49").len(), 111);
        }
        assert!(
            started.elapsed() < std::time::Duration::from_secs(2),
            "{:?}",
            started.elapsed()
        );
    }

    // ---- the box -----------------------------------------------------------------------------

    use crate::app::{Focus, Mode};
    use crate::test_util::press;

    fn insert_app() -> App {
        let mut app = people_app();
        set_members(
            &mut app,
            &[
                ("bob", Some("Roberto Dias")),
                ("bobby", None),
                ("carol", None),
                ("ana.silva", None),
                ("me", None),
            ],
        );
        app.focus = Focus::Input;
        app.mode = Mode::Insert;
        app.effects.clear();
        app
    }

    /// Type `text` key by key, spaces included.
    fn type_draft(app: &mut App, text: &str) {
        for c in text.chars() {
            if c == ' ' {
                press(app, "<Space>");
            } else {
                press(app, &c.to_string());
            }
        }
    }

    fn open(app: &App) -> bool {
        app.mention_box.is_some()
    }

    fn shown(app: &App) -> Vec<String> {
        view(app)
            .unwrap()
            .entries
            .iter()
            .map(|e| e.name.clone())
            .collect()
    }

    #[test]
    fn at_opens_the_box_of_people_and_hash_the_box_of_rooms() {
        let mut app = insert_app();
        // Known members: no request. Ask for a fresh room to see the request.
        press(&mut app, "@");
        assert!(open(&app));
        assert_eq!(app.input.text(), "@");
        assert_eq!(app.mention_box.as_ref().unwrap().sigil, Sigil::At);
        assert_eq!(app.mention_box.as_ref().unwrap().query, "");
        let mut app = insert_app();
        type_draft(&mut app, "see #");
        assert_eq!(app.mention_box.as_ref().unwrap().sigil, Sigil::Hash);
        assert_eq!(shown(&app), ["ops", "dev-chat", "general"]);
        assert!(pending(&mut app).is_empty(), "rooms need no member list");
    }

    #[test]
    fn opening_the_box_of_people_asks_for_the_members_once() {
        let mut app = people_app();
        app.focus = Focus::Input;
        app.mode = Mode::Insert;
        app.effects.clear();
        press(&mut app, "@");
        assert_eq!(pending(&mut app).len(), 1);
        // The typed letters ask for nothing.
        type_draft(&mut app, "bobby");
        assert!(pending(&mut app).is_empty());
        press(&mut app, "<Esc>");
        press(&mut app, "@");
        assert!(pending(&mut app).is_empty(), "a request is on its way");
    }

    #[test]
    fn a_sigil_that_cannot_start_a_mention_does_not_open_the_box() {
        for draft in ["bob@", "`code @", "issue#", "```\nfn #"] {
            let mut app = insert_app();
            type_draft(&mut app, draft);
            assert!(!open(&app), "{draft:?}");
        }
        for draft in ["(@", ",#", "a @", "line\n@"] {
            let mut app = insert_app();
            if draft.contains('\n') {
                type_draft(&mut app, "line");
                app.input.newline();
                type_draft(&mut app, "@");
            } else {
                type_draft(&mut app, draft);
            }
            assert!(open(&app), "{draft:?}");
        }
        // Doubled: the first opens, the second closes it and stays in the draft.
        let mut app = insert_app();
        type_draft(&mut app, "@@");
        assert!(!open(&app));
        assert_eq!(app.input.text(), "@@");
    }

    #[test]
    fn a_paste_does_not_open_the_box() {
        let mut app = insert_app();
        update(&mut app, Action::Paste("hi @bob and #ops".to_string()));
        assert!(!open(&app));
        assert_eq!(app.input.text(), "hi @bob and #ops");
    }

    #[test]
    fn what_is_typed_goes_to_the_search_not_the_draft_or_the_keymap() {
        let mut app = insert_app();
        type_draft(&mut app, "@bo");
        let open = app.mention_box.as_ref().unwrap();
        assert_eq!(open.query, "bo");
        assert_eq!(app.input.text(), "@");
        assert_eq!(shown(&app), ["bob", "bobby"]);
        // `j` and `k` are text, not motions, and the mode did not change.
        type_draft(&mut app, "jk");
        assert_eq!(app.mention_box.as_ref().unwrap().query, "bojk");
        assert_eq!(app.mode, Mode::Insert);
        assert_eq!(app.input.text(), "@");
    }

    #[test]
    fn move_and_pick() {
        let mut app = insert_app();
        type_draft(&mut app, "@bo");
        press(&mut app, "<Down>");
        press(&mut app, "<CR>");
        assert_eq!(app.input.text(), "@bobby ");
        assert!(!open(&app));
        assert_eq!(app.mode, Mode::Insert);
        // The other movement keys, wrapping at the ends.
        let mut app = insert_app();
        type_draft(&mut app, "@bo");
        press(&mut app, "<C-n>");
        assert_eq!(view(&app).unwrap().selected, 1);
        press(&mut app, "<Tab>");
        assert_eq!(view(&app).unwrap().selected, 0, "wraps");
        press(&mut app, "<S-Tab>");
        assert_eq!(view(&app).unwrap().selected, 1);
        press(&mut app, "<C-p>");
        press(&mut app, "<Up>");
        assert_eq!(view(&app).unwrap().selected, 1, "wraps backwards");
        press(&mut app, "<Left>");
        press(&mut app, "<Right>");
        assert_eq!(view(&app).unwrap().selected, 1, "one column: no effect");
    }

    #[test]
    fn a_dot_is_part_of_a_name_only_while_something_matches() {
        let mut app = insert_app();
        type_draft(&mut app, "@ana.");
        assert_eq!(app.mention_box.as_ref().unwrap().query, "ana.");
        assert_eq!(shown(&app), ["ana.silva"]);
        // A sentence ending right after a name that is not in the room.
        let mut app = insert_app();
        type_draft(&mut app, "@zed.");
        assert!(!open(&app));
        assert_eq!(app.input.text(), "@zed.");
        // And after a name that is, but with nothing longer that matches.
        let mut app = insert_app();
        type_draft(&mut app, "@carol.");
        assert!(!open(&app));
        assert_eq!(app.input.text(), "@carol.");
    }

    #[test]
    fn enter_on_an_empty_search_takes_the_first_entry() {
        let mut app = insert_app();
        press(&mut app, "@");
        press(&mut app, "<CR>");
        assert_eq!(app.input.text(), "@here ");
    }

    #[test]
    fn choosing_writes_the_sigil_and_the_name_and_a_space() {
        let mut app = insert_app();
        type_draft(&mut app, "thanks @car");
        press(&mut app, "<CR>");
        assert_eq!(app.input.text(), "thanks @carol ");
        let mut app = insert_app();
        type_draft(&mut app, "see #dev");
        press(&mut app, "<CR>");
        assert_eq!(app.input.text(), "see #dev-chat ");
        let mut app = insert_app();
        type_draft(&mut app, "@al");
        press(&mut app, "<CR>");
        assert_eq!(app.input.text(), "@all ");
        // Typing goes on after the mention.
        type_draft(&mut app, "ok");
        assert_eq!(app.input.text(), "@all ok");
    }

    #[test]
    fn in_the_middle_of_a_draft_no_second_space_is_added() {
        let mut app = insert_app();
        type_draft(&mut app, "a  b");
        press(&mut app, "<Left>");
        press(&mut app, "<Left>");
        type_draft(&mut app, "@car");
        press(&mut app, "<CR>");
        assert_eq!(app.input.text(), "a @carol b");
        assert_eq!(app.input.text_before_cursor(), "a @carol");
    }

    #[test]
    fn enter_with_no_match_closes_the_box_and_keeps_the_sigil() {
        let mut app = insert_app();
        type_draft(&mut app, "@zzz");
        assert!(shown(&app).is_empty());
        press(&mut app, "<CR>");
        assert!(!open(&app));
        assert_eq!(app.input.text(), "@");
    }

    #[test]
    fn a_character_that_is_not_part_of_a_name_falls_through() {
        let mut app = insert_app();
        type_draft(&mut app, "@ ");
        assert!(!open(&app));
        assert_eq!(app.input.text(), "@ ");
        let mut app = insert_app();
        type_draft(&mut app, "@bob ");
        assert!(!open(&app));
        assert_eq!(app.input.text(), "@bob ");
        let mut app = insert_app();
        type_draft(&mut app, "#ops)");
        assert_eq!(app.input.text(), "#ops)");
        // A paste with a space: the search first, then the pasted text.
        let mut app = insert_app();
        type_draft(&mut app, "@bo");
        update(&mut app, Action::Paste("b and more".to_string()));
        assert!(!open(&app));
        assert_eq!(app.input.text(), "@bob and more");
        // A paste that is all name takes the search instead.
        let mut app = insert_app();
        press(&mut app, "@");
        update(&mut app, Action::Paste("ana.si".to_string()));
        assert_eq!(app.mention_box.as_ref().unwrap().query, "ana.si");
        assert_eq!(app.input.text(), "@");
    }

    #[test]
    fn leaving_the_box_without_choosing() {
        let mut app = insert_app();
        type_draft(&mut app, "@bo");
        press(&mut app, "<Esc>");
        assert!(!open(&app));
        assert_eq!(app.input.text(), "@");
        assert_eq!(app.mode, Mode::Insert);
        let mut app = insert_app();
        type_draft(&mut app, "@bo");
        press(&mut app, "<C-c>");
        assert!(!open(&app));
        assert_eq!(app.input.text(), "@");
        assert_eq!(app.mode, Mode::Insert);
        // Backspace takes the sigil back; in a search it deletes a letter.
        let mut app = insert_app();
        type_draft(&mut app, "hi @");
        press(&mut app, "<BS>");
        assert!(!open(&app));
        assert_eq!(app.input.text(), "hi ");
        let mut app = insert_app();
        type_draft(&mut app, "@bo");
        press(&mut app, "<BS>");
        assert_eq!(app.mention_box.as_ref().unwrap().query, "b");
        assert_eq!(app.input.text(), "@");
    }

    #[test]
    fn the_two_boxes_are_never_open_together() {
        let mut app = insert_app();
        type_draft(&mut app, "@:");
        assert!(!open(&app));
        assert!(app.emoji_box.is_none());
        assert_eq!(app.input.text(), "@:");
        let mut app = insert_app();
        press(&mut app, ":");
        assert!(app.emoji_box.is_some());
        press(&mut app, "@");
        assert!(!open(&app), "the emoji box took the key");
        assert!(app.emoji_box.is_none());
        assert_eq!(app.input.text(), ":@");
    }

    #[test]
    fn leaving_insert_mode_closes_the_box() {
        let mut app = insert_app();
        type_draft(&mut app, "@b");
        app.mode = Mode::Normal;
        update(&mut app, Action::Clock(1));
        assert!(!open(&app));
    }

    #[test]
    fn the_member_list_arriving_keeps_the_selected_entry() {
        let mut app = people_app();
        app.focus = Focus::Input;
        app.mode = Mode::Insert;
        say(&mut app, "bob", 1);
        say(&mut app, "carol", 2);
        press(&mut app, "@");
        assert_eq!(shown(&app), ["here", "all", "carol", "bob"]);
        for _ in 0..3 {
            press(&mut app, "<Down>");
        }
        assert_eq!(
            view(&app).unwrap().entries[view(&app).unwrap().selected].name,
            "bob"
        );
        let room = app.current_room.clone().unwrap();
        loaded(&mut app, &room, &["alan", "bob", "carol", "dave"]);
        let now = view(&app).unwrap();
        assert_eq!(now.entries[now.selected].name, "bob", "{:?}", shown(&app));
        assert_eq!(app.mention_box.as_ref().unwrap().selected, now.selected);
        // A name that is gone leaves the selection inside the list.
        loaded(&mut app, &room, &["alan"]);
        let now = view(&app).unwrap();
        assert!(now.selected < now.entries.len());
    }

    #[test]
    fn the_box_prints_nothing_of_what_was_typed() {
        let mut app = insert_app();
        type_draft(&mut app, "@SENTINEL");
        let shown = format!("{:?}{:?}", app.mention_box, view(&app));
        assert!(!shown.contains("SENTINEL"), "{shown}");
    }
}
