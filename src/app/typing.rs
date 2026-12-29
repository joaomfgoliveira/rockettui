//! Typing indicators (`typing-indicators`): who else is typing, and telling the server when the
//! user is. State and rules only: the realtime task subscribes and sends, the event loop wakes the
//! reducer while something can expire.

use crate::app::{App, Mode};
use crate::data::RoomId;
use crate::realtime::TypingNotice;
use unicode_width::UnicodeWidthStr;

/// A person is shown this long after their last notice, and the user's own notice is taken back
/// this long after it was sent. The web client's value.
const TIMEOUT_SECS: i64 = 15;
/// The user's notice is sent again this long after the last one, while they keep typing.
const RENEW_SECS: i64 = 5;

#[derive(Default)]
pub struct Typing {
    pub others: Vec<Typer>,
    /// The notice the server holds for the user, and when it was sent.
    own: Option<(TypingNotice, i64)>,
    /// Notices for the event loop to send.
    pub outbox: Vec<TypingNotice>,
    /// The name the server expects from this user; unknown means nothing is sent.
    pub own_name: Option<String>,
}

pub struct Typer {
    room: RoomId,
    thread: Option<String>,
    name: String,
    until: i64,
}

impl Typing {
    /// Something here ends by itself, so the clock has to keep coming.
    pub fn pending(&self) -> bool {
        !self.others.is_empty() || self.own.is_some()
    }
}

/// The draft being written for others, when there is one.
pub struct Draft {
    room: RoomId,
    thread: Option<String>,
    text: String,
}

/// What the user is writing now: a new message or reply in the input bar in Insert mode. An edit
/// of a sent message is not one.
pub fn draft(app: &App) -> Option<Draft> {
    if app.mode != Mode::Insert || app.editing.is_some() {
        return None;
    }
    Some(Draft {
        room: app.current_room.clone()?,
        thread: app.input_target.parent_id().map(str::to_string),
        text: app.input.text().to_string(),
    })
}

/// After an action: tell the server the user started, goes on or stopped, from how the draft
/// changed since `before`.
pub fn sync(app: &mut App, before: Option<Draft>) {
    // Only the open room is followed: what was known of another one would never be taken back.
    let open = app.current_room.as_ref();
    app.typing.others.retain(|t| Some(&t.room) == open);
    let now = draft(app);
    let clock = app.clock_secs;
    let same_place = |n: &TypingNotice, d: &Draft| n.room == d.room.0 && n.thread == d.thread;

    let over = app.typing.own.as_ref().is_some_and(|(notice, at)| {
        clock - at >= TIMEOUT_SECS
            || now
                .as_ref()
                .is_none_or(|d| !same_place(notice, d) || d.text.trim().is_empty())
    });
    if over && let Some((mut notice, _)) = app.typing.own.take() {
        notice.typing = false;
        app.typing.outbox.push(notice);
    }

    let (Some(before), Some(now)) = (before, now) else {
        return;
    };
    // A draft that appears with a change of place was restored, not typed.
    let typed = before.room == now.room
        && before.thread == now.thread
        && before.text != now.text
        && !now.text.trim().is_empty();
    let due = app
        .typing
        .own
        .as_ref()
        .is_none_or(|(_, at)| clock - at >= RENEW_SECS);
    if !typed || !due || !app.settings.send_typing {
        return;
    }
    let Some(name) = app.typing.own_name.clone() else {
        return;
    };
    let notice = TypingNotice {
        room: now.room.0,
        thread: now.thread,
        name,
        typing: true,
    };
    app.typing.outbox.push(notice.clone());
    app.typing.own = Some((notice, clock));
}

/// Someone else started or stopped. The server echoes the user's own notices; those are ignored.
pub fn on_typing(app: &mut App, room: RoomId, thread: Option<String>, name: String, typing: bool) {
    if app.typing.own_name.as_ref() == Some(&name) || app.own_username.as_ref() == Some(&name) {
        return;
    }
    let until = app.clock_secs + TIMEOUT_SECS;
    let others = &mut app.typing.others;
    let at = others
        .iter()
        .position(|t| t.room == room && t.thread == thread && t.name == name);
    match (at, typing) {
        (Some(i), true) => others[i].until = until,
        (Some(i), false) => {
            others.remove(i);
        }
        (None, true) => others.push(Typer {
            room,
            thread,
            name,
            until,
        }),
        (None, false) => {}
    }
}

pub fn expire(app: &mut App) {
    let now = app.clock_secs;
    app.typing.others.retain(|t| t.until > now);
}

/// The line for the people typing in `room` (or its thread `thread`), at most `width` columns
/// when names are listed. `None` when nobody is.
pub fn line(app: &App, room: &RoomId, thread: Option<&str>, width: usize) -> Option<String> {
    let names: Vec<&str> = app
        .typing
        .others
        .iter()
        .filter(|t| &t.room == room && t.thread.as_deref() == thread)
        .map(|t| t.name.as_str())
        .collect();
    let named = match names.as_slice() {
        [] => return None,
        [one] => Some(format!("{one} is typing...")),
        [one, two] => Some(format!("{one}, {two} are typing...")),
        _ => None,
    };
    Some(
        named
            .filter(|text| text.width() <= width)
            .unwrap_or_else(|| {
                if names.len() == 1 {
                    "someone is typing...".to_string()
                } else {
                    "several people are typing...".to_string()
                }
            }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action::Action;
    use crate::app::update::update;
    use crate::test_util::{app_80x24, press, render_to_string};

    /// An app on its first room, at clock 100, that may send as `me`.
    fn app() -> App {
        let mut app = app_80x24();
        app.open_room(app.rooms[0].id.clone());
        update(&mut app, Action::Clock(100));
        update(&mut app, Action::TypingName("me".to_string()));
        app
    }

    fn sent(app: &mut App) -> Vec<bool> {
        std::mem::take(&mut app.typing.outbox)
            .iter()
            .map(|n| n.typing)
            .collect()
    }

    fn theirs(app: &mut App, thread: Option<&str>, name: &str, typing: bool) {
        let room = app.current_room.clone().expect("room");
        update(
            app,
            Action::RtTyping {
                room,
                thread: thread.map(str::to_string),
                name: name.to_string(),
                typing,
            },
        );
    }

    fn shown(app: &App, thread: Option<&str>) -> Option<String> {
        line(app, app.current_room.as_ref().expect("room"), thread, 60)
    }

    #[test]
    fn others_are_listed_by_count() {
        let mut app = app();
        theirs(&mut app, None, "alice", true);
        assert_eq!(shown(&app, None).as_deref(), Some("alice is typing..."));
        theirs(&mut app, None, "bob", true);
        assert_eq!(
            shown(&app, None).as_deref(),
            Some("alice, bob are typing...")
        );
        let many = Some("several people are typing...");
        let room = app.current_room.clone().expect("room");
        assert_eq!(line(&app, &room, None, 10).as_deref(), many, "no space");
        theirs(&mut app, None, "carol", true);
        assert_eq!(shown(&app, None).as_deref(), many);
    }

    #[test]
    fn a_notice_is_drawn_on_the_pane_border_and_moves_no_row() {
        let mut app = app();
        let before = render_to_string(&app, 80, 24);
        theirs(&mut app, None, "alice", true);
        let after = render_to_string(&app, 80, 24);
        assert!(after.contains("alice is typing..."), "{after}");
        let differ = before.lines().zip(after.lines()).filter(|(a, b)| a != b);
        assert_eq!(differ.count(), 1);
    }

    #[test]
    fn a_thread_notice_stays_with_the_thread() {
        let mut app = app();
        theirs(&mut app, Some("p1"), "alice", true);
        assert_eq!(shown(&app, None), None);
        assert!(shown(&app, Some("p1")).is_some());
    }

    #[test]
    fn leaving_the_room_forgets_who_was_typing_there() {
        let mut app = app();
        let first = app.current_room.clone().expect("room");
        theirs(&mut app, None, "alice", true);
        app.open_room(app.rooms[1].id.clone());
        update(&mut app, Action::Clock(101));
        app.open_room(first);
        assert_eq!(shown(&app, None), None);
    }

    #[test]
    fn a_reply_is_sent_for_its_thread() {
        let mut app = app();
        app.mode = Mode::Insert;
        app.input_target = crate::app::InputTarget::thread("p1".to_string());
        let before = draft(&app);
        app.input.insert_str("hi");
        sync(&mut app, before);
        assert_eq!(app.typing.outbox[0].thread.as_deref(), Some("p1"));
    }

    #[test]
    fn a_stop_silence_and_a_disconnect_end_it() {
        let mut app = app();
        theirs(&mut app, None, "alice", true);
        theirs(&mut app, None, "alice", false);
        assert_eq!(shown(&app, None), None);
        theirs(&mut app, None, "alice", true);
        update(&mut app, Action::Clock(114));
        assert!(shown(&app, None).is_some() && app.typing.pending());
        update(&mut app, Action::Clock(115));
        assert_eq!(shown(&app, None), None);
        assert!(!app.typing.pending());
        theirs(&mut app, None, "alice", true);
        update(&mut app, Action::RtDisconnected);
        assert_eq!(shown(&app, None), None);
    }

    #[test]
    fn the_users_own_echo_is_not_shown() {
        let mut app = app();
        theirs(&mut app, None, "me", true);
        assert_eq!(shown(&app, None), None);
    }

    #[test]
    fn typing_is_sent_once_and_renewed_after_five_seconds() {
        let mut app = app();
        press(&mut app, "i");
        assert_eq!(sent(&mut app), [] as [bool; 0]);
        press(&mut app, "hello");
        assert_eq!(sent(&mut app), [true]);
        update(&mut app, Action::Clock(105));
        press(&mut app, "x");
        assert_eq!(sent(&mut app), [true]);
    }

    #[test]
    fn leaving_insert_stops_and_keeps_the_draft() {
        let mut app = app();
        press(&mut app, "ihi<Esc>");
        assert_eq!(sent(&mut app), [true, false]);
        assert_eq!(app.input.text(), "hi");
        press(&mut app, "i<Esc>");
        assert_eq!(sent(&mut app), [] as [bool; 0], "nothing was typed");
    }

    #[test]
    fn sending_clearing_and_silence_stop() {
        let mut app = app();
        press(&mut app, "ihi<CR>");
        assert_eq!(sent(&mut app), [true, false]);
        press(&mut app, "a<BS>");
        assert_eq!(sent(&mut app), [true, false]);
        press(&mut app, "a");
        update(&mut app, Action::Clock(115));
        assert_eq!(sent(&mut app), [true, false]);
    }

    #[test]
    fn switching_room_stops_for_the_old_one() {
        let mut app = app();
        let old = app.current_room.clone().expect("room");
        press(&mut app, "ihi");
        app.typing.outbox.clear();
        let next = app.rooms[1].id.clone();
        let before = draft(&app);
        app.open_room(next);
        sync(&mut app, before);
        let notices = std::mem::take(&mut app.typing.outbox);
        assert_eq!(notices.len(), 1);
        assert!(!notices[0].typing && notices[0].room == old.0);
    }

    #[test]
    fn nothing_is_sent_when_off_unnamed_or_editing_a_command() {
        let mut off = app();
        off.settings.send_typing = false;
        press(&mut off, "ihi");
        theirs(&mut off, None, "alice", true);
        assert!(sent(&mut off).is_empty() && shown(&off, None).is_some());
        let mut unnamed = app();
        unnamed.typing.own_name = None;
        press(&mut unnamed, "ihi");
        assert!(sent(&mut unnamed).is_empty());
        let mut command = app();
        press(&mut command, ":help");
        assert!(sent(&mut command).is_empty());
    }
}
