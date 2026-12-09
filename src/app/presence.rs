//! Presence of the users the server tells us about (`dm-presence`, `message-author-presence`).
//!
//! One map from username to what the server said. A user with no entry is unknown and is drawn
//! with no dot, never as offline, unless the last answer was the complete list of present users:
//! then a user it did not name is offline. A user the server listed with a status word the client
//! does not know has an entry with no status, and stays unknown. The map lives in memory, is
//! cleared when the connection drops (no update can arrive then, so any held status could only go
//! stale) and is filled again after the reconnect. Usernames and statuses are private data:
//! nothing here logs them and the `Debug` output shows only a count.

use crate::app::App;
use crate::data::{Room, RoomKind, Status};
use crate::effect::Effect;
use std::collections::HashMap;
use std::fmt;

/// The statuses known so far, keyed by username.
#[derive(Default, Clone, PartialEq)]
pub struct Presence {
    /// `None`: listed by the server with a status word the client does not know.
    by_user: HashMap<String, Option<Status>>,
    /// The last answer was the complete list of present users.
    complete: bool,
}

impl Presence {
    /// The status of `username`: what the server said, offline when the complete list does not
    /// name them, and `None` (unknown) otherwise.
    pub fn get(&self, username: &str) -> Option<Status> {
        match self.by_user.get(username) {
            Some(status) => *status,
            None if self.complete => Some(Status::Offline),
            None => None,
        }
    }

    /// A presence holding `users`, for tests of the code that draws it.
    #[cfg(test)]
    pub fn with(users: &[(&str, Status)], complete: bool) -> Self {
        Presence {
            by_user: users
                .iter()
                .map(|(name, status)| (name.to_string(), Some(*status)))
                .collect(),
            complete,
        }
    }

    fn clear(&mut self) {
        self.by_user.clear();
        self.complete = false;
    }

    /// The number of users with an entry.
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

/// The status a direct message shows: its other user's, or `None` for another kind of room or an
/// unknown status.
pub fn status_of(app: &App, room: &Room) -> Option<Status> {
    if room.kind != RoomKind::DirectMessage {
        return None;
    }
    app.presence.get(&room.name)
}

/// Ask the server for the statuses of its users.
pub fn request(app: &mut App) {
    app.effects.push(Effect::LoadPresence);
}

/// `Action::PresenceLoaded`: the answer replaces what is known.
pub fn on_loaded(app: &mut App, users: Vec<(String, Option<Status>)>, complete: bool) {
    app.presence.by_user = users.into_iter().collect();
    app.presence.complete = complete;
}

/// `Action::PresenceChanged`: update one user.
pub fn on_changed(app: &mut App, username: String, status: Status) {
    app.presence.by_user.insert(username, Some(status));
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
    fn a_change_for_a_user_with_no_dm_is_kept() {
        let mut app = app();
        changed(&mut app, "stranger", Status::Online);
        assert_eq!(app.presence.get("stranger"), Some(Status::Online));
    }

    #[test]
    fn a_channel_never_has_a_status() {
        let mut app = app();
        changed(&mut app, "carol", Status::Online);
        assert_eq!(status_of(&app, &app.rooms[2]), None);
    }

    fn loaded(app: &mut App, users: &[(&str, Option<Status>)], complete: bool) {
        update(
            app,
            Action::PresenceLoaded {
                users: users.iter().map(|(n, s)| (n.to_string(), *s)).collect(),
                complete,
            },
        );
    }

    #[test]
    fn a_loaded_batch_keeps_everyone_listed() {
        let mut app = app();
        loaded(
            &mut app,
            &[
                ("alice", Some(Status::Away)),
                ("bob", Some(Status::Offline)),
                ("stranger", Some(Status::Online)),
            ],
            false,
        );
        assert_eq!(app.presence.len(), 3);
        assert_eq!(status_of(&app, &app.rooms[0]), Some(Status::Away));
        assert_eq!(status_of(&app, &app.rooms[1]), Some(Status::Offline));
        assert_eq!(app.presence.get("stranger"), Some(Status::Online));
    }

    #[test]
    fn a_user_the_list_does_not_name_is_offline_only_when_the_list_is_complete() {
        let mut app = app();
        loaded(&mut app, &[("alice", Some(Status::Online))], false);
        assert_eq!(app.presence.get("bob"), None);
        loaded(&mut app, &[("alice", Some(Status::Online))], true);
        assert_eq!(app.presence.get("bob"), Some(Status::Offline));
        assert_eq!(app.presence.get("alice"), Some(Status::Online));
    }

    #[test]
    fn a_status_word_the_client_does_not_know_stays_unknown_even_in_a_complete_list() {
        let mut app = app();
        loaded(&mut app, &[("alice", None)], true);
        assert_eq!(app.presence.get("alice"), None);
    }

    #[test]
    fn a_new_answer_replaces_the_old_one() {
        let mut app = app();
        loaded(&mut app, &[("alice", Some(Status::Online))], true);
        loaded(&mut app, &[("bob", Some(Status::Busy))], false);
        assert_eq!(app.presence.get("alice"), None);
        assert_eq!(app.presence.get("bob"), Some(Status::Busy));
    }

    #[test]
    fn the_row_context_carries_the_apps_presence() {
        let mut app = app();
        changed(&mut app, "alice", Status::Away);
        assert_eq!(app.row_ctx(&[]).presence.get("alice"), Some(Status::Away));
    }

    #[test]
    fn losing_the_connection_forgets_every_status() {
        let mut app = app();
        changed(&mut app, "alice", Status::Online);
        changed(&mut app, "bob", Status::Away);
        loaded(&mut app, &[], true);
        update(&mut app, Action::RtDisconnected);
        assert!(app.presence.is_empty());
        assert_eq!(
            status_of(&app, &app.rooms[0]),
            None,
            "complete is forgotten too"
        );
    }

    #[test]
    fn statuses_come_back_after_the_reconnect() {
        let mut app = app();
        changed(&mut app, "alice", Status::Online);
        update(&mut app, Action::RtDisconnected);
        update(&mut app, Action::RtConnected);
        assert_eq!(status_of(&app, &app.rooms[0]), None);
        loaded(&mut app, &[("alice", Some(Status::Busy))], true);
        assert_eq!(status_of(&app, &app.rooms[0]), Some(Status::Busy));
    }

    fn requests(app: &mut App) -> usize {
        app.effects
            .drain(..)
            .filter(|effect| matches!(effect, Effect::LoadPresence))
            .count()
    }

    #[test]
    fn loading_the_rooms_asks_for_the_statuses() {
        let rooms = app().rooms;
        let mut fresh = App::new(Size::new(80, 24));
        update(&mut fresh, Action::RoomsLoaded(rooms));
        assert_eq!(requests(&mut fresh), 1);
    }

    #[test]
    fn with_no_dm_the_statuses_are_still_asked_for() {
        let mut app = App::new(Size::new(80, 24));
        update(
            &mut app,
            Action::RoomsLoaded(vec![room("r3", "carol", RoomKind::Channel)]),
        );
        assert_eq!(requests(&mut app), 1);
    }

    #[test]
    fn a_reconnect_asks_again_and_the_first_connection_does_not() {
        let mut app = app();
        update(&mut app, Action::RtConnected);
        assert_eq!(requests(&mut app), 0, "the room list asks at startup");
        update(&mut app, Action::RtDisconnected);
        update(&mut app, Action::RtConnected);
        assert_eq!(requests(&mut app), 1);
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
            Action::PresenceLoaded {
                users: vec![("alice".to_string(), Some(Status::Busy))],
                complete: true,
            },
        );
        assert!(!shown.contains("alice"), "{shown}");
        assert!(!shown.to_lowercase().contains("busy"), "{shown}");
        assert!(shown.contains("1 users"), "{shown}");
    }
}
