//! Presence of the people in the user's direct messages (`dm-presence`).
//!
//! One map from username to `Status`. A user with no entry is unknown and is drawn with no dot,
//! never as offline. Only users that have a direct message are kept, so a change the server
//! reports for anyone else is dropped. The map lives in memory, is cleared when the connection
//! drops (no update can arrive then, so any held status could only go stale) and is filled again
//! after the reconnect. Usernames and statuses are private data: nothing here logs them and the
//! `Debug` output shows only a count.

use crate::app::App;
use crate::data::{Room, RoomKind, Status};
use crate::effect::{Effect, Usernames};
use std::collections::HashMap;
use std::fmt;

/// The statuses known so far, keyed by username.
#[derive(Default, Clone, PartialEq)]
pub struct Presence {
    by_user: HashMap<String, Status>,
}

impl Presence {
    /// The status of `username`, or `None` when it is unknown.
    pub fn get(&self, username: &str) -> Option<Status> {
        self.by_user.get(username).copied()
    }

    fn set(&mut self, username: String, status: Status) {
        self.by_user.insert(username, status);
    }

    fn clear(&mut self) {
        self.by_user.clear();
    }

    /// The number of users with a known status.
    pub fn len(&self) -> usize {
        self.by_user.len()
    }

    pub fn is_empty(&self) -> bool {
        self.by_user.is_empty()
    }
}

impl fmt::Debug for Presence {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Presence(<{} users>)", self.by_user.len())
    }
}

/// True when the user has a direct message with `username`. A direct message is named by the
/// other user's username.
fn has_dm(app: &App, username: &str) -> bool {
    app.rooms
        .iter()
        .any(|room| room.kind == RoomKind::DirectMessage && room.name == username)
}

/// The status a direct message shows: its other user's, or `None` for another kind of room or an
/// unknown status.
pub fn status_of(app: &App, room: &Room) -> Option<Status> {
    if room.kind != RoomKind::DirectMessage {
        return None;
    }
    app.presence.get(&room.name)
}

/// Ask the server for the statuses of the users of the direct messages. Does nothing without a
/// direct message.
pub fn request(app: &mut App) {
    let names: Vec<String> = app
        .rooms
        .iter()
        .filter(|room| room.kind == RoomKind::DirectMessage)
        .map(|room| room.name.clone())
        .collect();
    if !names.is_empty() {
        app.effects.push(Effect::LoadPresence(Usernames(names)));
    }
}

/// `Action::PresenceLoaded`: keep the statuses of users that have a direct message.
pub fn on_loaded(app: &mut App, users: Vec<(String, Status)>) {
    for (username, status) in users {
        if has_dm(app, &username) {
            app.presence.set(username, status);
        }
    }
}

/// `Action::PresenceChanged`: update one user, unless nobody has a direct message with them.
pub fn on_changed(app: &mut App, username: String, status: Status) {
    if has_dm(app, &username) {
        app.presence.set(username, status);
    }
}

/// `Action::RtDisconnected`: forget every status.
pub fn on_disconnected(app: &mut App) {
    app.presence.clear();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action::Action;
    use crate::app::update::update;
    use crate::data::{RoomId, Unread};
    use ratatui::layout::Size;

    fn room(id: &str, name: &str, kind: RoomKind) -> Room {
        Room {
            id: RoomId(id.to_string()),
            name: name.to_string(),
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

    /// An app with a DM with `alice`, a DM with `bob` and a channel called `carol`.
    fn app() -> App {
        let mut app = App::new(Size::new(80, 24));
        app.rooms = vec![
            room("r1", "alice", RoomKind::DirectMessage),
            room("r2", "bob", RoomKind::DirectMessage),
            room("r3", "carol", RoomKind::Channel),
        ];
        app
    }

    fn changed(app: &mut App, username: &str, status: Status) {
        update(
            app,
            Action::PresenceChanged {
                username: username.to_string(),
                status,
            },
        );
    }

    #[test]
    fn parse_knows_the_four_words_and_nothing_else() {
        assert_eq!(Status::parse("online"), Some(Status::Online));
        assert_eq!(Status::parse("away"), Some(Status::Away));
        assert_eq!(Status::parse("busy"), Some(Status::Busy));
        assert_eq!(Status::parse("offline"), Some(Status::Offline));
        assert_eq!(Status::parse("invisible"), None);
        assert_eq!(Status::parse("Online"), None);
        assert_eq!(Status::parse(""), None);
    }

    #[test]
    fn a_status_is_unknown_until_it_arrives() {
        let app = app();
        assert_eq!(status_of(&app, &app.rooms[0]), None);
    }

    #[test]
    fn a_change_sets_and_then_updates_the_status() {
        let mut app = app();
        changed(&mut app, "alice", Status::Online);
        assert_eq!(status_of(&app, &app.rooms[0]), Some(Status::Online));
        changed(&mut app, "alice", Status::Busy);
        assert_eq!(status_of(&app, &app.rooms[0]), Some(Status::Busy));
        assert_eq!(app.presence.len(), 1);
    }

    #[test]
    fn a_change_for_a_user_with_no_dm_is_ignored() {
        let mut app = app();
        changed(&mut app, "stranger", Status::Online);
        assert!(app.presence.is_empty());
    }

    #[test]
    fn a_channel_never_has_a_status() {
        let mut app = app();
        changed(&mut app, "carol", Status::Online);
        assert!(app.presence.is_empty());
        assert_eq!(status_of(&app, &app.rooms[2]), None);
    }

    #[test]
    fn a_loaded_batch_keeps_only_users_with_a_dm() {
        let mut app = app();
        update(
            &mut app,
            Action::PresenceLoaded(vec![
                ("alice".to_string(), Status::Away),
                ("bob".to_string(), Status::Offline),
                ("stranger".to_string(), Status::Online),
            ]),
        );
        assert_eq!(app.presence.len(), 2);
        assert_eq!(status_of(&app, &app.rooms[0]), Some(Status::Away));
        assert_eq!(status_of(&app, &app.rooms[1]), Some(Status::Offline));
    }

    #[test]
    fn losing_the_connection_forgets_every_status() {
        let mut app = app();
        changed(&mut app, "alice", Status::Online);
        changed(&mut app, "bob", Status::Away);
        update(&mut app, Action::RtDisconnected);
        assert!(app.presence.is_empty());
        assert_eq!(status_of(&app, &app.rooms[0]), None);
    }

    #[test]
    fn statuses_come_back_after_the_reconnect() {
        let mut app = app();
        changed(&mut app, "alice", Status::Online);
        update(&mut app, Action::RtDisconnected);
        update(&mut app, Action::RtConnected);
        assert_eq!(status_of(&app, &app.rooms[0]), None);
        update(
            &mut app,
            Action::PresenceLoaded(vec![("alice".to_string(), Status::Busy)]),
        );
        assert_eq!(status_of(&app, &app.rooms[0]), Some(Status::Busy));
    }

    fn requested(app: &mut App) -> Vec<Vec<String>> {
        app.effects
            .drain(..)
            .filter_map(|effect| match effect {
                Effect::LoadPresence(names) => Some(names.0),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn loading_the_rooms_asks_for_the_users_of_the_dms_only() {
        let rooms = app().rooms;
        let mut fresh = App::new(Size::new(80, 24));
        update(&mut fresh, Action::RoomsLoaded(rooms));
        assert_eq!(
            requested(&mut fresh),
            [vec!["alice".to_string(), "bob".to_string()]]
        );
    }

    #[test]
    fn no_dm_means_no_request() {
        let mut app = App::new(Size::new(80, 24));
        update(
            &mut app,
            Action::RoomsLoaded(vec![room("r3", "carol", RoomKind::Channel)]),
        );
        assert!(requested(&mut app).is_empty());
    }

    #[test]
    fn a_reconnect_asks_again_and_the_first_connection_does_not() {
        let mut app = app();
        update(&mut app, Action::RtConnected);
        assert!(
            requested(&mut app).is_empty(),
            "the room list asks at startup"
        );
        update(&mut app, Action::RtDisconnected);
        update(&mut app, Action::RtConnected);
        assert_eq!(
            requested(&mut app),
            [vec!["alice".to_string(), "bob".to_string()]]
        );
    }

    #[test]
    fn debug_output_shows_neither_names_nor_statuses() {
        let mut app = app();
        changed(&mut app, "alice", Status::Busy);
        let shown = format!(
            "{:?} {:?} {:?} {:?}",
            app.presence,
            Status::Busy,
            Action::PresenceChanged {
                username: "alice".to_string(),
                status: Status::Busy,
            },
            Action::PresenceLoaded(vec![("alice".to_string(), Status::Busy)]),
        );
        assert!(!shown.contains("alice"), "{shown}");
        assert!(!shown.to_lowercase().contains("busy"), "{shown}");
        assert!(shown.contains("1 users"), "{shown}");
    }
}
