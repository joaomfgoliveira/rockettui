//! The room info banner (`toggle_room_info`, `gi`): the topic, announcement and description of the
//! open room, shown at the top of the message pane.
//!
//! One flag for the whole client (`App::room_info_shown`), saved on every toggle and read once at
//! start (`Effect::LoadRoomInfoFlag`, off when there is no usable file). The texts
//! live on `Room::info`, read with the room list; turning the banner on, and opening a room while it
//! is on, asks the server for fresh ones (`Effect::LoadRoomInfo`) so a topic changed since startup
//! shows. The texts are untrusted: they are sanitized by the drawing code and never logged.

use crate::app::{App, StatusMsg};
use crate::data::{RoomId, RoomInfo};
use crate::effect::Effect;

/// The status line when the banner is on in a room that has nothing to show.
pub const NO_INFO: &str = "This room has no info";

fn open_room_info(app: &App) -> Option<&RoomInfo> {
    let id = app.current_room.as_ref()?;
    app.rooms.iter().find(|r| &r.id == id).map(|r| &r.info)
}

/// `toggle_room_info`: show or hide the banner. Turning it on asks for the open room's current
/// info, and says so when the room has none to show.
pub fn toggle(app: &mut App) {
    app.room_info_shown = !app.room_info_shown;
    app.room_info_touched = true;
    app.effects
        .push(Effect::SaveRoomInfoFlag(app.room_info_shown));
    if !app.room_info_shown {
        if matches!(&app.status_msg, Some(StatusMsg::Info(text)) if text == NO_INFO) {
            app.status_msg = None;
        }
        return;
    }
    let Some(room) = app.current_room.clone() else {
        return;
    };
    if open_room_info(app).is_some_and(RoomInfo::is_empty) {
        app.status_msg = Some(StatusMsg::Info(NO_INFO.to_string()));
    }
    app.effects.push(Effect::LoadRoomInfo { room });
}

/// The saved flag was read at start. It sets the banner only when the user has not toggled it yet;
/// when it turns it on, the open room's info is asked for so the banner is fresh. A late answer
/// never undoes a choice the user made.
pub fn on_flag_loaded(app: &mut App, on: bool) {
    if app.room_info_touched {
        return;
    }
    app.room_info_shown = on;
    if on {
        on_open(app);
    }
}

/// The open room changed (called from `App::open_room`): with the banner on, refresh the new
/// room's info.
pub fn on_open(app: &mut App) {
    if !app.room_info_shown {
        return;
    }
    if let Some(room) = app.current_room.clone() {
        app.effects.push(Effect::LoadRoomInfo { room });
    }
}

/// The answer to `Effect::LoadRoomInfo`. An answer for a room that is not in the list is dropped.
/// Once the open room has something to show, the "no info" notice goes.
pub fn on_loaded(app: &mut App, room: &RoomId, info: RoomInfo) {
    let Some(entry) = app.rooms.iter_mut().find(|r| &r.id == room) else {
        return;
    };
    let has_info = !info.is_empty();
    entry.info = info;
    if has_info
        && app.current_room.as_ref() == Some(room)
        && matches!(&app.status_msg, Some(StatusMsg::Info(text)) if text == NO_INFO)
    {
        app.status_msg = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::{Room, RoomKind, Unread};
    use crate::test_util::{app_80x24, press};

    fn room(id: &str, info: RoomInfo) -> Room {
        Room {
            id: RoomId(id.to_string()),
            name: id.to_string(),
            kind: RoomKind::Channel,
            encrypted: false,
            private: false,
            unread: Unread::default(),
            last_seen: None,
            last_activity: 0,
            threads: Default::default(),
            info,
            notify: Default::default(),
        }
    }

    fn topic(text: &str) -> RoomInfo {
        RoomInfo {
            topic: text.to_string(),
            ..RoomInfo::default()
        }
    }

    fn app_with(rooms: Vec<Room>, open: Option<&str>) -> App {
        let mut app = app_80x24();
        app.rooms = rooms;
        app.folders.clear();
        app.messages.clear();
        app.current_room = open.map(|id| RoomId(id.to_string()));
        app.effects.clear();
        app
    }

    fn load(room: &str) -> Effect {
        Effect::LoadRoomInfo {
            room: RoomId(room.to_string()),
        }
    }

    #[test]
    fn off_at_startup() {
        assert!(!app_80x24().room_info_shown);
    }

    #[test]
    fn gi_turns_the_banner_on_and_asks_for_fresh_info() {
        let mut app = app_with(vec![room("a", topic("hello"))], Some("a"));
        press(&mut app, "gi");
        assert!(app.room_info_shown);
        assert_eq!(app.effects, [Effect::SaveRoomInfoFlag(true), load("a")]);
        assert!(app.status_msg.is_none());
    }

    #[test]
    fn gi_again_turns_it_off_and_asks_for_nothing() {
        let mut app = app_with(vec![room("a", topic("hello"))], Some("a"));
        press(&mut app, "gi");
        app.effects.clear();
        press(&mut app, "gi");
        assert!(!app.room_info_shown);
        assert_eq!(app.effects, [Effect::SaveRoomInfoFlag(false)]);
    }

    #[test]
    fn a_room_without_info_says_so_and_keeps_the_flag_on() {
        let mut app = app_with(vec![room("dm", RoomInfo::default())], Some("dm"));
        press(&mut app, "gi");
        assert!(app.room_info_shown);
        assert!(
            matches!(&app.status_msg, Some(StatusMsg::Info(text)) if text == NO_INFO),
            "the status line says the room has no info"
        );
    }

    #[test]
    fn the_notice_goes_when_the_answer_has_info() {
        let mut app = app_with(vec![room("a", RoomInfo::default())], Some("a"));
        press(&mut app, "gi");
        update_loaded(&mut app, "a", topic("now there is one"));
        assert!(app.status_msg.is_none());
        assert_eq!(app.rooms[0].info.topic, "now there is one");
    }

    #[test]
    fn turning_it_off_clears_the_notice() {
        let mut app = app_with(vec![room("a", RoomInfo::default())], Some("a"));
        press(&mut app, "gi");
        press(&mut app, "gi");
        assert!(app.status_msg.is_none());
    }

    #[test]
    fn with_no_room_open_it_only_flips_the_flag() {
        let mut app = app_with(vec![room("a", topic("hello"))], None);
        press(&mut app, "gi");
        assert!(app.room_info_shown);
        assert_eq!(app.effects, [Effect::SaveRoomInfoFlag(true)]);
    }

    #[test]
    fn opening_a_room_with_the_banner_on_refreshes_it() {
        let mut app = app_with(
            vec![room("a", topic("one")), room("b", topic("two"))],
            Some("a"),
        );
        press(&mut app, "gi");
        app.effects.clear();
        app.open_room(RoomId("b".to_string()));
        assert!(app.room_info_shown, "the flag follows the user");
        assert!(app.effects.contains(&load("b")));
    }

    #[test]
    fn opening_a_room_with_the_banner_off_asks_for_nothing() {
        let mut app = app_with(
            vec![room("a", topic("one")), room("b", topic("two"))],
            Some("a"),
        );
        app.open_room(RoomId("b".to_string()));
        assert!(!app.effects.contains(&load("b")));
    }

    #[test]
    fn an_answer_for_the_open_room_updates_its_info() {
        let mut app = app_with(vec![room("a", topic("old"))], Some("a"));
        update_loaded(&mut app, "a", topic("new"));
        assert_eq!(app.rooms[0].info.topic, "new");
    }

    #[test]
    fn a_late_answer_lands_on_its_own_room_only() {
        let mut app = app_with(
            vec![room("a", topic("one")), room("b", topic("two"))],
            Some("b"),
        );
        update_loaded(&mut app, "a", topic("late"));
        assert_eq!(app.rooms[0].info.topic, "late");
        assert_eq!(app.rooms[1].info.topic, "two");
    }

    #[test]
    fn an_answer_for_an_unknown_room_is_dropped() {
        let mut app = app_with(vec![room("a", topic("one"))], Some("a"));
        update_loaded(&mut app, "gone", topic("x"));
        assert_eq!(app.rooms[0].info.topic, "one");
    }

    fn update_loaded(app: &mut App, room: &str, info: RoomInfo) {
        crate::app::update::update(
            app,
            crate::action::Action::RoomInfoLoaded {
                room: RoomId(room.to_string()),
                info,
            },
        );
    }

    fn saves(app: &App) -> Vec<bool> {
        app.effects
            .iter()
            .filter_map(|e| match e {
                Effect::SaveRoomInfoFlag(on) => Some(*on),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn every_toggle_saves_the_new_flag_and_nothing_else_is_written() {
        let mut app = app_with(vec![room("a", topic("hello"))], Some("a"));
        press(&mut app, "gigi");
        assert_eq!(saves(&app), [true, false]);
        assert!(
            app.effects
                .iter()
                .all(|e| matches!(e, Effect::SaveRoomInfoFlag(_) | Effect::LoadRoomInfo { .. }))
        );
    }

    #[test]
    fn a_saved_on_shows_the_banner_and_asks_for_fresh_info() {
        let mut app = app_with(vec![room("a", topic("hello"))], Some("a"));
        crate::app::update::update(&mut app, crate::action::Action::RoomInfoFlagLoaded(true));
        assert!(app.room_info_shown);
        assert_eq!(app.effects, [load("a")], "nothing is saved by a load");
        assert!(!app.room_info_touched);
    }

    #[test]
    fn a_saved_off_or_no_file_leaves_the_banner_hidden() {
        let mut app = app_with(vec![room("a", topic("hello"))], Some("a"));
        crate::app::update::update(&mut app, crate::action::Action::RoomInfoFlagLoaded(false));
        assert!(!app.room_info_shown);
        assert!(app.effects.is_empty());
    }

    #[test]
    fn a_saved_on_before_a_room_is_open_asks_for_nothing_yet() {
        let mut app = app_with(vec![room("a", topic("hello"))], None);
        crate::app::update::update(&mut app, crate::action::Action::RoomInfoFlagLoaded(true));
        assert!(app.room_info_shown);
        assert!(app.effects.is_empty());
        app.open_room(RoomId("a".to_string()));
        assert_eq!(app.effects, [load("a")]);
    }

    #[test]
    fn a_late_answer_never_undoes_a_toggle() {
        let mut app = app_with(vec![room("a", topic("hello"))], Some("a"));
        press(&mut app, "gi");
        crate::app::update::update(&mut app, crate::action::Action::RoomInfoFlagLoaded(false));
        assert!(app.room_info_shown, "the user turned it on");
        press(&mut app, "gi");
        crate::app::update::update(&mut app, crate::action::Action::RoomInfoFlagLoaded(true));
        assert!(!app.room_info_shown, "the user turned it off");
    }
}
