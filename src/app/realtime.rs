//! What the reducer does with realtime events (`realtime-ddp`). Pure: no IO, no clock.
//!
//! The realtime task owns the socket and the timing; it only sends `Action`s. The decisions
//! about state live here:
//! - a live message is appended only to a room whose history is Loaded; for any other room the
//!   history fetch on first open brings it, and only the unread flag (from the subscription
//!   update) changes, so a live message never makes an unopened room look loaded;
//! - after a reconnect the open room refetches its newest page and every other loaded room is
//!   marked stale (`App.stale`), refetched when it is next opened (`history::on_open`).

use crate::app::history::{self, HistoryState};
use crate::app::{App, RtState, messages, read, sidebar, thread};
use crate::data::{Message, RoomId, UnreadUpdate};

/// A new message arrived live. It joins the room only when the room's history is Loaded, through
/// `messages::merge_incoming` (a held id is never duplicated, an echo of a pending send confirms
/// it in place). A reader at the bottom keeps following; a reader scrolled up stays on the same
/// message, because an append shifts no index.
pub fn on_message(app: &mut App, message: Message) {
    let room = message.room_id.clone();
    // Before any early return: a room not loaded yet and a thread reply notify too.
    super::notify::on_live_message(app, &message);
    if !matches!(app.history.get(&room), Some(HistoryState::Loaded { .. })) {
        return;
    }
    // The open thread takes what is its own: a new reply, or an update of a message it holds.
    thread::on_live_message(app, &message);
    // A thread reply that is not also shown in the channel never joins the main flow: it moves no
    // cursor, no divider and no follow rule. A parent's reply count is not bumped here: the server
    // sends the parent's own update just before the reply (measured on 8.9.1 and 9.0.0) and that
    // value is the one to show; adding one here would count the reply twice.
    if !message.in_main_flow() {
        return;
    }
    // An update of a thread parent the room does not hold (an old thread got a reply) is not a new
    // message: it must not be appended at the bottom of the room.
    if message.tcount > 0 && !messages::holds(app, &room, &message.id) {
        return;
    }
    // A held server message whose text, edited state or reactions changed is an update (an edit or
    // a reaction): replace it in place.
    if messages::is_update(app, &room, &message) {
        messages::replace_updated(app, &room, message);
        return;
    }
    // A detached room shows older history: a new message would sit after a gap (`app::jump`).
    if super::jump::is_detached(app, &room) {
        return;
    }
    let at_bottom = messages::is_at_bottom(app, &room);
    let author = message.author.clone();
    let id = message.id.clone();
    if messages::merge_incoming(app, &room, message) == messages::Merge::Appended {
        read::on_live_message(app, &room, &id, &author);
        if at_bottom {
            messages::follow_newest(app, &room);
        }
    }
}

/// A message of `room` was deleted: a held server message becomes a tombstone. A room that is not
/// loaded, an unknown id and a pending local row are ignored.
pub fn on_deleted(app: &mut App, room: &RoomId, id: &str) {
    thread::on_deleted(app, room, id);
    messages::tombstone(app, room, id);
}

/// The server reported the unread state of one subscription (set, or cleared by another client).
/// The room moves between the sidebar sections, so the cursor is put back on the room it was on.
/// An open room stays flagged until the server says otherwise.
pub fn on_subscription(app: &mut App, room: &RoomId, update: UnreadUpdate) {
    let selected = sidebar::selected_room(app);
    let Some(held) = app.rooms.iter_mut().find(|r| &r.id == room) else {
        return;
    };
    let before = (held.unread, held.threads.clone());
    held.threads.merge(&update.threads);
    held.unread.merge(update);
    if (held.unread, &held.threads) == (before.0, &before.1) {
        return;
    }
    if held.unread.is_unread() {
        read::on_unread(app, room);
    }
    // The thread the user is looking at got a reply: the wait for reading it restarts.
    let focused_thread_unread = app.focus == crate::app::Focus::Thread
        && app.thread.as_ref().is_some_and(|pane| {
            &pane.room == room
                && app
                    .rooms
                    .iter()
                    .any(|r| &r.id == room && r.threads.is_unread(&pane.parent_id))
        });
    if focused_thread_unread {
        read::thread_restart(app);
    }
    let moved = selected.and_then(|id| {
        sidebar::rows(app).iter().position(
            |row| matches!(row, sidebar::SidebarRow::Room { id: row_id, .. } if *row_id == id),
        )
    });
    match moved {
        Some(index) => app.sidebar.cursor = index,
        None => sidebar::on_rows_changed(app),
    }
}

/// The connection is live. Messages may have been posted while it was not (an outage, `:reconnect`,
/// or the moment between a room's first fetch and the first connection), so every connection runs
/// gap recovery: the open room refetches its newest page now and every other loaded room is marked
/// stale. At startup no room is loaded yet, so that costs nothing.
pub fn on_connected(app: &mut App) {
    // After an outage the statuses were dropped (`on_disconnected`); ask for them again. At startup
    // the room list asks for them itself.
    let reconnected = app.rt == RtState::Reconnecting;
    app.rt = RtState::Live;
    if reconnected {
        super::presence::request(app);
    }
    app.notified_at.clear();
    let loaded: Vec<RoomId> = app
        .history
        .iter()
        .filter(|(_, state)| matches!(state, HistoryState::Loaded { .. }))
        .map(|(id, _)| id.clone())
        .collect();
    for id in loaded {
        if app.current_room.as_ref() == Some(&id) {
            history::refetch_newest(app, &id);
        } else {
            app.stale.insert(id);
        }
    }
}

pub fn on_disconnected(app: &mut App) {
    app.rt = RtState::Reconnecting;
    // Nobody can be seen to stop while the connection is down.
    app.typing.others.clear();
    // No updates arrive while the connection is down, so a held status could only go stale.
    super::presence::on_disconnected(app);
}

pub fn on_rejected(app: &mut App) {
    app.rt = RtState::Unavailable;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action::Action;
    use crate::api::map;
    use crate::api::wire::{RoomsResp, SubscriptionsResp};
    use crate::app::history::HistoryState;
    use crate::app::update::update;
    use crate::data::{MessageKind, SendState};
    use crate::effect::Effect;
    use crate::test_util::{press, render_to_string};
    use ratatui::layout::Size;

    const SUBS: &str = include_str!("../api/fixtures/subscriptions.json");
    const ROOMS: &str = include_str!("../api/fixtures/rooms.json");

    fn rid(name: &str) -> RoomId {
        RoomId(name.to_string())
    }

    fn fixture_app() -> App {
        let subs = serde_json::from_str::<SubscriptionsResp>(SUBS)
            .expect("subscriptions")
            .update;
        let records = serde_json::from_str::<RoomsResp>(ROOMS)
            .expect("rooms")
            .update;
        let mut app = App::new(Size::new(80, 24));
        update(&mut app, Action::RoomsLoaded(map::rooms(&subs, &records)));
        // The custom emoji request that the rooms trigger is not what these tests are about.
        app.effects.clear();
        app
    }

    fn msg(room: &str, id: &str, ts: i64) -> Message {
        Message {
            edited: false,
            plain_text: true,
            tmid: None,
            tshow: false,
            tcount: 0,
            tlm: None,
            followers: None,
            refs: None,
            quote: None,
            previews: Vec::new(),
            blocks: Vec::new(),
            attachments: Vec::new(),
            reactions: Vec::new(),
            id: id.to_string(),
            room_id: rid(room),
            author: "alice".to_string(),
            ts,
            body: format!("body of {id}"),
            kind: MessageKind::Normal,
            send: SendState::Sent,
        }
    }

    /// Deliver the first page of `room` as the server would, so the room is Loaded.
    fn load(app: &mut App, room: &str, page: Vec<Message>) {
        update(
            app,
            Action::HistoryLoaded {
                room: rid(room),
                messages: page,
                oldest_ts: Some("2026-11-16T09:00:00.000Z".to_string()),
                older: false,
            },
        );
    }

    fn ids(app: &App, room: &str) -> Vec<String> {
        app.messages
            .get(&rid(room))
            .map(|v| v.iter().map(|m| m.id.clone()).collect())
            .unwrap_or_default()
    }

    /// Open `r-general` and load a page of `count` messages `m0..`, ts 100, 110, ...
    fn open_general(count: usize) -> App {
        let mut app = fixture_app();
        press(&mut app, "<CR>");
        assert_eq!(app.current_room, Some(rid("r-general")));
        let page = (0..count)
            .map(|i| msg("r-general", &format!("m{i}"), 100 + 10 * i as i64))
            .collect();
        load(&mut app, "r-general", page);
        app.effects.clear();
        app
    }

    fn loads(app: &App) -> Vec<&Effect> {
        app.effects
            .iter()
            .filter(|e| matches!(e, Effect::LoadHistory { .. }))
            .collect()
    }

    // ---- thread replies stay out of the main flow
    fn reply(id: &str, ts: i64, tshow: bool) -> Message {
        Message {
            tmid: Some("m0".to_string()),
            tshow,
            ..msg("r-general", id, ts)
        }
    }

    #[test]
    fn a_hidden_reply_moves_nothing_in_the_main_flow() {
        let mut app = open_general_seen(5, Some(115));
        press(&mut app, "k");
        let view = app.msg_views.get(&rid("r-general")).copied();
        let divider_before = divider(&app).map(str::to_string);
        let held = ids(&app, "r-general");
        let effects = app.effects.len();

        update(&mut app, Action::RtMessage(reply("r1", 900, false)));

        assert_eq!(ids(&app, "r-general"), held, "not stored in the room");
        assert_eq!(
            app.msg_views.get(&rid("r-general")).copied(),
            view,
            "cursor and scroll"
        );
        assert_eq!(divider(&app).map(str::to_string), divider_before, "divider");
        assert_eq!(app.effects.len(), effects, "no mark-read timer restart");
        assert!(!render_to_string(&app, 80, 24).contains("body of r1"));
    }

    #[test]
    fn a_hidden_reply_does_not_stop_the_follow_of_the_next_message() {
        let mut app = open_general(3);
        update(&mut app, Action::RtMessage(reply("r1", 200, false)));
        update(&mut app, Action::RtMessage(msg("r-general", "live-1", 210)));
        assert_eq!(ids(&app, "r-general"), ["m0", "m1", "m2", "live-1"]);
        let screen = render_to_string(&app, 80, 24);
        assert!(screen.contains("body of live-1"), "{screen}");
    }

    #[test]
    fn a_reply_also_sent_to_the_channel_joins_the_main_flow() {
        let mut app = open_general(3);
        update(&mut app, Action::RtMessage(reply("r1", 200, true)));
        assert_eq!(ids(&app, "r-general"), ["m0", "m1", "m2", "r1"]);
    }

    #[test]
    fn a_hidden_reply_in_a_history_page_is_not_held() {
        let mut app = fixture_app();
        press(&mut app, "<CR>");
        load(
            &mut app,
            "r-general",
            vec![
                msg("r-general", "m0", 100),
                reply("r1", 110, false),
                reply("r2", 120, true),
            ],
        );
        assert_eq!(ids(&app, "r-general"), ["m0", "r2"]);
    }

    // ---- live messages (2.1, 2.3)

    #[test]
    fn live_message_for_an_unloaded_room_is_not_stored_as_history() {
        let mut app = fixture_app();
        update(&mut app, Action::RtMessage(msg("r-general", "live-1", 10)));
        assert!(
            app.messages
                .get(&rid("r-general"))
                .is_none_or(Vec::is_empty),
            "an unloaded room must not hold a live message"
        );
        // The first open still fetches history, as if no live message had arrived.
        press(&mut app, "<CR>");
        assert!(
            matches!(
                loads(&app).as_slice(),
                [Effect::LoadHistory { room, before: None, .. }] if room == &rid("r-general")
            ),
            "{:?}",
            app.effects
        );
        assert_eq!(
            app.history.get(&rid("r-general")),
            Some(&HistoryState::Loading)
        );
        // The page that brings the message shows it once.
        load(
            &mut app,
            "r-general",
            vec![
                msg("r-general", "live-1", 10),
                msg("r-general", "live-2", 11),
            ],
        );
        assert_eq!(ids(&app, "r-general"), ["live-1", "live-2"]);
    }

    #[test]
    fn live_message_in_the_open_room_appears_and_follows() {
        let mut app = open_general(3);
        update(&mut app, Action::RtMessage(msg("r-general", "live-1", 200)));
        assert_eq!(ids(&app, "r-general"), ["m0", "m1", "m2", "live-1"]);
        assert!(app.messages[&rid("r-general")][3].send == SendState::Sent);
        let screen = render_to_string(&app, 80, 24);
        assert!(screen.contains("body of live-1"), "{screen}");
    }

    #[test]
    fn live_message_in_another_loaded_room_is_held() {
        let mut app = open_general(2);
        let other = app
            .rooms
            .iter()
            .map(|r| r.id.clone())
            .find(|id| {
                id != &rid("r-general") && !app.rooms.iter().any(|r| &r.id == id && r.encrypted)
            })
            .expect("another room");
        load(&mut app, &other.0, vec![msg(&other.0, "o0", 50)]);
        update(&mut app, Action::RtMessage(msg(&other.0, "o1", 60)));
        assert_eq!(ids(&app, &other.0), ["o0", "o1"]);
        assert_eq!(ids(&app, "r-general"), ["m0", "m1"]);
    }

    #[test]
    fn duplicate_live_message_is_held_once() {
        let mut app = open_general(2);
        update(&mut app, Action::RtMessage(msg("r-general", "live-1", 200)));
        update(&mut app, Action::RtMessage(msg("r-general", "live-1", 200)));
        // A message already in the fetched page is not added again either.
        update(&mut app, Action::RtMessage(msg("r-general", "m1", 110)));
        assert_eq!(ids(&app, "r-general"), ["m0", "m1", "live-1"]);
    }

    #[test]
    fn echo_of_a_pending_send_confirms_it_in_place() {
        let mut app = open_general(1);
        app.messages
            .get_mut(&rid("r-general"))
            .unwrap()
            .push(Message {
                send: SendState::Sending,
                ..msg("r-general", "rt-mine-1", 300)
            });
        let mut echo = msg("r-general", "rt-mine-1", 301);
        echo.body = "stored copy".to_string();
        update(&mut app, Action::RtMessage(echo));
        assert_eq!(ids(&app, "r-general"), ["m0", "rt-mine-1"]);
        let held = &app.messages[&rid("r-general")][1];
        assert_eq!(held.send, SendState::Sent);
        assert_eq!(held.body, "stored copy");
    }

    #[test]
    fn reader_scrolled_up_keeps_the_cursor_message() {
        let mut app = open_general(30);
        press(&mut app, "gg");
        let before = crate::app::messages::view(&app, &rid("r-general"));
        assert_eq!(before.cursor, 0);
        update(&mut app, Action::RtMessage(msg("r-general", "live-1", 900)));
        let after = crate::app::messages::view(&app, &rid("r-general"));
        assert_eq!(after, before, "the pane did not move");
        assert_eq!(ids(&app, "r-general").last().unwrap(), "live-1");
    }

    // ---- live edits and deletes

    fn body_of(app: &App, room: &str, id: &str) -> String {
        app.messages[&rid(room)]
            .iter()
            .find(|m| m.id == id)
            .map(|m| m.body.clone())
            .expect("held message")
    }

    fn edited_copy(room: &str, id: &str, ts: i64, body: &str) -> Message {
        Message {
            body: body.to_string(),
            edited: true,
            plain_text: true,
            tmid: None,
            tshow: false,
            tcount: 0,
            tlm: None,
            followers: None,
            refs: None,
            quote: None,
            previews: Vec::new(),
            blocks: Vec::new(),
            attachments: Vec::new(),
            reactions: Vec::new(),
            ..msg(room, id, ts)
        }
    }

    /// Cursor message id and the screen row it sits on, for the open `r-general`.
    fn anchor_of(app: &App) -> (String, isize) {
        let room = rid("r-general");
        let view = crate::app::messages::view(app, &room);
        let starts = crate::app::messages::row_starts(app, &room);
        (
            app.messages[&room][view.cursor].id.clone(),
            starts[view.cursor] as isize - view.top_row as isize,
        )
    }

    fn preview(url: &str, title: &str) -> crate::data::LinkPreview {
        crate::data::LinkPreview {
            url: url.to_string(),
            title: Some(title.to_string()),
            description: None,
        }
    }

    #[test]
    fn an_edit_that_replaces_a_link_replaces_its_preview() {
        let mut app = open_general(3);
        let room = rid("r-general");
        let mut first = edited_copy("r-general", "m1", 110, "see https://a.example");
        first.previews = vec![preview("https://a.example", "A")];
        update(&mut app, Action::RtMessage(first));
        assert_eq!(app.messages[&room][1].previews[0].url, "https://a.example");
        let mut second = edited_copy("r-general", "m1", 110, "see https://b.example");
        second.previews = vec![preview("https://b.example", "B")];
        update(&mut app, Action::RtMessage(second));
        let held = &app.messages[&room][1];
        assert_eq!(held.previews.len(), 1);
        assert_eq!(held.previews[0].url, "https://b.example");
    }

    #[test]
    fn a_vote_rewrites_the_blocks_without_an_edit() {
        let mut app = open_general(3);
        let room = rid("r-general");
        let block = |t: &str| crate::data::AppBlock::Text {
            text: t.to_string(),
            dim: true,
            action: None,
        };
        let mut first = app.messages[&room][1].clone();
        first.blocks = vec![block("0 votes")];
        update(&mut app, Action::RtMessage(first));
        assert_eq!(app.messages[&room][1].blocks, vec![block("0 votes")]);
        let mut vote = app.messages[&room][1].clone();
        vote.blocks = vec![block("1 vote")];
        update(&mut app, Action::RtMessage(vote));
        let held = &app.messages[&room][1];
        assert_eq!(held.blocks, vec![block("1 vote")]);
        assert!(!held.edited, "a vote is not an edit");
        let mut bare = held.clone();
        bare.blocks.clear();
        update(&mut app, Action::RtMessage(bare));
        assert!(app.messages[&room][1].blocks.is_empty());
    }

    #[test]
    fn previews_that_arrive_after_the_message_show_without_an_edit() {
        let mut app = open_general(3);
        let room = rid("r-general");
        let held = app.messages[&room][1].clone();
        let mut later = held.clone();
        later.previews = vec![preview("https://a.example", "A")];
        update(&mut app, Action::RtMessage(later));
        let held_now = &app.messages[&room][1];
        assert_eq!(held_now.previews.len(), 1);
        assert_eq!(held_now.body, held.body);
        assert!(!held_now.edited);
        assert_eq!(ids(&app, "r-general"), ["m0", "m1", "m2"]);
    }

    #[test]
    fn a_deleted_message_loses_its_previews() {
        let mut app = open_general(3);
        let room = rid("r-general");
        let mut with = app.messages[&room][1].clone();
        with.previews = vec![preview("https://a.example", "A")];
        update(&mut app, Action::RtMessage(with));
        update(
            &mut app,
            Action::RtDeleted {
                room: room.clone(),
                id: "m1".to_string(),
            },
        );
        assert!(app.messages[&room][1].previews.is_empty());
    }

    #[test]
    fn edit_in_the_open_room_replaces_in_place() {
        let mut app = open_general(3);
        update(
            &mut app,
            Action::RtMessage(edited_copy("r-general", "m1", 110, "new words")),
        );
        assert_eq!(ids(&app, "r-general"), ["m0", "m1", "m2"]);
        let held = &app.messages[&rid("r-general")][1];
        assert_eq!(held.body, "new words");
        assert!(held.edited);
        assert_eq!(held.send, SendState::Sent);
        let screen = render_to_string(&app, 80, 24);
        assert!(screen.contains("new words"), "{screen}");
        assert!(!screen.contains("body of m1"), "{screen}");
    }

    #[test]
    fn edit_while_scrolled_up_keeps_cursor_message_and_screen_row() {
        let mut app = open_general(30);
        let room = rid("r-general");
        let starts = crate::app::messages::row_starts(&app, &room);
        app.msg_views.insert(
            room.clone(),
            crate::app::messages::MsgView {
                cursor: 20,
                top_row: starts[20] - 2,
            },
        );
        let before = anchor_of(&app);
        assert_eq!(before.0, "m20");
        // An edit above the cursor that grows to several rows shifts everything below it.
        let long = "word ".repeat(80);
        update(
            &mut app,
            Action::RtMessage(edited_copy("r-general", "m5", 150, &long)),
        );
        assert_eq!(body_of(&app, "r-general", "m5"), long);
        let after_starts = crate::app::messages::row_starts(&app, &room);
        assert!(
            after_starts[20] > starts[20],
            "the edit must shift the rows below it"
        );
        assert_eq!(anchor_of(&app), before, "same message at the same row");
    }

    #[test]
    fn redelivery_without_a_change_is_ignored() {
        let mut app = open_general(2);
        let before = app.messages[&rid("r-general")].clone();
        // A pin: the same message again, with the same text, edited state and reactions.
        update(&mut app, Action::RtMessage(msg("r-general", "m1", 110)));
        assert_eq!(app.messages[&rid("r-general")], before);
        // An edited message delivered twice changes only the first time.
        let edit = edited_copy("r-general", "m1", 110, "edited once");
        update(&mut app, Action::RtMessage(edit.clone()));
        let once = app.messages[&rid("r-general")].clone();
        update(&mut app, Action::RtMessage(edit));
        assert_eq!(app.messages[&rid("r-general")], once);
    }

    fn reacted_copy(room: &str, id: &str, ts: i64, reactions: &[(&str, &[&str])]) -> Message {
        Message {
            reactions: reactions
                .iter()
                .map(|(name, users)| crate::data::Reaction {
                    name: name.to_string(),
                    users: users.iter().map(|u| u.to_string()).collect(),
                })
                .collect(),
            ..msg(room, id, ts)
        }
    }

    #[test]
    fn a_reaction_on_a_held_message_shows_in_place_without_marking_it_edited() {
        let mut app = open_general(3);
        let before = app.messages[&rid("r-general")][1].clone();
        update(
            &mut app,
            Action::RtMessage(reacted_copy("r-general", "m1", 110, &[("+1", &["bob"])])),
        );
        assert_eq!(ids(&app, "r-general"), ["m0", "m1", "m2"]);
        let held = &app.messages[&rid("r-general")][1];
        assert_eq!(held.reactions.len(), 1);
        assert_eq!(held.reactions[0].name, "+1");
        assert_eq!(held.reactions[0].users, ["bob"]);
        assert_eq!(held.body, before.body, "the text is untouched");
        assert!(!held.edited, "a reaction is not an edit");
        assert_eq!(held.send, SendState::Sent);
        let screen = render_to_string(&app, 80, 24);
        assert!(screen.contains('👍'), "{screen}");
    }

    #[test]
    fn a_reaction_added_then_removed_comes_and_goes_without_a_command() {
        let mut app = open_general(3);
        let room = rid("r-general");
        let flat = crate::app::messages::row_starts(&app, &room);
        update(
            &mut app,
            Action::RtMessage(reacted_copy(
                "r-general",
                "m1",
                110,
                &[("+1", &["bob"]), ("tada", &["ana", "bob"])],
            )),
        );
        let with = crate::app::messages::row_starts(&app, &room);
        assert_eq!(
            with.last(),
            Some(&(flat.last().unwrap() + 1)),
            "one more row"
        );
        // One of the two reactions is taken back.
        update(
            &mut app,
            Action::RtMessage(reacted_copy(
                "r-general",
                "m1",
                110,
                &[("tada", &["ana", "bob"])],
            )),
        );
        let held = &app.messages[&room][1];
        assert_eq!(held.reactions.len(), 1);
        assert_eq!(held.reactions[0].name, "tada");
        // The last one is taken back: the server sends the message without the key at all.
        update(
            &mut app,
            Action::RtMessage(reacted_copy("r-general", "m1", 110, &[])),
        );
        assert!(app.messages[&room][1].reactions.is_empty());
        assert_eq!(crate::app::messages::row_starts(&app, &room), flat);
        assert!(!app.messages[&room][1].edited);
        let screen = render_to_string(&app, 80, 24);
        assert!(!screen.contains('👍') && !screen.contains('🎉'), "{screen}");
    }

    #[test]
    fn the_same_reaction_update_twice_changes_nothing_the_second_time() {
        let mut app = open_general(3);
        let update_msg = reacted_copy("r-general", "m1", 110, &[("+1", &["bob"])]);
        update(&mut app, Action::RtMessage(update_msg.clone()));
        let once = app.messages[&rid("r-general")].clone();
        update(&mut app, Action::RtMessage(update_msg));
        assert_eq!(app.messages[&rid("r-general")], once);
    }

    #[test]
    fn a_reaction_above_the_cursor_keeps_the_cursor_message_and_screen_row() {
        let mut app = open_general(30);
        let room = rid("r-general");
        let starts = crate::app::messages::row_starts(&app, &room);
        app.msg_views.insert(
            room.clone(),
            crate::app::messages::MsgView {
                cursor: 20,
                top_row: starts[20] - 2,
            },
        );
        let before = anchor_of(&app);
        assert_eq!(before.0, "m20");
        // Many reactions wrap onto several rows and push everything below them down.
        let names: Vec<String> = (0..12).map(|n| format!("custom_{n}")).collect();
        let many: Vec<(&str, &[&str])> = names.iter().map(|n| (n.as_str(), &["bob"][..])).collect();
        update(
            &mut app,
            Action::RtMessage(reacted_copy("r-general", "m5", 150, &many)),
        );
        let after_starts = crate::app::messages::row_starts(&app, &room);
        assert!(after_starts[20] > starts[20], "the rows below must shift");
        assert_eq!(anchor_of(&app), before, "same message at the same row");
        assert!(!app.messages[&room][5].edited);
    }

    #[test]
    fn a_reaction_on_a_message_not_held_is_appended_like_any_live_message() {
        let mut app = open_general(2);
        update(
            &mut app,
            Action::RtMessage(reacted_copy(
                "r-general",
                "unseen",
                500,
                &[("+1", &["bob"])],
            )),
        );
        assert_eq!(ids(&app, "r-general"), ["m0", "m1", "unseen"]);
        // And for a room that is not loaded, nothing is stored.
        let mut app = fixture_app();
        update(
            &mut app,
            Action::RtMessage(reacted_copy(
                "r-general",
                "unseen",
                500,
                &[("+1", &["bob"])],
            )),
        );
        assert!(ids(&app, "r-general").is_empty());
    }

    #[test]
    fn an_edit_and_a_reaction_together_are_both_applied() {
        let mut app = open_general(2);
        let mut both = edited_copy("r-general", "m1", 110, "reworded");
        both.reactions = vec![crate::data::Reaction {
            name: "+1".to_string(),
            users: vec!["bob".to_string()],
        }];
        update(&mut app, Action::RtMessage(both));
        let held = &app.messages[&rid("r-general")][1];
        assert_eq!(held.body, "reworded");
        assert!(held.edited);
        assert_eq!(held.reactions.len(), 1);
    }

    #[test]
    fn the_captured_live_reaction_frames_converge_on_the_captured_history() {
        use crate::api::wire::HistoryResp;
        use crate::realtime::{ddp, events};
        // Both files were captured from a real server by dev/capture_reactions.py and are never
        // edited: ten stream events for two messages (one reacted six ways, one reacted to once
        // and taken back), and the room history after the last of them.
        let frames: Vec<serde_json::Value> =
            serde_json::from_str(include_str!("../api/fixtures/docker/stream_reactions.json"))
                .expect("stream fixture");
        let history: HistoryResp = serde_json::from_str(include_str!(
            "../api/fixtures/docker/history_reactions.json"
        ))
        .expect("history fixture");
        assert_eq!(frames.len(), 10);
        let actions: Vec<Action> = frames
            .iter()
            .map(|fields| {
                let raw = serde_json::json!({
                    "msg": "changed",
                    "collection": "stream-room-messages",
                    "id": "id",
                    "fields": fields,
                })
                .to_string();
                events::action_for(ddp::parse(&raw).expect("a DDP frame"))
                    .expect("a message action")
            })
            .collect();
        let Action::RtMessage(first) = &actions[0] else {
            panic!("the first frame is a message");
        };
        let room = first.room_id.clone();

        // The room is loaded and empty, then the stream delivers everything that happened.
        let mut app = fixture_app();
        update(
            &mut app,
            Action::HistoryLoaded {
                room: room.clone(),
                messages: Vec::new(),
                oldest_ts: None,
                older: false,
            },
        );
        for action in actions {
            update(&mut app, action);
        }

        let held = &app.messages[&room];
        assert_eq!(held.len(), 2, "two messages, none duplicated");
        for fetched in history.messages {
            let fetched = crate::api::map::message(&room, fetched);
            let live = held
                .iter()
                .find(|m| m.id == fetched.id)
                .expect("the stream delivered it");
            let plain = |m: &Message| -> Vec<(String, Vec<String>)> {
                m.reactions
                    .iter()
                    .map(|r| (r.name.clone(), r.users.clone()))
                    .collect()
            };
            assert_eq!(plain(live), plain(&fetched), "stream and history agree");
            assert_eq!(live.body, fetched.body);
            assert!(!live.edited, "a reaction does not mark a message edited");
        }
        // The reacted message ends with all four reactions, in server order; the other with none.
        let names: Vec<Vec<&str>> = held
            .iter()
            .map(|m| m.reactions.iter().map(|r| r.name.as_str()).collect())
            .collect();
        assert!(names.contains(&vec!["+1", "tada", "thumbsup_tone2", "rtpartyparrot"]));
        assert!(names.contains(&Vec::new()));
    }

    #[test]
    fn edit_of_a_message_not_held_is_appended_like_any_live_message() {
        let mut app = open_general(2);
        update(
            &mut app,
            Action::RtMessage(edited_copy("r-general", "unseen", 500, "late edit")),
        );
        assert_eq!(ids(&app, "r-general"), ["m0", "m1", "unseen"]);
        // And for a room that is not loaded, nothing is stored.
        let mut app = fixture_app();
        update(
            &mut app,
            Action::RtMessage(edited_copy("r-general", "unseen", 500, "late edit")),
        );
        assert!(ids(&app, "r-general").is_empty());
    }

    #[test]
    fn edit_of_a_pending_local_row_confirms_it_as_before() {
        let mut app = open_general(1);
        app.messages
            .get_mut(&rid("r-general"))
            .unwrap()
            .push(Message {
                send: SendState::Failed,
                ..msg("r-general", "rt-mine-1", 300)
            });
        update(
            &mut app,
            Action::RtMessage(edited_copy("r-general", "rt-mine-1", 301, "stored")),
        );
        let held = &app.messages[&rid("r-general")][1];
        assert_eq!(held.send, SendState::Sent);
        assert_eq!(held.body, "stored");
        assert_eq!(ids(&app, "r-general"), ["m0", "rt-mine-1"]);
    }

    #[test]
    fn delete_becomes_a_tombstone_that_keeps_author_and_time() {
        let mut app = open_general(3);
        update(
            &mut app,
            Action::RtDeleted {
                room: rid("r-general"),
                id: "m1".to_string(),
            },
        );
        assert_eq!(ids(&app, "r-general"), ["m0", "m1", "m2"]);
        let held = &app.messages[&rid("r-general")][1];
        assert_eq!(held.kind, MessageKind::Deleted);
        assert_eq!(held.body, "");
        assert_eq!(held.author, "alice");
        assert_eq!(held.ts, 110);
        assert_eq!(held.send, SendState::Sent);
    }

    #[test]
    fn screen_shows_the_edited_marker_and_the_tombstone() {
        let mut app = open_general(3);
        update(
            &mut app,
            Action::RtMessage(edited_copy("r-general", "m0", 100, "second thoughts")),
        );
        update(
            &mut app,
            Action::RtDeleted {
                room: rid("r-general"),
                id: "m1".to_string(),
            },
        );
        let screen = render_to_string(&app, 80, 24);
        assert!(screen.contains("second thoughts (edited)"), "{screen}");
        assert!(screen.contains("alice   message deleted"), "{screen}");
        assert!(!screen.contains("body of m1"), "{screen}");
        assert!(screen.contains("body of m2"), "{screen}");
    }

    #[test]
    fn live_rm_update_becomes_a_tombstone_keeping_the_author() {
        let mut app = open_general(3);
        update(
            &mut app,
            Action::RtMessage(Message {
                kind: MessageKind::Deleted,
                body: String::new(),
                author: "the-deleter".to_string(),
                ts: 999,
                ..msg("r-general", "m1", 110)
            }),
        );
        let held = &app.messages[&rid("r-general")][1];
        assert_eq!(held.kind, MessageKind::Deleted);
        assert_eq!((held.author.as_str(), held.ts), ("alice", 110));
        assert_eq!(ids(&app, "r-general"), ["m0", "m1", "m2"]);
    }

    #[test]
    fn delete_in_another_loaded_room_is_applied() {
        let mut app = open_general(2);
        let other = app
            .rooms
            .iter()
            .map(|r| r.id.clone())
            .find(|id| {
                id != &rid("r-general") && !app.rooms.iter().any(|r| &r.id == id && r.encrypted)
            })
            .expect("another room");
        load(&mut app, &other.0, vec![msg(&other.0, "o0", 50)]);
        update(
            &mut app,
            Action::RtDeleted {
                room: other.clone(),
                id: "o0".to_string(),
            },
        );
        assert_eq!(app.messages[&other][0].kind, MessageKind::Deleted);
        assert_eq!(app.messages[&rid("r-general")][0].kind, MessageKind::Normal);
    }

    #[test]
    fn delete_of_unknown_pending_or_repeated_changes_nothing_more() {
        let mut app = open_general(2);
        app.messages
            .get_mut(&rid("r-general"))
            .unwrap()
            .push(Message {
                send: SendState::Sending,
                ..msg("r-general", "rt-mine-1", 300)
            });
        let before = app.messages[&rid("r-general")].clone();
        for (room, id) in [
            ("r-general", "nope"),
            ("r-general", "rt-mine-1"),
            ("nowhere", "m0"),
        ] {
            update(
                &mut app,
                Action::RtDeleted {
                    room: rid(room),
                    id: id.to_string(),
                },
            );
            assert_eq!(app.messages[&rid("r-general")], before, "{room}/{id}");
        }
        assert!(!app.messages.contains_key(&rid("nowhere")));
        let delete = || Action::RtDeleted {
            room: rid("r-general"),
            id: "m0".to_string(),
        };
        update(&mut app, delete());
        let once = app.messages[&rid("r-general")].clone();
        update(&mut app, delete());
        assert_eq!(app.messages[&rid("r-general")], once);
        // A live copy of a deleted message does not bring it back.
        update(&mut app, Action::RtMessage(msg("r-general", "m0", 100)));
        assert_eq!(app.messages[&rid("r-general")], once);
    }

    #[test]
    fn delete_keeps_the_cursor_and_the_stored_view() {
        let mut app = open_general(30);
        let room = rid("r-general");
        let starts = crate::app::messages::row_starts(&app, &room);
        app.msg_views.insert(
            room.clone(),
            crate::app::messages::MsgView {
                cursor: 20,
                top_row: starts[20] - 2,
            },
        );
        let before = anchor_of(&app);
        // Delete one above and the cursor message itself.
        for id in ["m5", "m20"] {
            update(
                &mut app,
                Action::RtDeleted {
                    room: room.clone(),
                    id: id.to_string(),
                },
            );
            assert_eq!(anchor_of(&app), before, "after deleting {id}");
        }
        assert_eq!(app.msg_views[&room].cursor, 20);
        assert_eq!(ids(&app, "r-general").len(), 30);
    }

    // ---- live unread (2.4)

    fn alert(on: bool) -> UnreadUpdate {
        UnreadUpdate {
            alert: Some(on),
            unread: Some(u32::from(on)),
            ..UnreadUpdate::default()
        }
    }

    fn counts(app: &App, room: &str) -> crate::data::Unread {
        app.rooms.iter().find(|r| r.id == rid(room)).unwrap().unread
    }

    #[test]
    fn counts_merge_partial_updates_and_clear() {
        let mut app = fixture_app();
        let room = rid("r-general");
        let send = |app: &mut App, update| {
            crate::app::update::update(
                app,
                Action::RtSubscription {
                    room: room.clone(),
                    update,
                },
            );
        };
        send(
            &mut app,
            UnreadUpdate {
                alert: Some(true),
                unread: Some(4),
                user_mentions: Some(1),
                group_mentions: Some(1),
                ..UnreadUpdate::default()
            },
        );
        let held = counts(&app, "r-general");
        assert_eq!((held.count, held.mentions), (4, 2));
        // An update with none of the keys, and one that is only about something else, change nothing.
        send(&mut app, UnreadUpdate::default());
        assert_eq!(counts(&app, "r-general"), held);
        // Mentions-only update keeps the count.
        send(
            &mut app,
            UnreadUpdate {
                user_mentions: Some(3),
                ..UnreadUpdate::default()
            },
        );
        let held = counts(&app, "r-general");
        assert_eq!((held.count, held.mentions), (4, 3));
        // Read elsewhere: a zero count clears the mentions too.
        send(&mut app, alert(false));
        let held = counts(&app, "r-general");
        assert_eq!(held, crate::data::Unread::default());
        assert!(!held.is_unread());
    }

    fn thread_ids(list: &[&str]) -> Option<std::collections::HashSet<String>> {
        Some(list.iter().map(|s| s.to_string()).collect())
    }

    #[test]
    fn thread_unread_follows_updates_and_keeps_absent_fields() {
        use crate::data::ThreadUnreadUpdate;
        let mut app = fixture_app();
        let room = rid("r-general");
        let room_counts = counts(&app, "r-general");
        let send = |app: &mut App, threads: ThreadUnreadUpdate| {
            crate::app::update::update(
                app,
                Action::RtSubscription {
                    room: room.clone(),
                    update: UnreadUpdate {
                        threads,
                        ..UnreadUpdate::default()
                    },
                },
            );
        };
        let held = |app: &App| {
            app.rooms
                .iter()
                .find(|r| r.id == room)
                .unwrap()
                .threads
                .clone()
        };
        // A full update.
        send(
            &mut app,
            ThreadUnreadUpdate {
                unread: thread_ids(&["a", "b"]),
                user: thread_ids(&["b"]),
                group: thread_ids(&["a"]),
            },
        );
        assert_eq!(held(&app).count(), 2);
        assert!(held(&app).has_mention());
        // A partial update replaces only the field it carries.
        send(
            &mut app,
            ThreadUnreadUpdate {
                unread: thread_ids(&["a"]),
                ..ThreadUnreadUpdate::default()
            },
        );
        let now = held(&app);
        assert_eq!(now.count(), 1);
        assert_eq!(now.user.len(), 1, "an absent field keeps the held set");
        // An update with no thread field (and none of the unread keys) changes nothing.
        send(&mut app, ThreadUnreadUpdate::default());
        assert_eq!(held(&app), now);
        // An empty field replaces the held set: the thread was read, elsewhere or here.
        send(
            &mut app,
            ThreadUnreadUpdate {
                unread: thread_ids(&[]),
                user: thread_ids(&[]),
                group: thread_ids(&[]),
            },
        );
        assert_eq!(held(&app).count(), 0);
        assert!(!held(&app).has_mention());
        // The room's own counts were not touched by any of it.
        assert_eq!(counts(&app, "r-general"), room_counts);
    }

    #[test]
    fn alert_with_a_zero_count_stays_unread() {
        let mut app = fixture_app();
        crate::app::update::update(
            &mut app,
            Action::RtSubscription {
                room: rid("r-general"),
                update: UnreadUpdate {
                    alert: Some(true),
                    unread: Some(0),
                    ..UnreadUpdate::default()
                },
            },
        );
        let held = counts(&app, "r-general");
        assert!(held.is_unread());
        assert_eq!(held.count, 0);
    }

    #[test]
    fn subscription_update_sets_and_clears_unread() {
        let mut app = fixture_app();
        let quiet = app
            .rooms
            .iter()
            .find(|r| !r.unread.is_unread())
            .map(|r| r.id.clone())
            .expect("a read room");
        update(
            &mut app,
            Action::RtSubscription {
                room: quiet.clone(),
                update: alert(true),
            },
        );
        assert!(
            app.rooms
                .iter()
                .find(|r| r.id == quiet)
                .unwrap()
                .unread
                .is_unread()
        );
        assert!(sidebar::rows(&app).iter().any(|row| matches!(
            row,
            sidebar::SidebarRow::Room { id, .. } if id == &quiet
        )));
        update(
            &mut app,
            Action::RtSubscription {
                room: quiet.clone(),
                update: alert(false),
            },
        );
        assert!(
            !app.rooms
                .iter()
                .find(|r| r.id == quiet)
                .unwrap()
                .unread
                .is_unread()
        );
        // An unknown room is ignored.
        update(
            &mut app,
            Action::RtSubscription {
                room: rid("nope"),
                update: alert(true),
            },
        );
    }

    #[test]
    fn subscription_update_keeps_the_sidebar_cursor_on_its_room() {
        let mut app = fixture_app();
        let before = sidebar::selected_room(&app).expect("selected");
        let other = app
            .rooms
            .iter()
            .find(|r| !r.unread.is_unread() && r.id != before)
            .map(|r| r.id.clone())
            .expect("a read room");
        update(
            &mut app,
            Action::RtSubscription {
                room: other,
                update: alert(true),
            },
        );
        assert_eq!(sidebar::selected_room(&app), Some(before));
    }

    // ---- mark read after a delay (`app::read`)

    fn marks(app: &App) -> Vec<&RoomId> {
        app.effects
            .iter()
            .filter_map(|e| match e {
                Effect::MarkRead { room } => Some(room),
                _ => None,
            })
            .collect()
    }

    /// A listed room that is not unread and is not `r-general`.
    fn read_room(app: &App) -> RoomId {
        app.rooms
            .iter()
            .find(|r| r.id != rid("r-general") && !r.encrypted && !r.unread.is_unread())
            .map(|r| r.id.clone())
            .expect("a read room")
    }

    fn is_unread(app: &App, room: &str) -> bool {
        app.rooms
            .iter()
            .find(|r| r.id == rid(room))
            .unwrap()
            .unread
            .is_unread()
    }

    #[test]
    fn opening_an_unread_room_waits_then_marks_it_read() {
        let mut app = open_general(1);
        assert!(is_unread(&app, "r-general"));
        // Opening itself sends nothing but the history fetch: the mark waits for its timer.
        assert!(marks(&app).is_empty());
        assert_eq!(
            app.read.pending.as_ref().map(|p| p.room.clone()),
            Some(rid("r-general"))
        );
        update(&mut app, Action::MarkReadDue);
        assert_eq!(marks(&app), [&rid("r-general")]);
        assert!(app.read.pending.is_none());
        // The room leaves Unread when the server confirms, even with no realtime update.
        update(
            &mut app,
            Action::MarkReadDone {
                room: rid("r-general"),
            },
        );
        assert!(!is_unread(&app, "r-general"));
    }

    #[test]
    fn leaving_before_the_delay_cancels_the_mark() {
        let mut app = open_general(1);
        let other = read_room(&app);
        app.open_room(other);
        assert!(app.read.pending.is_none());
        update(&mut app, Action::MarkReadDue);
        assert!(marks(&app).is_empty());
        assert!(is_unread(&app, "r-general"));
    }

    #[test]
    fn a_stale_timer_for_a_room_that_was_left_sends_nothing() {
        let mut app = open_general(1);
        let pending = app.read.pending.clone().expect("pending");
        // The room was switched without the reducer seeing the pending mark go (as if the timer
        // had been about to fire): the room check still refuses it.
        app.current_room = Some(second_room(&app));
        app.read.pending = Some(pending);
        update(&mut app, Action::MarkReadDue);
        assert!(marks(&app).is_empty());
    }

    #[test]
    fn opening_a_read_room_sends_nothing() {
        let mut app = fixture_app();
        let quiet = read_room(&app);
        app.open_room(quiet);
        assert!(app.read.pending.is_none());
        update(&mut app, Action::MarkReadDue);
        assert!(marks(&app).is_empty());
    }

    #[test]
    fn a_zero_delay_marks_the_room_at_once() {
        let mut app = fixture_app();
        app.settings.mark_read_delay_ms = 0;
        press(&mut app, "<CR>");
        assert_eq!(marks(&app), [&rid("r-general")]);
        assert!(app.read.pending.is_none());
    }

    #[test]
    fn a_live_message_from_someone_else_restarts_the_wait() {
        let mut app = open_general(1);
        let first = app.read.pending.clone().expect("pending");
        update(&mut app, Action::RtMessage(msg("r-general", "live-1", 200)));
        let second = app.read.pending.clone().expect("pending");
        assert_eq!(second.room, first.room);
        assert_ne!(second.generation, first.generation);
        // The room is still flagged; nothing was sent yet.
        assert!(is_unread(&app, "r-general"));
        assert!(marks(&app).is_empty());
    }

    #[test]
    fn own_messages_and_other_rooms_do_not_restart_the_wait() {
        let mut app = open_general(1);
        app.own_username = Some("alice".to_string());
        let before = app.read.pending.clone();
        update(&mut app, Action::RtMessage(msg("r-general", "mine", 200)));
        assert_eq!(app.read.pending, before);
        let other = second_room(&app);
        load(
            &mut app,
            other.0.as_str(),
            vec![msg(other.0.as_str(), "o1", 100)],
        );
        app.own_username = None;
        update(
            &mut app,
            Action::RtMessage(msg(other.0.as_str(), "o2", 200)),
        );
        assert_eq!(app.read.pending, before);
    }

    #[test]
    fn the_flag_arriving_after_the_message_starts_the_wait() {
        let mut app = open_general(1);
        // Read by another client, then a new message: the unread flag comes after the message.
        update(
            &mut app,
            Action::RtSubscription {
                room: rid("r-general"),
                update: alert(false),
            },
        );
        app.read.pending = None;
        update(
            &mut app,
            Action::RtSubscription {
                room: rid("r-general"),
                update: alert(true),
            },
        );
        assert!(app.read.pending.is_some());
    }

    #[test]
    fn a_failed_mark_leaves_the_room_unread_and_the_next_message_tries_again() {
        let mut app = open_general(1);
        update(&mut app, Action::MarkReadDue);
        app.effects.clear();
        // The failure reports nothing (see the effect tests), so the room is still unread; a new
        // live message from someone else starts the wait again.
        assert!(is_unread(&app, "r-general"));
        update(&mut app, Action::RtMessage(msg("r-general", "live-2", 300)));
        assert!(app.read.pending.is_some());
        update(&mut app, Action::MarkReadDue);
        assert_eq!(marks(&app), [&rid("r-general")]);
    }

    // ---- the unread divider (`app::read`)

    /// Like `open_general`, with `r-general` last seen at `last_seen` (m0 is at 100, m1 at 110, ...).
    fn open_general_seen(count: usize, last_seen: Option<i64>) -> App {
        let mut app = fixture_app();
        app.rooms
            .iter_mut()
            .find(|r| r.id == rid("r-general"))
            .unwrap()
            .last_seen = last_seen;
        press(&mut app, "<CR>");
        let page = (0..count)
            .map(|i| msg("r-general", &format!("m{i}"), 100 + 10 * i as i64))
            .collect();
        load(&mut app, "r-general", page);
        app.effects.clear();
        app
    }

    fn divider(app: &App) -> Option<&str> {
        crate::app::read::divider_before(app, &rid("r-general"))
    }

    #[test]
    fn the_divider_goes_above_the_oldest_message_newer_than_last_seen() {
        let app = open_general_seen(5, Some(115));
        // m0 100, m1 110 are read; m2 120 is the first unread one.
        assert_eq!(divider(&app), Some("m2"));
    }

    #[test]
    fn nothing_newer_than_last_seen_means_no_divider_until_a_live_message() {
        let mut app = open_general_seen(3, Some(500));
        assert_eq!(divider(&app), None);
        update(&mut app, Action::RtMessage(msg("r-general", "live-1", 600)));
        assert_eq!(divider(&app), Some("live-1"));
        // Later messages never move it.
        update(&mut app, Action::RtMessage(msg("r-general", "live-2", 610)));
        assert_eq!(divider(&app), Some("live-1"));
    }

    #[test]
    fn own_messages_never_get_the_divider() {
        let mut app = fixture_app();
        app.own_username = Some("alice".to_string());
        app.rooms
            .iter_mut()
            .find(|r| r.id == rid("r-general"))
            .unwrap()
            .last_seen = Some(50);
        press(&mut app, "<CR>");
        load(&mut app, "r-general", vec![msg("r-general", "m0", 100)]);
        assert_eq!(divider(&app), None);
        update(&mut app, Action::RtMessage(msg("r-general", "mine", 200)));
        assert_eq!(divider(&app), None);
    }

    #[test]
    fn an_unknown_last_seen_draws_the_divider_only_for_a_live_message() {
        let mut app = open_general_seen(3, None);
        assert_eq!(divider(&app), None);
        update(&mut app, Action::RtMessage(msg("r-general", "live-1", 600)));
        assert_eq!(divider(&app), Some("live-1"));
    }

    #[test]
    fn marking_read_keeps_the_divider_and_leaving_drops_it() {
        let mut app = open_general_seen(5, Some(115));
        assert_eq!(divider(&app), Some("m2"));
        update(
            &mut app,
            Action::MarkReadDone {
                room: rid("r-general"),
            },
        );
        assert_eq!(divider(&app), Some("m2"));
        // Leaving and coming back after the room was read: nothing is newer than what was read.
        let other = read_room(&app);
        app.open_room(other);
        assert_eq!(divider(&app), None);
        app.open_room(rid("r-general"));
        assert_eq!(divider(&app), None);
    }

    #[test]
    fn the_divider_waits_for_the_first_page() {
        let mut app = fixture_app();
        app.rooms
            .iter_mut()
            .find(|r| r.id == rid("r-general"))
            .unwrap()
            .last_seen = Some(115);
        press(&mut app, "<CR>");
        assert_eq!(divider(&app), None);
        let page = (0..5)
            .map(|i| msg("r-general", &format!("m{i}"), 100 + 10 * i as i64))
            .collect();
        load(&mut app, "r-general", page);
        assert_eq!(divider(&app), Some("m2"));
    }

    // ---- stale rooms and gap recovery (2.5, 2.6)

    fn second_room(app: &App) -> RoomId {
        app.rooms
            .iter()
            .find(|r| r.id != rid("r-general") && !r.encrypted)
            .map(|r| r.id.clone())
            .expect("another room")
    }

    #[test]
    fn connecting_with_nothing_loaded_needs_no_recovery() {
        let mut app = fixture_app();
        update(&mut app, Action::RtConnected);
        assert_eq!(app.rt, RtState::Live);
        assert!(app.effects.is_empty());
        assert!(app.stale.is_empty());
    }

    #[test]
    fn reconnect_refetches_the_open_room_and_marks_others_stale() {
        let mut app = open_general(2);
        let other = second_room(&app);
        load(&mut app, &other.0, vec![msg(&other.0, "o0", 50)]);
        update(&mut app, Action::RtDisconnected);
        assert_eq!(app.rt, RtState::Reconnecting);
        update(&mut app, Action::RtConnected);
        assert_eq!(app.rt, RtState::Live);
        assert!(matches!(
            loads(&app).as_slice(),
            [Effect::LoadHistory { room, before: None, .. }] if room == &rid("r-general")
        ));
        assert_eq!(app.stale.iter().collect::<Vec<_>>(), [&other]);
        // A room never loaded is not marked stale.
        assert!(!app.stale.contains(&rid("r-never")));
    }

    #[test]
    fn stale_room_refetches_once_on_reopen_and_merges_by_id() {
        let mut app = open_general(2);
        let other = second_room(&app);
        load(&mut app, &other.0, vec![msg(&other.0, "o0", 50)]);
        app.stale.insert(other.clone());
        app.effects.clear();
        // Not stale: no refetch.
        app.open_room(rid("r-general"));
        history::on_open(&mut app, &rid("r-general"));
        assert!(app.effects.is_empty());
        // Stale: one refetch, state stays Loaded, flag cleared.
        app.open_room(other.clone());
        history::on_open(&mut app, &other);
        assert!(matches!(
            loads(&app).as_slice(),
            [Effect::LoadHistory { room, before: None, .. }] if room == &other
        ));
        assert!(matches!(
            app.history.get(&other),
            Some(HistoryState::Loaded { .. })
        ));
        assert!(app.stale.is_empty());
        app.effects.clear();
        load(
            &mut app,
            &other.0,
            vec![msg(&other.0, "o0", 50), msg(&other.0, "o1", 60)],
        );
        assert_eq!(ids(&app, &other.0), ["o0", "o1"]);
        history::on_open(&mut app, &other);
        assert!(app.effects.is_empty(), "reopening again does not refetch");
    }

    #[test]
    fn failed_refetch_keeps_the_room_loaded_and_stale() {
        let mut app = open_general(2);
        app.stale.insert(rid("r-general"));
        history::on_open(&mut app, &rid("r-general"));
        update(
            &mut app,
            Action::HistoryFailed {
                room: rid("r-general"),
                older: false,
                error: crate::api::ApiError::Timeout,
            },
        );
        assert!(matches!(
            app.history.get(&rid("r-general")),
            Some(HistoryState::Loaded { .. })
        ));
        assert!(app.stale.contains(&rid("r-general")));
        assert_eq!(ids(&app, "r-general"), ["m0", "m1"]);
    }

    #[test]
    fn short_gap_is_merged_without_duplicates() {
        let mut app = open_general(3);
        load(
            &mut app,
            "r-general",
            (0..6)
                .map(|i| msg("r-general", &format!("m{i}"), 100 + 10 * i))
                .collect(),
        );
        assert_eq!(ids(&app, "r-general"), ["m0", "m1", "m2", "m3", "m4", "m5"]);
    }

    #[test]
    fn no_gap_changes_nothing() {
        let mut app = open_general(3);
        load(
            &mut app,
            "r-general",
            (0..3)
                .map(|i| msg("r-general", &format!("m{i}"), 100 + 10 * i))
                .collect(),
        );
        assert_eq!(ids(&app, "r-general"), ["m0", "m1", "m2"]);
    }

    #[test]
    fn refetch_keeps_the_cursor_message() {
        let mut app = open_general(30);
        press(&mut app, "gg");
        press(&mut app, "5j");
        let room = rid("r-general");
        let cursor_id = |app: &App| {
            let v = crate::app::messages::view(app, &room);
            app.messages[&room][v.cursor].id.clone()
        };
        assert_eq!(cursor_id(&app), "m5");
        // The page also brings a message older than everything held (inserted before the cursor).
        let mut page: Vec<Message> = (25..30)
            .map(|i| msg("r-general", &format!("m{i}"), 100 + 10 * i))
            .collect();
        page.insert(0, msg("r-general", "early", 99));
        page.push(msg("r-general", "late", 1000));
        // Not overlapping the held ids would reload; m25.. overlap.
        load(&mut app, "r-general", page);
        assert_eq!(cursor_id(&app), "m5");
        assert_eq!(ids(&app, "r-general").last().unwrap(), "late");
        assert_eq!(
            ids(&app, "r-general")
                .iter()
                .filter(|i| *i == "early")
                .count(),
            1
        );
    }

    /// The newest `count` messages of a room that held `m0..`, as a refetched page: from `from`.
    fn page_from(from: i64, to: i64) -> Vec<Message> {
        (from..to)
            .map(|i| msg("r-general", &format!("m{i}"), 100 + 10 * i))
            .collect()
    }

    fn kind_of(app: &App, id: &str) -> MessageKind {
        app.messages[&rid("r-general")]
            .iter()
            .find(|m| m.id == id)
            .expect("held")
            .kind
    }

    #[test]
    fn refetch_takes_edits_made_while_offline() {
        let mut app = open_general(10);
        let mut page = page_from(4, 10);
        page[2] = edited_copy("r-general", "m6", 160, "edited offline");
        load(&mut app, "r-general", page);
        assert_eq!(ids(&app, "r-general").len(), 10);
        let held = &app.messages[&rid("r-general")][6];
        assert_eq!(held.id, "m6");
        assert_eq!(held.body, "edited offline");
        assert!(held.edited);
        // Messages the page did not edit stay as they were.
        assert_eq!(body_of(&app, "r-general", "m7"), "body of m7");
    }

    #[test]
    fn refetch_tombstones_held_messages_the_page_lacks_inside_its_range() {
        let mut app = open_general(10);
        // m6 was deleted while offline; the page covers m4..m9 without it.
        let mut page = page_from(4, 10);
        page.remove(2);
        load(&mut app, "r-general", page);
        assert_eq!(ids(&app, "r-general").len(), 10);
        assert_eq!(kind_of(&app, "m6"), MessageKind::Deleted);
        assert_eq!(body_of(&app, "r-general", "m6"), "");
        for id in ["m4", "m5", "m7", "m8", "m9"] {
            assert_eq!(kind_of(&app, id), MessageKind::Normal, "{id}");
        }
    }

    #[test]
    fn refetch_leaves_messages_older_than_the_page_alone() {
        let mut app = open_general(10);
        // m1 and m2 were deleted and m3 edited while offline, but all are older than the page.
        load(&mut app, "r-general", page_from(6, 10));
        for i in 0..6 {
            assert_eq!(kind_of(&app, &format!("m{i}")), MessageKind::Normal);
            assert!(!app.messages[&rid("r-general")][i].edited);
        }
    }

    fn held_reactions(app: &App, id: &str) -> Vec<(String, Vec<String>)> {
        app.messages[&rid("r-general")]
            .iter()
            .find(|m| m.id == id)
            .expect("held")
            .reactions
            .iter()
            .map(|r| (r.name.clone(), r.users.clone()))
            .collect()
    }

    fn give_reactions(app: &mut App, id: &str, reactions: &[(&str, &[&str])]) {
        let copy = reacted_copy("r-general", id, 0, reactions);
        app.messages
            .get_mut(&rid("r-general"))
            .unwrap()
            .iter_mut()
            .find(|m| m.id == id)
            .expect("held")
            .reactions = copy.reactions;
    }

    #[test]
    fn refetch_takes_reactions_made_while_offline() {
        let mut app = open_general(10);
        let mut page = page_from(4, 10);
        page[2] = reacted_copy("r-general", "m6", 160, &[("+1", &["bob"])]);
        load(&mut app, "r-general", page);
        assert_eq!(ids(&app, "r-general").len(), 10);
        assert_eq!(
            held_reactions(&app, "m6"),
            [("+1".to_string(), vec!["bob".to_string()])]
        );
        assert!(
            !app.messages[&rid("r-general")][6].edited,
            "a reaction is not an edit"
        );
        // Messages the page did not react to stay as they were.
        assert!(held_reactions(&app, "m7").is_empty());
    }

    #[test]
    fn refetch_drops_a_reaction_removed_while_offline() {
        let mut app = open_general(10);
        give_reactions(&mut app, "m6", &[("+1", &["bob"]), ("tada", &["ana"])]);
        // The page has m6 with only one of them left, and m7 with none (the key absent).
        give_reactions(&mut app, "m7", &[("+1", &["bob"])]);
        let mut page = page_from(4, 10);
        page[2] = reacted_copy("r-general", "m6", 160, &[("tada", &["ana"])]);
        load(&mut app, "r-general", page);
        assert_eq!(
            held_reactions(&app, "m6"),
            [("tada".to_string(), vec!["ana".to_string()])]
        );
        assert!(held_reactions(&app, "m7").is_empty());
    }

    #[test]
    fn refetch_leaves_the_reactions_of_messages_older_than_the_page_alone() {
        let mut app = open_general(10);
        give_reactions(&mut app, "m2", &[("+1", &["bob"])]);
        load(&mut app, "r-general", page_from(6, 10));
        assert_eq!(
            held_reactions(&app, "m2"),
            [("+1".to_string(), vec!["bob".to_string()])]
        );
    }

    #[test]
    fn an_overlapping_page_keeps_one_copy_with_the_newer_reactions() {
        let mut app = open_general(10);
        give_reactions(&mut app, "m6", &[("+1", &["bob"])]);
        let mut page = page_from(4, 10);
        page[2] = reacted_copy(
            "r-general",
            "m6",
            160,
            &[("+1", &["bob", "ana"]), ("tada", &["ana"])],
        );
        load(&mut app, "r-general", page);
        let copies = app.messages[&rid("r-general")]
            .iter()
            .filter(|m| m.id == "m6")
            .count();
        assert_eq!(copies, 1);
        assert_eq!(
            held_reactions(&app, "m6"),
            [
                ("+1".to_string(), vec!["bob".to_string(), "ana".to_string()]),
                ("tada".to_string(), vec!["ana".to_string()])
            ]
        );
    }

    #[test]
    fn refetch_with_reactions_keeps_the_cursor_message_and_row() {
        let mut app = open_general(30);
        let room = rid("r-general");
        let starts = crate::app::messages::row_starts(&app, &room);
        app.msg_views.insert(
            room.clone(),
            crate::app::messages::MsgView {
                cursor: 20,
                top_row: starts[20].saturating_sub(2),
            },
        );
        let before = anchor_of(&app);
        let names: Vec<String> = (0..12).map(|n| format!("custom_{n}")).collect();
        let many: Vec<(&str, &[&str])> = names.iter().map(|n| (n.as_str(), &["bob"][..])).collect();
        let mut page = page_from(10, 30);
        page[3] = reacted_copy("r-general", "m13", 230, &many);
        load(&mut app, "r-general", page);
        assert_eq!(held_reactions(&app, "m13").len(), 12);
        assert_eq!(anchor_of(&app), before);
    }

    #[test]
    fn refetch_does_not_judge_the_page_edges_or_unsent_rows() {
        let mut app = open_general(10);
        app.messages
            .get_mut(&rid("r-general"))
            .unwrap()
            .push(Message {
                send: SendState::Failed,
                ..msg("r-general", "rt-mine-1", 150)
            });
        // A live message in the newest second that the request did not see, and one in the oldest
        // second that lies beyond the page: neither is judged. Nor is the unsent row inside it.
        app.messages.get_mut(&rid("r-general")).unwrap().extend([
            msg("r-general", "same-second-new", 190),
            msg("r-general", "same-second-old", 140),
        ]);
        let mut page = page_from(4, 10);
        page.retain(|m| m.id != "m9");
        load(&mut app, "r-general", page);
        assert_eq!(kind_of(&app, "same-second-old"), MessageKind::Normal);
        assert_eq!(kind_of(&app, "rt-mine-1"), MessageKind::Normal);
        assert_eq!(
            app.messages[&rid("r-general")]
                .iter()
                .find(|m| m.id == "rt-mine-1")
                .unwrap()
                .send,
            SendState::Failed
        );
        assert_eq!(kind_of(&app, "same-second-new"), MessageKind::Normal);
    }

    #[test]
    fn refetch_reconcile_keeps_the_cursor_message_and_row() {
        let mut app = open_general(30);
        let room = rid("r-general");
        let starts = crate::app::messages::row_starts(&app, &room);
        app.msg_views.insert(
            room.clone(),
            crate::app::messages::MsgView {
                cursor: 20,
                top_row: starts[20].saturating_sub(2),
            },
        );
        let before = anchor_of(&app);
        let mut page = page_from(10, 30);
        page[3] = edited_copy("r-general", "m13", 230, &"word ".repeat(80));
        page.remove(1); // m11 deleted offline
        load(&mut app, "r-general", page);
        assert_eq!(kind_of(&app, "m11"), MessageKind::Deleted);
        assert_eq!(anchor_of(&app), before);
    }

    #[test]
    fn gap_larger_than_a_page_reloads_the_room() {
        let mut app = open_general(3);
        press(&mut app, "gg");
        // A pending send must survive the reload.
        app.messages
            .get_mut(&rid("r-general"))
            .unwrap()
            .push(Message {
                send: SendState::Failed,
                ..msg("r-general", "rt-mine-1", 150)
            });
        // The newest page shares no id with what is held.
        let page: Vec<Message> = (100..103)
            .map(|i| msg("r-general", &format!("n{i}"), 1000 + i))
            .collect();
        load(&mut app, "r-general", page);
        assert_eq!(
            ids(&app, "r-general"),
            ["n100", "n101", "n102", "rt-mine-1"]
        );
        assert!(
            !app.msg_views.contains_key(&rid("r-general")),
            "shows the newest again"
        );
        assert!(matches!(
            app.history.get(&rid("r-general")),
            Some(HistoryState::Loaded { .. })
        ));
    }

    #[test]
    fn reconnect_command_restarts_realtime() {
        let mut app = open_general(1);
        update(&mut app, Action::RtRejected);
        assert_eq!(app.rt, RtState::Unavailable);
        press(&mut app, ":reconnect<CR>");
        assert!(app.restart_realtime);
        assert_eq!(app.rt, RtState::Reconnecting);
    }

    // ---- status line (2.7)

    #[test]
    fn status_line_shows_each_connection_state() {
        let mut app = open_general(1);
        let status = |app: &App| {
            render_to_string(app, 100, 24)
                .lines()
                .nth(22)
                .unwrap()
                .to_string()
        };
        assert!(!status(&app).contains("Reconnecting"));
        update(&mut app, Action::RtConnected);
        assert!(!status(&app).contains("Reconnecting"));
        update(&mut app, Action::RtDisconnected);
        assert!(status(&app).contains("Reconnecting"), "{}", status(&app));
        update(&mut app, Action::RtConnected);
        assert!(!status(&app).contains("Reconnecting"));
        update(&mut app, Action::RtRejected);
        let line = status(&app);
        assert!(line.contains("live updates unavailable"), "{line}");
    }
}
