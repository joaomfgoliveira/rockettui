//! Desktop notifications for live messages (`desktop-notifications`).
//!
//! `decide` is a pure function of the app state, the message and a clock: it says whether a live
//! message raises a notification and what it shows. `on_live_message` runs it for every live
//! message and turns a yes into `Effect::Notify`. Message text, authors and room names are private:
//! they live in a `Notice` only until the effect has run, and nothing here logs or formats them.
use super::App;
use crate::config::settings::{NotifyBody, NotifyKind};
use crate::data::{Message, MessageKind, Room, RoomId, RoomKind};
use crate::effect::Effect;
use crate::ui::sanitize::sanitize;
use std::time::{Duration, Instant};
use unicode_segmentation::UnicodeSegmentation;

/// After a room raised a notification, the rooms's next one waits this long.
pub const THROTTLE: Duration = Duration::from_secs(10);
/// The longest message text a notification carries, in characters.
const MAX_BODY_CHARS: usize = 200;
/// Shown when `body = "none"`.
const NO_BODY_TITLE: &str = "rockettui";
const NO_BODY_TEXT: &str = "New message";

/// One notification to show. Private text: the `Debug` prints lengths only.
#[derive(Clone, PartialEq)]
pub struct Notice {
    pub kind: NotifyKind,
    pub title: String,
    pub body: String,
}

impl std::fmt::Debug for Notice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Notice {{ kind: {:?}, title_len: {}, body_len: {} }}",
            self.kind,
            self.title.len(),
            self.body.len()
        )
    }
}

/// A live message arrived in a joined room: raise a notification when the rules say so.
pub fn on_live_message(app: &mut App, message: &Message) {
    let now = Instant::now();
    if let Some(notice) = decide(app, message, now) {
        app.notified_at.insert(message.room_id.clone(), now);
        app.effects.push(Effect::Notify(notice));
    }
}

/// The delivery failed: say so once, then stay quiet.
pub fn on_failed(app: &mut App) {
    if app.notify_failed {
        return;
    }
    app.notify_failed = true;
    app.status_msg = Some(super::StatusMsg::Error(
        "Desktop notifications are not available (is notify-send installed?)".to_string(),
    ));
}

/// Whether `message` raises a notification now, and what it shows. Reads the state, changes none.
pub fn decide(app: &App, message: &Message, now: Instant) -> Option<Notice> {
    let settings = &app.settings.notifications;
    if !settings.enabled || message.kind != MessageKind::Normal {
        return None;
    }
    // The stream also delivers an edit, a reaction and a thread parent's new reply count as an
    // update of the message: only a message seen for the first time notifies.
    if is_update(app, message) {
        return None;
    }
    let own = app.own_username.as_deref();
    if own == Some(message.author.as_str()) {
        return None;
    }
    let room = app.rooms.iter().find(|r| r.id == message.room_id)?;
    let kind = kind_of(app, room, message, own)?;
    if !settings.events.contains(kind) {
        return None;
    }
    // The server's mute and level only gate what is not addressed to the user.
    if matches!(kind, NotifyKind::Channel | NotifyKind::Thread) && !room.notify.allows_ordinary() {
        return None;
    }
    if app.focused && !settings.when_focused && app.current_room.as_ref() == Some(&room.id) {
        return None;
    }
    if let Some(last) = app.notified_at.get(&room.id)
        && now.saturating_duration_since(*last) < THROTTLE
    {
        return None;
    }
    Some(notice(settings.body, kind, room, message))
}

/// Whether the live message is an update of one that already arrived, not a new message: it is
/// marked edited, carries reactions, is a thread parent with replies, or is already held.
fn is_update(app: &App, message: &Message) -> bool {
    message.edited
        || !message.reactions.is_empty()
        || message.tcount > 0
        || super::messages::holds(app, &message.room_id, &message.id)
}

/// The one kind of a message: the most specific it fits. `None` for a reply in a thread the user
/// does not follow that does not name the user: it is not for them.
fn kind_of(app: &App, room: &Room, message: &Message, own: Option<&str>) -> Option<NotifyKind> {
    if own.is_some_and(|name| names_user(message, name)) {
        return Some(NotifyKind::Mention);
    }
    if names_user(message, "all") || names_user(message, "here") {
        return Some(NotifyKind::GroupMention);
    }
    if message.tmid.is_some() {
        return followed_reply(app, &room.id, room, message).then_some(NotifyKind::Thread);
    }
    if room.kind == RoomKind::DirectMessage {
        return Some(NotifyKind::Direct);
    }
    Some(NotifyKind::Channel)
}

/// Whether the message mentions `name`: by the server's list when it sent one, else by looking for
/// `@name` as a whole word in the text.
fn names_user(message: &Message, name: &str) -> bool {
    match &message.refs {
        Some(refs) => refs.mentions.iter().any(|m| m.eq_ignore_ascii_case(name)),
        None => mentions_word(&message.body, name),
    }
}

/// `@name` in `text`, not part of a longer word or name.
fn mentions_word(text: &str, name: &str) -> bool {
    let is_name_char = |c: char| c.is_alphanumeric() || matches!(c, '.' | '_' | '-');
    let lower = text.to_lowercase();
    let needle = format!("@{}", name.to_lowercase());
    let mut from = 0;
    while let Some(found) = lower[from..].find(&needle) {
        let start = from + found;
        let end = start + needle.len();
        let before_ok = lower[..start]
            .chars()
            .next_back()
            .is_none_or(|c| !is_name_char(c));
        // A `.` right after the name that ends the sentence (not followed by more name) is not
        // part of it.
        let mut rest = lower[end..].chars();
        let after_ok = match rest.next() {
            None => true,
            Some('.') => rest.next().is_none_or(|c| !is_name_char(c)),
            Some(c) => !is_name_char(c),
        };
        if before_ok && after_ok {
            return true;
        }
        from = end;
    }
    false
}

/// A reply in a thread the user follows: the held parent lists the user among its followers, or
/// the server counts the thread among the room's unread ones (it only does so for followed ones).
fn followed_reply(app: &App, room_id: &RoomId, room: &Room, message: &Message) -> bool {
    let Some(parent) = message.tmid.as_deref() else {
        return false;
    };
    let by_parent = app.own_user_id.as_deref().is_some_and(|own_id| {
        super::thread::held_message(app, room_id, parent).is_some_and(|m| m.followed_by(own_id))
    });
    by_parent || room.threads.unread.contains(parent)
}

fn notice(body: NotifyBody, kind: NotifyKind, room: &Room, message: &Message) -> Notice {
    if body == NotifyBody::None {
        return Notice {
            kind,
            title: NO_BODY_TITLE.to_string(),
            body: NO_BODY_TEXT.to_string(),
        };
    }
    let author = sanitize(&message.author);
    let title = if room.kind == RoomKind::DirectMessage {
        author.to_string()
    } else {
        format!("{author} in #{}", sanitize(&room.name))
    };
    let text = match body {
        NotifyBody::Full => one_line(&message.body, MAX_BODY_CHARS),
        _ => match kind {
            NotifyKind::Mention => "mentioned you",
            NotifyKind::GroupMention => "mentioned everyone",
            NotifyKind::Thread => "replied in a thread",
            NotifyKind::Direct => "sent you a message",
            NotifyKind::Channel => "wrote in the channel",
        }
        .to_string(),
    };
    Notice {
        kind,
        title,
        body: text,
    }
}

/// `text` sanitized, on one line and cut to `max` graphemes with an ellipsis.
fn one_line(text: &str, max: usize) -> String {
    let clean = sanitize(text).replace(['\n', '\r'], " ");
    let mut graphemes = clean.trim().graphemes(true);
    let mut out: String = graphemes.by_ref().take(max).collect();
    if graphemes.next().is_some() {
        out.push('\u{2026}');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::settings::{NotificationSettings, NotifyEvents};
    use crate::data::{NotifyLevel, NotifyPrefs, Refs, SendState, Unread};
    use ratatui::layout::Size;

    fn room(id: &str, kind: RoomKind) -> Room {
        Room {
            id: RoomId(id.to_string()),
            name: id.to_string(),
            kind,
            encrypted: false,
            private: false,
            unread: Unread::default(),
            last_seen: None,
            last_activity: 0,
            threads: Default::default(),
            info: Default::default(),
            notify: Default::default(),
        }
    }

    fn message(room: &str, author: &str, body: &str) -> Message {
        Message {
            id: "m1".to_string(),
            room_id: RoomId(room.to_string()),
            author: author.to_string(),
            ts: 1,
            body: body.to_string(),
            kind: MessageKind::Normal,
            send: SendState::Sent,
            edited: false,
            plain_text: true,
            reactions: Vec::new(),
            tmid: None,
            tshow: false,
            tcount: 0,
            tlm: None,
            followers: None,
            refs: None,
            attachments: Vec::new(),
            quote: None,
            previews: Vec::new(),
            blocks: Vec::new(),
        }
    }

    fn app_with(kinds: &[NotifyKind]) -> App {
        let mut app = App::new(Size::new(80, 24));
        app.own_username = Some("me".to_string());
        app.rooms = vec![
            room("chan", RoomKind::Channel),
            room("dm", RoomKind::DirectMessage),
        ];
        app.settings.notifications = NotificationSettings {
            events: NotifyEvents::of(kinds),
            ..NotificationSettings::default()
        };
        app
    }

    fn all() -> App {
        app_with(&NotifyKind::ALL)
    }

    fn kind_for(app: &App, m: &Message) -> Option<NotifyKind> {
        decide(app, m, Instant::now()).map(|n| n.kind)
    }

    fn with_refs(mut m: Message, names: &[&str]) -> Message {
        m.refs = Some(Refs {
            mentions: names.iter().map(|n| (*n).to_string()).collect(),
            channels: Vec::new(),
        });
        m
    }

    #[test]
    fn kinds_follow_precedence() {
        let app = all();
        let in_dm = message("dm", "alice", "hi @me");
        assert_eq!(kind_for(&app, &in_dm), Some(NotifyKind::Mention));
        let all_chan = message("chan", "alice", "@all standup");
        assert_eq!(kind_for(&app, &all_chan), Some(NotifyKind::GroupMention));
        assert_eq!(
            kind_for(&app, &message("chan", "alice", "plain")),
            Some(NotifyKind::Channel)
        );
        assert_eq!(
            kind_for(&app, &message("dm", "alice", "plain")),
            Some(NotifyKind::Direct)
        );
    }

    #[test]
    fn the_server_mention_list_wins_over_the_text() {
        let app = all();
        let listed = with_refs(message("chan", "alice", "hello"), &["me"]);
        assert_eq!(kind_for(&app, &listed), Some(NotifyKind::Mention));
        // A list that does not hold the user means no mention, whatever the text looks like.
        let other = with_refs(message("chan", "alice", "@me"), &["bob"]);
        assert_eq!(kind_for(&app, &other), Some(NotifyKind::Channel));
        let group = with_refs(message("chan", "alice", "x"), &["here"]);
        assert_eq!(kind_for(&app, &group), Some(NotifyKind::GroupMention));
    }

    #[test]
    fn the_text_scan_needs_a_whole_name() {
        assert!(mentions_word("hey @me, look", "me"));
        assert!(mentions_word("@ME", "me"));
        assert!(!mentions_word("mail me@home", "me"));
        assert!(!mentions_word("@melissa", "me"));
        assert!(!mentions_word("@me_too", "me"));
        assert!(mentions_word("a @me. b", "me"));
    }

    #[test]
    fn only_the_chosen_kinds_notify() {
        let default = app_with(&[NotifyKind::Direct, NotifyKind::Mention]);
        assert!(kind_for(&default, &message("dm", "alice", "hi")).is_some());
        assert!(kind_for(&default, &message("chan", "alice", "hi")).is_none());
        let mut off = all();
        off.settings.notifications.enabled = false;
        assert!(kind_for(&off, &message("dm", "alice", "hi")).is_none());
    }

    #[test]
    fn the_default_settings_notify_for_a_dm_and_a_mention() {
        let mut app = all();
        app.settings.notifications = NotificationSettings::default();
        assert!(kind_for(&app, &message("dm", "alice", "hi")).is_some());
        assert!(kind_for(&app, &message("chan", "alice", "@me")).is_some());
        assert!(kind_for(&app, &message("chan", "alice", "hi")).is_none());
    }

    #[test]
    fn server_mute_and_level_gate_only_ordinary_messages() {
        let mut app = all();
        app.rooms[0].notify = NotifyPrefs {
            muted: true,
            level: NotifyLevel::All,
        };
        assert!(kind_for(&app, &message("chan", "alice", "plain")).is_none());
        assert_eq!(
            kind_for(&app, &message("chan", "alice", "@me")),
            Some(NotifyKind::Mention)
        );
        app.rooms[0].notify = NotifyPrefs {
            muted: false,
            level: NotifyLevel::Mentions,
        };
        assert!(kind_for(&app, &message("chan", "alice", "plain")).is_none());
        app.rooms[0].notify = NotifyPrefs::default();
        assert!(kind_for(&app, &message("chan", "alice", "plain")).is_some());
    }

    #[test]
    fn a_followed_thread_reply_is_a_thread() {
        let mut app = all();
        let mut reply = message("chan", "alice", "in the thread");
        reply.tmid = Some("p1".to_string());
        // A thread the user does not follow is silent, in a channel and in a DM alike.
        assert_eq!(kind_for(&app, &reply), None);
        let mut dm_reply = message("dm", "alice", "in the thread");
        dm_reply.tmid = Some("p2".to_string());
        assert_eq!(kind_for(&app, &dm_reply), None);
        // Unless it names the user.
        let mut named = message("chan", "alice", "@me in the thread");
        named.tmid = Some("p1".to_string());
        assert_eq!(kind_for(&app, &named), Some(NotifyKind::Mention));
        app.rooms[0].threads.unread.insert("p1".to_string());
        assert_eq!(kind_for(&app, &reply), Some(NotifyKind::Thread));
        // A muted room silences a thread reply too.
        app.rooms[0].notify.muted = true;
        assert!(kind_for(&app, &reply).is_none());
    }

    #[test]
    fn an_update_of_a_message_is_not_a_new_message() {
        let app = all();
        let mut edited = message("dm", "alice", "hi (fixed)");
        edited.edited = true;
        assert!(kind_for(&app, &edited).is_none());
        let mut reacted = message("dm", "alice", "hi");
        reacted.reactions = vec![crate::data::Reaction {
            name: "+1".to_string(),
            users: vec!["bob".to_string()],
        }];
        assert!(kind_for(&app, &reacted).is_none());
        let mut parent = message("chan", "alice", "@me thread start");
        parent.tcount = 2;
        assert!(kind_for(&app, &parent).is_none());
        // A second delivery of a message the room already holds is no new message either.
        let mut held = all();
        let m = message("dm", "alice", "hi");
        held.messages.insert(m.room_id.clone(), vec![m.clone()]);
        assert!(kind_for(&held, &m).is_none());
    }

    #[test]
    fn own_and_system_messages_are_silent() {
        let app = all();
        assert!(kind_for(&app, &message("dm", "me", "hi")).is_none());
        let mut system = message("dm", "alice", "joined");
        system.kind = MessageKind::System;
        assert!(kind_for(&app, &system).is_none());
        // A room the app does not list raises nothing.
        assert!(kind_for(&app, &message("elsewhere", "alice", "hi")).is_none());
    }

    #[test]
    fn the_open_room_is_silent_only_while_focused() {
        let mut app = all();
        app.current_room = Some(RoomId("dm".to_string()));
        let m = message("dm", "alice", "hi");
        assert!(kind_for(&app, &m).is_none(), "no focus report: focused");
        app.focused = false;
        assert!(kind_for(&app, &m).is_some());
        app.focused = true;
        assert!(kind_for(&app, &m).is_none());
        // Another room still notifies while focused.
        assert!(kind_for(&app, &message("chan", "alice", "@me")).is_some());
        app.settings.notifications.when_focused = true;
        assert!(kind_for(&app, &m).is_some());
        app.focused = false;
        app.settings.notifications.when_focused = false;
        assert!(kind_for(&app, &m).is_some());
    }

    #[test]
    fn a_fresh_app_is_silent_for_the_open_room() {
        // A terminal sends no focus event at launch: the app must already assume focus.
        let mut app = all();
        assert!(app.focused);
        app.current_room = Some(RoomId("dm".to_string()));
        let mention = message("dm", "alice", "hi @me");
        assert!(kind_for(&app, &mention).is_none());
    }

    #[test]
    fn a_room_is_throttled_on_its_own() {
        let mut app = all();
        let m = message("dm", "alice", "hi");
        let t0 = Instant::now();
        assert!(decide(&app, &m, t0).is_some());
        app.notified_at.insert(RoomId("dm".to_string()), t0);
        assert!(decide(&app, &m, t0 + Duration::from_secs(1)).is_none());
        assert!(
            decide(
                &app,
                &message("chan", "alice", "@me"),
                t0 + Duration::from_secs(1)
            )
            .is_some()
        );
        assert!(decide(&app, &m, t0 + THROTTLE).is_some());
    }

    #[test]
    fn a_burst_raises_one_effect() {
        let mut app = all();
        for i in 0..10 {
            let mut m = message("dm", "alice", "hi");
            m.id = format!("m{i}");
            on_live_message(&mut app, &m);
        }
        let notifies = app
            .effects
            .iter()
            .filter(|e| matches!(e, Effect::Notify(_)))
            .count();
        assert_eq!(notifies, 1);
    }

    #[test]
    fn content_follows_the_body_mode() {
        let mut app = all();
        let m = message("chan", "alice", "@me look\u{7}\nat this");
        let sender = decide(&app, &m, Instant::now()).unwrap();
        assert_eq!(sender.title, "alice in #chan");
        assert_eq!(sender.body, "mentioned you");
        app.settings.notifications.body = NotifyBody::Full;
        let full = decide(&app, &m, Instant::now()).unwrap();
        assert_eq!(full.body, "@me look at this");
        app.settings.notifications.body = NotifyBody::None;
        let none = decide(&app, &m, Instant::now()).unwrap();
        assert_eq!(none.title, NO_BODY_TITLE);
        assert_eq!(none.body, NO_BODY_TEXT);
        let dm = decide(&all(), &message("dm", "alice", "x"), Instant::now()).unwrap();
        assert_eq!(dm.title, "alice");
        assert_eq!(dm.body, "sent you a message");
    }

    #[test]
    fn long_text_is_cut_with_an_ellipsis() {
        let long = "e\u{301}".repeat(300);
        let cut = one_line(&long, MAX_BODY_CHARS);
        assert_eq!(cut.graphemes(true).count(), MAX_BODY_CHARS + 1);
        assert!(cut.ends_with('\u{2026}'));
        assert_eq!(one_line("short", MAX_BODY_CHARS), "short");
    }

    #[test]
    fn the_notice_debug_prints_no_text() {
        let n = Notice {
            kind: NotifyKind::Mention,
            title: "SECRET-TITLE".to_string(),
            body: "SECRET-BODY".to_string(),
        };
        let shown = format!("{n:?} {n:#?}");
        assert!(!shown.contains("SECRET"));
    }

    fn notifies(app: &App) -> usize {
        app.effects
            .iter()
            .filter(|e| matches!(e, Effect::Notify(_)))
            .count()
    }

    #[test]
    fn the_reducer_notifies_for_a_room_that_is_not_loaded() {
        use crate::action::Action;
        use crate::app::update::update;
        let mut app = all();
        update(&mut app, Action::RtMessage(message("dm", "alice", "hi")));
        assert_eq!(notifies(&app), 1);
    }

    #[test]
    fn the_reducer_notifies_for_a_thread_reply_kept_out_of_the_main_flow() {
        use crate::action::Action;
        use crate::app::update::update;
        let mut app = all();
        app.rooms[0].threads.unread.insert("p1".to_string());
        let mut reply = message("chan", "alice", "in the thread");
        reply.tmid = Some("p1".to_string());
        assert!(!reply.in_main_flow());
        update(&mut app, Action::RtMessage(reply));
        assert_eq!(notifies(&app), 1);
    }

    #[test]
    fn focus_actions_set_the_flag() {
        use crate::action::Action;
        use crate::app::update::update;
        let mut app = all();
        update(&mut app, Action::Focus(true));
        assert!(app.focused);
        update(&mut app, Action::Focus(false));
        assert!(!app.focused);
    }

    #[test]
    fn regained_focus_silences_the_open_room_again() {
        use crate::action::Action;
        use crate::app::update::update;
        let mut app = all();
        app.current_room = Some(RoomId("dm".to_string()));
        let mention = message("dm", "alice", "hi @me");
        update(&mut app, Action::Focus(false));
        assert!(kind_for(&app, &mention).is_some());
        update(&mut app, Action::Focus(true));
        assert!(kind_for(&app, &mention).is_none());
    }

    #[test]
    fn a_failure_is_reported_once() {
        let mut app = all();
        on_failed(&mut app);
        assert!(app.status_msg.is_some());
        app.status_msg = None;
        on_failed(&mut app);
        assert!(app.status_msg.is_none());
    }
}
