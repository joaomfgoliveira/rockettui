//! Quoting a message (`quote_message`, `gq`; `cancel_quote`, `<C-q>`).
//!
//! The quote is a field of the draft it was made for (`InputBuffer::quote`), so it moves with that
//! draft everywhere the text moves: another room, a thread reply, closing the pane. This module
//! only decides what can be quoted and sets or drops the field; sending it is `app::send`.
//!
//! Rules this module keeps:
//! - a message is quoted from the focused pane: the main flow quotes into the room's draft, the
//!   thread pane into that thread's reply draft;
//! - a system message, a deleted message and a message still being sent are refused with a status
//!   message, and so is an encrypted room; nothing changes when it refuses;
//! - quoting again replaces the pending quote of that draft;
//! - the quoted text is message content: kept in memory only, cut to `MAX_QUOTED_BYTES`, never
//!   logged.

use crate::app::input_buf::PendingQuote;
use crate::app::{App, Focus, InputTarget, Mode, StatusMsg, messages, thread};
use crate::data::{Message, MessageKind, Room, RoomKind};
use crate::effect::Effect;

/// Most bytes of the quoted text kept in the draft: what the quote block shows is far less.
const MAX_QUOTED_BYTES: usize = 1000;

/// The server's own address (`Site_Url`): where the quote link has to start for the server to
/// recognise it. Not the address the client connects to, which can differ (a proxy, another name).
#[derive(Clone, Default, PartialEq)]
pub enum SiteUrl {
    /// Not asked for yet, or the last answer failed: the next quote asks again.
    #[default]
    NotLoaded,
    /// Asked for, no answer yet.
    Loading,
    /// The address, without a trailing slash.
    Known(String),
}

/// Redacting `Debug`: which state, never the address.
impl std::fmt::Debug for SiteUrl {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SiteUrl::NotLoaded => write!(f, "SiteUrl::NotLoaded"),
            SiteUrl::Loading => write!(f, "SiteUrl::Loading"),
            SiteUrl::Known(_) => write!(f, "SiteUrl::Known"),
        }
    }
}

/// Ask for the server's address when it is not known and no request is on its way.
pub fn ensure_site_url(app: &mut App) {
    if app.site_url == SiteUrl::NotLoaded {
        app.site_url = SiteUrl::Loading;
        app.effects.push(Effect::LoadSiteUrl);
    }
}

/// The answer to `Effect::LoadSiteUrl`: the address, or `None` when it could not be had.
pub fn on_site_url(app: &mut App, url: Option<String>) {
    app.site_url = match url {
        Some(url) => SiteUrl::Known(url),
        None => SiteUrl::NotLoaded,
    };
}

/// A path segment with everything but letters, digits and `-._~` written as `%XX`.
fn encode_segment(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// The permalink of message `message_id` of `room` on the server at `site`, the way the web client
/// writes it: `<site>/channel/<name>?msg=<id>`, `group` for a private room, and `direct` with the
/// room id for a direct message.
pub fn permalink(site: &str, room: &Room, message_id: &str) -> String {
    let (kind, who) = match (room.kind, room.private) {
        (RoomKind::DirectMessage, _) => ("direct", room.id.0.as_str()),
        (_, true) => ("group", room.name.as_str()),
        _ => ("channel", room.name.as_str()),
    };
    format!(
        "{site}/{kind}/{}?msg={}",
        encode_segment(who),
        encode_segment(message_id)
    )
}

/// The link of the message `pending` quotes, when the server's address and the room are known.
pub fn link_for(app: &App, pending: &PendingQuote) -> Option<String> {
    let SiteUrl::Known(site) = &app.site_url else {
        return None;
    };
    let room = app.rooms.iter().find(|r| r.id == pending.room)?;
    Some(permalink(site, room, &pending.message_id))
}

/// The text that goes to the server for `message`: its own text, with the quote link and a space in
/// front of it when it quotes. The draft and the row never hold the link.
pub fn wire_text(message: &Message) -> String {
    wire_text_of(message.quote.as_deref(), &message.body)
}

/// `wire_text` for a `body` that is not the row's own: the caption of an upload.
pub fn wire_text_of(quote: Option<&crate::data::Quote>, body: &str) -> String {
    match quote {
        Some(q) => format!("[ ]({}) {}", q.link, body),
        None => body.to_string(),
    }
}

/// The message under the cursor of the focused pane, when that pane is the main flow or the open
/// thread. Nothing in any other pane or mode.
fn under_cursor(app: &App) -> Option<&Message> {
    if app.mode != Mode::Normal {
        return None;
    }
    let room = app.current_room.as_ref()?;
    match app.focus {
        Focus::Messages => app
            .messages
            .get(room)
            .and_then(|held| held.get(messages::view(app, room).cursor)),
        Focus::Thread => thread::under_pane_cursor(app, room),
        _ => None,
    }
}

/// True when the message under the cursor can be quoted: what the context popup checks before it
/// lists the action. An ordinary message that is not still being sent.
pub fn quotable_under_cursor(app: &App) -> bool {
    under_cursor(app).is_some_and(|m| m.kind == MessageKind::Normal && !m.send.is_unsent())
}

/// `quote_message`: make the message under the cursor the quote of the draft of the focused pane
/// and move to the input bar in Insert mode.
pub fn start(app: &mut App) {
    if app.mode != Mode::Normal {
        return;
    }
    let Some(room) = app.current_room.clone() else {
        return;
    };
    let Some(message) = under_cursor(app) else {
        return;
    };
    if message.kind != MessageKind::Normal || message.send.is_unsent() {
        app.status_msg = Some(StatusMsg::Info("This message cannot be quoted".to_string()));
        return;
    }
    if app.rooms.iter().any(|r| r.id == room && r.encrypted) {
        app.status_msg = Some(StatusMsg::Error("encrypted, not supported".into()));
        return;
    }
    let mut text = message.body.clone();
    if text.len() > MAX_QUOTED_BYTES {
        let mut end = MAX_QUOTED_BYTES;
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        text.truncate(end);
    }
    let quote = PendingQuote {
        room: room.clone(),
        message_id: message.id.clone(),
        author: message.author.clone(),
        text,
    };
    // The pane decides which draft the quote belongs to, as it does for `i`.
    let target = match (&app.thread, app.focus) {
        (Some(pane), Focus::Thread) => InputTarget::thread(pane.parent_id.clone()),
        _ => InputTarget::Room,
    };
    ensure_site_url(app);
    thread::retarget(app, target);
    app.input.set_quote(quote);
    app.prev_focus = app.focus;
    app.focus = Focus::Input;
    app.mode = Mode::Insert;
}

/// `cancel_quote`: in Insert mode, drop the quote of the draft being written and keep its text.
/// With no quote pending nothing happens.
pub fn cancel(app: &mut App) {
    if app.mode != Mode::Insert {
        return;
    }
    app.input.take_quote();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{DraftKey, StatusMsg};
    use crate::data::{Message, MessageKind, RoomId, SendState};
    use crate::test_util::{app_80x24, press, sample_message};

    fn general() -> RoomId {
        RoomId("general".to_string())
    }

    fn held(id: &str, author: &str, body: &str) -> Message {
        Message {
            room_id: general(),
            author: author.to_string(),
            body: body.to_string(),
            send: SendState::Sent,
            ts: i64::MAX / 4,
            ..sample_message(id)
        }
    }

    /// `general` open with `msgs` loaded, the messages pane focused, the cursor on the newest.
    fn app_with(msgs: Vec<Message>) -> App {
        let mut app = app_80x24();
        app.open_room(general());
        app.messages.insert(general(), msgs);
        app.msg_views.remove(&general());
        app.focus = Focus::Messages;
        app
    }

    fn pending(app: &App) -> Option<&PendingQuote> {
        app.input.quote()
    }

    #[test]
    fn gq_quotes_the_message_under_the_cursor_and_starts_typing() {
        let mut app = app_with(vec![held("m-1", "bob", "deploy at 5")]);
        press(&mut app, "gq");
        assert_eq!(app.mode, Mode::Insert);
        assert_eq!(app.focus, Focus::Input);
        let q = pending(&app).expect("a pending quote");
        assert_eq!(q.message_id, "m-1");
        assert_eq!(q.author, "bob");
        assert_eq!(q.text, "deploy at 5");
        assert_eq!(q.room, general());
        assert!(app.input.is_empty(), "the draft text is untouched");
        assert_eq!(app.input_target, InputTarget::Room);
    }

    #[test]
    fn a_system_message_a_deleted_one_and_one_being_sent_are_refused() {
        for (kind, send) in [
            (MessageKind::System, SendState::Sent),
            (MessageKind::Deleted, SendState::Sent),
            (MessageKind::Normal, SendState::Queued { reconcile: false }),
        ] {
            let mut app = app_with(vec![Message {
                kind,
                send,
                ..held("m-1", "bob", "x")
            }]);
            press(&mut app, "gq");
            assert_eq!(app.mode, Mode::Normal, "{kind:?}");
            assert!(pending(&app).is_none(), "{kind:?}");
            assert!(app.status_msg.is_some(), "{kind:?}");
        }
    }

    #[test]
    fn an_encrypted_room_is_refused() {
        let mut app = app_with(vec![held("m-1", "bob", "x")]);
        for room in &mut app.rooms {
            room.encrypted = true;
        }
        press(&mut app, "gq");
        assert_eq!(app.mode, Mode::Normal);
        assert!(pending(&app).is_none());
        assert!(matches!(app.status_msg, Some(StatusMsg::Error(_))));
    }

    #[test]
    fn quoting_again_replaces_the_pending_quote() {
        let mut app = app_with(vec![held("m-1", "bob", "one"), held("m-2", "carol", "two")]);
        press(&mut app, "gq<Esc>k");
        assert_eq!(pending(&app).expect("first").author, "carol");
        press(&mut app, "gq");
        let q = pending(&app).expect("second");
        assert_eq!((q.author.as_str(), q.message_id.as_str()), ("bob", "m-1"));
    }

    #[test]
    fn cancel_drops_the_quote_and_keeps_the_text() {
        let mut app = app_with(vec![held("m-1", "bob", "x")]);
        press(&mut app, "gqok");
        assert!(pending(&app).is_some());
        press(&mut app, "<C-q>");
        assert!(pending(&app).is_none());
        assert_eq!(app.input.text(), "ok");
        assert_eq!(app.mode, Mode::Insert);
        // With none pending it does nothing.
        press(&mut app, "<C-q>");
        assert_eq!(app.input.text(), "ok");
    }

    #[test]
    fn escape_keeps_the_quote_and_the_text() {
        let mut app = app_with(vec![held("m-1", "bob", "x")]);
        press(&mut app, "gqok<Esc>");
        assert_eq!(app.mode, Mode::Normal);
        assert!(pending(&app).is_some());
        press(&mut app, "i");
        assert!(pending(&app).is_some());
        assert_eq!(app.input.text(), "ok");
    }

    #[test]
    fn a_quote_with_no_text_is_kept_and_nothing_is_sent() {
        let mut app = app_with(vec![held("m-1", "bob", "x")]);
        press(&mut app, "gq<CR>");
        assert!(pending(&app).is_some(), "the quote is kept");
        assert!(
            app.messages[&general()].iter().all(|m| m.id == "m-1"),
            "nothing was queued"
        );
    }

    #[test]
    fn the_quote_moves_with_its_room_draft() {
        let mut app = app_with(vec![held("m-1", "bob", "x")]);
        press(&mut app, "gqok<Esc>");
        // Another room: the draft, quote and all, is stored under `general`.
        let other = app
            .rooms
            .iter()
            .map(|r| r.id.clone())
            .find(|id| *id != general())
            .expect("another room");
        app.open_room(other);
        assert!(app.input.quote().is_none(), "the other room has no quote");
        assert!(
            app.drafts[&DraftKey::room(general())].quote().is_some(),
            "kept with its draft"
        );
        app.open_room(general());
        assert!(pending(&app).is_some());
        assert_eq!(app.input.text(), "ok");
    }

    #[test]
    fn a_quote_with_no_text_survives_a_room_switch() {
        let mut app = app_with(vec![held("m-1", "bob", "x")]);
        press(&mut app, "gq<Esc>");
        let other = app
            .rooms
            .iter()
            .map(|r| r.id.clone())
            .find(|id| *id != general())
            .expect("another room");
        app.open_room(other);
        app.open_room(general());
        assert!(
            pending(&app).is_some(),
            "a quote alone is a draft worth keeping"
        );
    }

    #[test]
    fn from_the_thread_pane_the_quote_belongs_to_the_thread_draft() {
        let mut app = app_with(vec![Message {
            tcount: 1,
            ..held("p-1", "bob", "parent text")
        }]);
        // A quote in the room's own draft first.
        press(&mut app, "gqroom<Esc>");
        press(&mut app, "gt");
        assert_eq!(app.focus, Focus::Thread);
        press(&mut app, "gq");
        assert_eq!(
            app.input_target,
            InputTarget::thread("p-1".to_string()),
            "the pane decides the draft"
        );
        assert_eq!(pending(&app).expect("thread quote").message_id, "p-1");
        assert!(
            app.input.is_empty(),
            "the thread draft holds the quote, not the room's text"
        );
        let room_draft = &app.drafts[&DraftKey::room(general())];
        assert_eq!(room_draft.text(), "room");
        assert!(room_draft.quote().is_some(), "the room keeps its own quote");
    }

    #[test]
    fn the_context_check_follows_the_message_under_the_cursor() {
        let mut app = app_with(vec![held("m-1", "bob", "x")]);
        assert!(quotable_under_cursor(&app));
        app.messages.get_mut(&general()).expect("room")[0].kind = MessageKind::System;
        assert!(!quotable_under_cursor(&app));
    }

    #[test]
    fn long_quoted_text_is_cut() {
        let mut app = app_with(vec![held("m-1", "bob", &"é".repeat(2000))]);
        press(&mut app, "gq");
        let q = pending(&app).expect("quote");
        assert!(q.text.len() <= MAX_QUOTED_BYTES);
        assert!(q.text.chars().all(|c| c == 'é'), "cut on a character");
    }

    #[test]
    fn debug_of_a_pending_quote_prints_lengths_only() {
        let mut app = app_with(vec![held("m-1", "SENTINEL-AUTHOR", "SENTINEL-TEXT")]);
        press(&mut app, "gq");
        let shown = format!("{:?}", pending(&app).expect("quote"));
        assert!(!shown.contains("SENTINEL"), "{shown}");
    }
}
