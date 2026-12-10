//! Domain types shared by the model, the reducer and (later) the view, plus the data-source seam.
//!
//! Everything in here reaches `App` only as an `Action` produced by a data source
//! (`fake::seed()` in Phase 1, REST tasks in Phase 3).

pub mod fake;

use std::collections::HashSet;

/// Stable room identifier (the server room id in later phases).
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RoomId(pub String);

/// Stable folder identifier.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FolderId(pub String);

/// The five Rocket.Chat room kinds the sidebar has to represent (D-12).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoomKind {
    Channel,
    PrivateGroup,
    Discussion,
    Team,
    DirectMessage,
}

/// The presence status of a user, as the sidebar shows it for a direct message.
///
/// Only the four statuses the web client has. A status word the client does not know is not a
/// `Status` (`parse` gives `None`), so it is shown as unknown and never as offline. The `Debug`
/// output hides the value: a status is private data, like the username it belongs to.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Online,
    Away,
    Busy,
    Offline,
}

impl Status {
    /// The status named by the server's word (`online`, `away`, `busy`, `offline`), or `None`.
    pub fn parse(word: &str) -> Option<Status> {
        match word {
            "online" => Some(Status::Online),
            "away" => Some(Status::Away),
            "busy" => Some(Status::Busy),
            "offline" => Some(Status::Offline),
            _ => None,
        }
    }
}

impl Status {
    /// The status of a numeric code of the realtime stream: `0` offline, `1` online, `2` away,
    /// `3` busy (Rocket.Chat's own order). Offline and online were measured on 8.9.1; away and busy
    /// follow the server's mapping and are to be confirmed against a live server. Any other code is
    /// `None`, so an event the client does not understand changes nothing.
    pub fn from_code(code: i64) -> Option<Status> {
        match code {
            0 => Some(Status::Offline),
            1 => Some(Status::Online),
            2 => Some(Status::Away),
            3 => Some(Status::Busy),
            _ => None,
        }
    }
}

impl std::fmt::Debug for Status {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Status(..)")
    }
}

/// The server's unread state of a room: the alert flag, the unread message count and the mention
/// total (user mentions plus group mentions). Never computed from the messages the app holds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Unread {
    pub flagged: bool,
    pub count: u32,
    pub mentions: u32,
}

/// What one live subscription update says about the unread state. A key the update lacks is `None`
/// and leaves the held value alone.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UnreadUpdate {
    pub alert: Option<bool>,
    pub unread: Option<u32>,
    pub user_mentions: Option<u32>,
    pub group_mentions: Option<u32>,
    pub threads: ThreadUnreadUpdate,
}

/// The thread fields of one live subscription update. A field the update lacks is `None` and keeps
/// the held set; a field it carries, even empty, replaces the held set whole (so ids of deleted
/// threads drop out).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ThreadUnreadUpdate {
    pub unread: Option<HashSet<String>>,
    pub user: Option<HashSet<String>>,
    pub group: Option<HashSet<String>>,
}

impl ThreadUnreadUpdate {
    pub fn is_empty(&self) -> bool {
        self.unread.is_none() && self.user.is_none() && self.group.is_none()
    }
}

impl UnreadUpdate {
    /// True when the update carries none of the unread keys (it is about something else).
    pub fn is_empty(&self) -> bool {
        self.alert.is_none()
            && self.unread.is_none()
            && self.user_mentions.is_none()
            && self.group_mentions.is_none()
            && self.threads.is_empty()
    }
}

impl Unread {
    /// An unread room with no count: what a test or the fake data needs.
    pub fn flag() -> Self {
        Unread {
            flagged: true,
            ..Unread::default()
        }
    }

    /// Whether the room is unread: the server flagged it or it holds a positive count.
    pub fn is_unread(&self) -> bool {
        self.flagged || self.count > 0
    }

    /// Apply a live update; only the keys it carries change. `flagged` follows `alert` (absent
    /// means not alerting, as long as the update speaks of unread at all). A zero count with no
    /// mention keys also clears the mentions, since a read room has none.
    pub fn merge(&mut self, update: UnreadUpdate) {
        if update.is_empty() {
            return;
        }
        if update.alert.is_some() || update.unread.is_some() {
            self.flagged = update.alert.unwrap_or(false);
        }
        if let Some(count) = update.unread {
            self.count = count;
        }
        if update.user_mentions.is_some() || update.group_mentions.is_some() {
            self.mentions = update
                .user_mentions
                .unwrap_or(0)
                .saturating_add(update.group_mentions.unwrap_or(0));
        } else if update.unread == Some(0) {
            self.mentions = 0;
        }
    }
}

/// The server's thread unread state of a room: the ids of the threads with replies the user has not
/// read (`tunread`) and the subsets where the user (`tunreadUser`) or a group (`tunreadGroup`,
/// `@all` and `@here`) was mentioned. Sets of ids, never counts: the app does not see every reply.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ThreadUnread {
    pub unread: HashSet<String>,
    pub user: HashSet<String>,
    pub group: HashSet<String>,
}

impl ThreadUnread {
    /// The number of unread threads: what the sidebar badge shows.
    pub fn count(&self) -> usize {
        self.unread.len()
    }

    /// Whether the thread is unread.
    pub fn is_unread(&self, thread: &str) -> bool {
        self.unread.contains(thread)
    }

    /// Apply a live update: a field it carries replaces the held set, a field it lacks keeps it.
    pub fn merge(&mut self, update: &ThreadUnreadUpdate) {
        if let Some(unread) = &update.unread {
            self.unread.clone_from(unread);
        }
        if let Some(user) = &update.user {
            self.user.clone_from(user);
        }
        if let Some(group) = &update.group {
            self.group.clone_from(group);
        }
    }

    /// Whether the user was mentioned (by name or by group) in any unread thread.
    pub fn has_mention(&self) -> bool {
        !self.user.is_empty() || !self.group.is_empty()
    }
}

/// A room as the sidebar sees it.
#[derive(Clone, Debug, PartialEq)]
pub struct Room {
    pub id: RoomId,
    pub name: String,
    pub kind: RoomKind,
    pub encrypted: bool,
    /// True when the server room type is `p`; it selects `groups.history`. Private groups are
    /// always `p`, discussions and teams can be either.
    pub private: bool,
    pub unread: Unread,
    /// Unix seconds when the user last read the room (`ls` of the subscription); `None` when the
    /// server has none (a room never read). Only the unread divider uses it.
    pub last_seen: Option<i64>,
    /// Unix seconds of the last activity in the room.
    pub last_activity: i64,
    /// Which threads of the room have replies the user has not read, as the server says.
    pub threads: ThreadUnread,
    /// The topic, description and announcement, for the room info banner.
    pub info: RoomInfo,
    /// The server's notification preferences for this room, for the desktop notifications.
    pub notify: NotifyPrefs,
}

/// How much of a room the server wants to notify about, from the subscription's desktop level.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NotifyLevel {
    /// Every message (also the account default and any value this client does not know, so an
    /// unrecognised level can only make the app louder, never silent).
    #[default]
    All,
    Mentions,
    Nothing,
}

/// The per-room notification preferences the server keeps on the subscription.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NotifyPrefs {
    /// The room is muted for this user (`disableNotifications`).
    pub muted: bool,
    pub level: NotifyLevel,
}

impl NotifyPrefs {
    /// Whether the server lets an ordinary message of this room (not a mention, not a DM) notify.
    pub fn allows_ordinary(self) -> bool {
        !self.muted && self.level == NotifyLevel::All
    }
}

/// The texts a room carries for its readers. An empty string means the room has none. Untrusted
/// text: sanitize before drawing, never log.
#[derive(Clone, PartialEq, Default)]
pub struct RoomInfo {
    pub topic: String,
    pub description: String,
    pub announcement: String,
}

impl RoomInfo {
    /// True when the room has none of the three texts.
    pub fn is_empty(&self) -> bool {
        self.topic.is_empty() && self.description.is_empty() && self.announcement.is_empty()
    }
}

/// Redacting `Debug`: lengths only. No topic, description or announcement is printed.
impl std::fmt::Debug for RoomInfo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RoomInfo")
            .field("topic_len", &self.topic.len())
            .field("description_len", &self.description.len())
            .field("announcement_len", &self.announcement.len())
            .finish()
    }
}

impl Room {
    /// Whether the room counts as unread for the sidebar: the server flagged it, it holds unread
    /// messages, or it has unread threads. The room's own count and flag stay what the server says
    /// (`unread`); this is only the one place the sidebar asks "is this room unread".
    pub fn is_unread(&self) -> bool {
        self.unread.is_unread() || self.threads.count() > 0
    }
}

/// A user-defined sidebar folder; membership is by room id (D-12).
#[derive(Clone, Debug, PartialEq)]
pub struct Folder {
    pub id: FolderId,
    pub name: String,
    pub room_ids: Vec<RoomId>,
}

/// What a message is, for drawing: an ordinary message or a server system message (D-15).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MessageKind {
    #[default]
    Normal,
    /// A server system message (joined, left, topic changed, ...), drawn dim as a one-liner.
    System,
    /// A message that was deleted while the app was running: a tombstone that keeps the id, author
    /// and time, with an empty body. Session-only: history never returns deleted messages.
    Deleted,
}

/// Where a message stands on its way to the server (MSG-02). Messages that came from the server
/// are `Sent`; the other four belong to a message this client composed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SendState {
    /// A server message: delivered and stored, or loaded from history.
    #[default]
    Sent,
    /// Waiting its turn in its room. `reconcile` is true when the last attempt's outcome was
    /// unknown, so the retry first asks `chat.getMessage` whether the server already holds it.
    Queued { reconcile: bool },
    /// The one request in flight for its room.
    Sending,
    /// Definitely not delivered: the server refused it or the request never left (D-06).
    Failed,
    /// The outcome is unknown: the request may or may not have reached the server (D-07, D-18).
    Unconfirmed,
}

impl SendState {
    /// True while the message is waiting for or inside its request (`Queued` or `Sending`).
    pub fn is_pending(self) -> bool {
        matches!(self, SendState::Queued { .. } | SendState::Sending)
    }

    /// True for every state but `Sent`.
    pub fn is_unsent(self) -> bool {
        self != SendState::Sent
    }
}

/// One chat message. Its `Debug` is written by hand and prints no body or author text.
#[derive(Clone, PartialEq)]
pub struct Message {
    pub id: String,
    pub room_id: RoomId,
    pub author: String,
    /// Unix seconds.
    pub ts: i64,
    pub body: String,
    /// `System` marks a server system message, drawn dim per D-15.
    pub kind: MessageKind,
    /// `Sent` for every server message; the other states mark a message this client sent.
    pub send: SendState,
    /// True when the server reports the message as edited (`editedAt`), live or in history.
    pub edited: bool,
    /// True when `body` is exactly the text the server stores for the message: false for a message
    /// with a file or attachment (its body then has ` [attachment: ..]` text appended), for the
    /// encrypted placeholder and for a system message. Only a plain-text message can be edited or
    /// deleted by this client, so edit text is never written back from display text.
    pub plain_text: bool,
    /// The reactions in the order the server lists them; empty when there are none.
    pub reactions: Vec<Reaction>,
    /// The id of the thread parent when this message is a reply (`tmid`); `None` for any other.
    pub tmid: Option<String>,
    /// True for a reply that was also sent to the channel (`tshow`): it shows in the main flow.
    pub tshow: bool,
    /// On a thread parent, how many replies it has (`tcount`); 0 for any other message.
    pub tcount: u32,
    /// On a thread parent, unix seconds of the last reply (`tlm`).
    pub tlm: Option<i64>,
    /// On a thread parent, the ids of the users who follow the thread (`replies`); `None` when the
    /// server did not say. Private: only compared with the own user id, never drawn or logged.
    pub followers: Option<Vec<String>>,
    /// The users and channels the server says the text references (`mentions`, `channels`);
    /// `None` when the message carried neither list (older history, other servers). Private:
    /// drawn as highlights and used to open a channel, never logged.
    pub refs: Option<Refs>,
    /// The files and attachments of the message, in the order the server lists them; empty when
    /// there are none. Private: names and paths are never drawn raw, logged or formatted.
    pub attachments: Vec<Attachment>,
    /// The message this one quotes (`message-quote`): the author, the text and the link the server
    /// keeps for it. Private: quoted content is never logged or formatted.
    pub quote: Option<Box<Quote>>,
    /// The title and description the server fetched for the links of the message
    /// (`link-preview`), in the order the server lists them; empty when there are none. Private:
    /// untrusted page text, never logged or formatted.
    pub previews: Vec<LinkPreview>,
    /// The UI Kit blocks an app attached to the message (`message-app-blocks`), flattened to what
    /// is drawn, in order; empty when there are none. Private: untrusted text, never logged.
    pub blocks: Vec<AppBlock>,
}

/// One drawn part of an app's blocks: a line of text (a section, a field or a context element)
/// that may carry the label of a button or menu beside it, or a rule. Never fetched or acted on.
#[derive(Clone, PartialEq)]
pub enum AppBlock {
    Text {
        text: String,
        /// A context line, drawn dim.
        dim: bool,
        /// The button or menu of a section: its label is drawn, and a button that carries every
        /// id it needs can be pressed (`message-app-actions`).
        action: Option<BlockAction>,
    },
    Rule,
}

/// The button or menu of a section: the label drawn beside the text and, for a button the client
/// may press, what the server needs to hear about the press.
#[derive(Clone, PartialEq)]
pub struct BlockAction {
    pub label: String,
    /// `None` for a menu, and for a button that lacks an id, has a confirmation dialog or names an
    /// app that is not a plain id.
    pub press: Option<Press>,
    /// The options of an `overflow` menu the client may press, each by its text; empty for a button
    /// and for a menu with nothing it can send.
    pub menu: Vec<MenuOption>,
}

impl BlockAction {
    /// A label that cannot be pressed.
    pub fn label(label: &str) -> Self {
        BlockAction {
            label: label.to_string(),
            press: None,
            menu: Vec::new(),
        }
    }
}

/// One option of an `overflow` menu: its text and what choosing it sends. Untrusted text.
#[derive(Clone, PartialEq)]
pub struct MenuOption {
    pub text: String,
    pub press: Press,
}

/// Redacting `Debug`: nothing of the text or the ids is printed.
impl std::fmt::Debug for MenuOption {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MenuOption").finish_non_exhaustive()
    }
}

/// What one press of a button sends as a UI Kit `blockAction`: the ids the server put on the
/// element and its value. Every field is untrusted text: never drawn, logged or formatted.
#[derive(Clone, PartialEq)]
pub struct Press {
    pub app_id: String,
    pub block_id: String,
    pub action_id: String,
    pub value: serde_json::Value,
}

/// Redacting `Debug`: nothing of the label or the ids is printed.
impl std::fmt::Debug for BlockAction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BlockAction")
            .field("press", &self.press.is_some())
            .field("menu", &self.menu.len())
            .finish_non_exhaustive()
    }
}

impl std::fmt::Debug for Press {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Press").finish_non_exhaustive()
    }
}

/// Redacting `Debug`: nothing of the text is printed.
impl std::fmt::Debug for AppBlock {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AppBlock").finish_non_exhaustive()
    }
}

/// What the server knows about one link of a message: its target and the text of its page. Every
/// field is untrusted: sanitize before drawing. Built only from server metadata, never fetched.
#[derive(Clone, PartialEq)]
pub struct LinkPreview {
    pub url: String,
    /// The Open Graph title, else the page title.
    pub title: Option<String>,
    /// The Open Graph description.
    pub description: Option<String>,
}

/// Redacting `Debug`: nothing of the link or its text is printed.
impl std::fmt::Debug for LinkPreview {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LinkPreview").finish_non_exhaustive()
    }
}

/// The message another message quotes: what the server reports as a quote attachment
/// (`message_link`, `author_name`, `text`). Every field is untrusted text: sanitize before drawing.
#[derive(Clone, PartialEq)]
pub struct Quote {
    /// The permalink of the quoted message, the same one the server keeps at the start of the
    /// text of the quoting message.
    pub link: String,
    /// The username of the quoted author.
    pub author: String,
    /// The quoted text.
    pub text: String,
}

/// Redacting `Debug`: lengths only. No link, author or text is printed.
impl std::fmt::Debug for Quote {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Quote")
            .field("link_len", &self.link.len())
            .field("author_len", &self.author.len())
            .field("text_len", &self.text.len())
            .finish()
    }
}

/// What kind of file an attachment is, from its media type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttachmentKind {
    Image,
    Video,
    Audio,
    Other,
}

/// One file or attachment of a message. Every text field is untrusted: sanitize before drawing.
#[derive(Clone, PartialEq)]
pub struct Attachment {
    pub kind: AttachmentKind,
    pub name: String,
    /// The server path of the file, only when it starts with `/file-upload/`: the one thing that
    /// may be requested. Absolute addresses and link previews of other sites leave it `None`.
    pub path: Option<String>,
    /// The path of the original file when the server shows a thumbnail under `path` (same rules
    /// as `path`); `None` when `path` already is the original.
    pub full_path: Option<String>,
    pub mime: Option<String>,
    /// Size in bytes as the server reports it.
    pub size: Option<u64>,
    /// Pixel width and height of an image as the server reports it.
    pub dims: Option<(u32, u32)>,
}

/// Redacting `Debug`: the kind only. No name, path or media type is printed.
impl std::fmt::Debug for Attachment {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Attachment")
            .field("kind", &self.kind)
            .finish()
    }
}

/// The mentions and channel references of one message, as the server lists them.
#[derive(Clone, PartialEq, Default)]
pub struct Refs {
    /// Usernames without the `@`. Untrusted text: sanitize before drawing.
    pub mentions: Vec<String>,
    /// Room names without the `#`. Untrusted text: sanitize before drawing.
    pub channels: Vec<String>,
}

/// Redacting `Debug`: counts only. No username or room name is printed.
impl std::fmt::Debug for Refs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Refs")
            .field("mentions", &self.mentions.len())
            .field("channels", &self.channels.len())
            .finish()
    }
}

impl Message {
    /// True when the thread of this parent is followed by the user with id `own_id`. A parent
    /// whose follower list is unknown counts as not followed.
    pub fn followed_by(&self, own_id: &str) -> bool {
        self.followers
            .as_ref()
            .is_some_and(|f| f.iter().any(|id| id == own_id))
    }

    /// True when the main message flow draws and counts this message: everything but a thread
    /// reply that was not also sent to the channel.
    pub fn in_main_flow(&self) -> bool {
        self.tmid.is_none() || self.tshow
    }
}

/// One reaction of a message: the shortcode and who gave it.
#[derive(Clone, PartialEq)]
pub struct Reaction {
    /// The shortcode without the colons (`+1`, `thumbsup_tone2`, `partyparrot`). Untrusted text:
    /// sanitize before drawing.
    pub name: String,
    /// The usernames that gave it, in the order the server lists them. Never empty. Private: only
    /// drawn on screen, never logged.
    pub users: Vec<String>,
}

/// A member of a room, for the mention box: the username and the real name when the server has one.
/// Untrusted text: sanitize before drawing. Never printed: the `Debug` shows nothing of it.
#[derive(Clone, Default, PartialEq)]
pub struct Member {
    pub username: String,
    pub name: Option<String>,
}

impl std::fmt::Debug for Member {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Member")
    }
}

/// A custom emoji of the server: its name (no colons) and the other names it answers to. Untrusted
/// text: sanitize before drawing. Never printed: the `Debug` shows only how many aliases it has.
#[derive(Clone, Default, PartialEq)]
pub struct CustomEmoji {
    pub name: String,
    pub aliases: Vec<String>,
    /// The file extension of the image as the server lists it (`png`), empty when it lists none.
    pub ext: String,
    /// The server's `etag` of the image, empty when it lists none: a changed image has a new one.
    pub etag: String,
}

impl std::fmt::Debug for CustomEmoji {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CustomEmoji")
            .field("aliases", &self.aliases.len())
            .finish()
    }
}

/// Redacting `Debug`: the count only. Neither the shortcode nor the usernames are printed.
impl std::fmt::Debug for Reaction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Reaction")
            .field("users", &self.users.len())
            .finish()
    }
}

/// Redacting `Debug` (T-01-03): only the id, the room id, the body length, the send state and the
/// number of reactions.
impl std::fmt::Debug for Message {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Message")
            .field("id", &self.id)
            .field("room_id", &self.room_id)
            .field("body_len", &self.body.len())
            .field("send", &self.send)
            .field("edited", &self.edited)
            .field("plain_text", &self.plain_text)
            .field("reactions", &self.reactions.len())
            .field("refs", &self.refs)
            .field("attachments", &self.attachments.len())
            .field("quote", &self.quote)
            .field("previews", &self.previews.len())
            .field("blocks", &self.blocks.len())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::app_80x24;

    #[test]
    fn with_fake_data_loads_everything() {
        let app = app_80x24();
        assert_eq!(app.rooms.len(), 8);
        assert_eq!(app.folders.len(), 2);
        for room in &app.rooms {
            assert!(app.messages.contains_key(&room.id), "{}", room.name);
        }
    }

    #[test]
    fn debug_hides_attachment_names_and_paths() {
        let mut message = crate::test_util::sample_message("m1");
        let sentinel = |kind: AttachmentKind, tag: &str, mime: &str| Attachment {
            kind,
            name: format!("SENTINEL-NAME-{tag}.bin"),
            path: Some(format!("/file-upload/SENTINEL-PATH-{tag}/x")),
            full_path: Some(format!("/file-upload/SENTINEL-FULL-{tag}/x")),
            mime: Some(format!("{mime}/SENTINEL-MIME-{tag}")),
            size: Some(1234),
            dims: Some((777, 888)),
        };
        message.attachments = vec![
            sentinel(AttachmentKind::Image, "7b2f", "image"),
            sentinel(AttachmentKind::Video, "3d8c", "video"),
            sentinel(AttachmentKind::Audio, "9e41", "audio"),
        ];
        for shown in [
            format!("{message:?}"),
            format!("{message:#?}"),
            format!("{:?}", message.attachments),
        ] {
            for secret in [
                "SENTINEL-NAME",
                "SENTINEL-PATH",
                "SENTINEL-FULL",
                "SENTINEL-MIME",
                "1234",
                "777",
            ] {
                assert!(!shown.contains(secret), "{secret} in {shown}");
            }
        }
        assert!(format!("{message:?}").contains("attachments: 3"));
    }

    #[test]
    fn debug_shows_only_the_number_of_blocks() {
        let mut message = crate::test_util::sample_message("m1");
        message.blocks = vec![AppBlock::Text {
            text: "SENTINEL-TEXT".to_string(),
            dim: false,
            action: Some(BlockAction {
                label: "SENTINEL-LABEL".to_string(),
                press: Some(Press {
                    app_id: "SENTINEL-APP".to_string(),
                    block_id: "SENTINEL-BLOCK".to_string(),
                    action_id: "SENTINEL-ACTION".to_string(),
                    value: serde_json::json!("SENTINEL-VALUE"),
                }),
                menu: vec![MenuOption {
                    text: "SENTINEL-OPTION".to_string(),
                    press: Press {
                        app_id: "SENTINEL-APP".to_string(),
                        block_id: "SENTINEL-BLOCK".to_string(),
                        action_id: "SENTINEL-ACTION".to_string(),
                        value: serde_json::json!("SENTINEL-VALUE"),
                    },
                }],
            }),
        }];
        for shown in [
            format!("{message:?}"),
            format!("{message:#?}"),
            format!("{:?}", message.blocks[0]),
            format!("{:?}", message.blocks[0]),
            format!(
                "{:#?}",
                match &message.blocks[0] {
                    AppBlock::Text { action, .. } => action.clone(),
                    AppBlock::Rule => None,
                }
            ),
        ] {
            assert!(!shown.contains("SENTINEL"), "{shown}");
        }
        assert!(format!("{message:?}").contains("blocks: 1"));
    }

    #[test]
    fn debug_shows_only_the_number_of_previews() {
        let mut message = crate::test_util::sample_message("m1");
        message.previews = vec![LinkPreview {
            url: "https://SENTINEL-URL.example/x".to_string(),
            title: Some("SENTINEL-TITLE".to_string()),
            description: Some("SENTINEL-DESC".to_string()),
        }];
        for shown in [
            format!("{message:?}"),
            format!("{message:#?}"),
            format!("{:?}", message.previews[0]),
        ] {
            assert!(!shown.contains("SENTINEL"), "{shown}");
        }
        assert!(format!("{message:?}").contains("previews: 1"));
    }

    #[test]
    fn debug_shows_only_the_number_of_reactions() {
        let message = Message {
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
            reactions: vec![Reaction {
                name: "SENTINEL-REACTION-5c1e".to_string(),
                users: vec!["SENTINEL-USER-9a4d".to_string(), "other".to_string()],
            }],
            id: "general-000".to_string(),
            room_id: RoomId("general".to_string()),
            author: "someone".to_string(),
            ts: 0,
            body: "text".to_string(),
            kind: MessageKind::Normal,
            send: SendState::Sent,
        };
        for shown in [format!("{message:?}"), format!("{:#?}", message)] {
            assert!(!shown.contains("SENTINEL-REACTION-5c1e"), "{shown}");
            assert!(!shown.contains("SENTINEL-USER-9a4d"), "{shown}");
            assert!(shown.contains("reactions: 1"), "{shown}");
        }
        let one = format!("{:?}", message.reactions[0]);
        assert!(!one.contains("SENTINEL"), "{one}");
    }

    #[test]
    fn debug_shows_only_the_number_of_mentions_and_channels() {
        let mut message = crate::test_util::sample_message("m1");
        message.refs = Some(Refs {
            mentions: vec!["SENTINEL-MENTION-6d2f".to_string()],
            channels: vec!["SENTINEL-CHANNEL-81ac".to_string(), "b".to_string()],
        });
        for shown in [format!("{message:?}"), format!("{message:#?}")] {
            assert!(!shown.contains("SENTINEL"), "{shown}");
            assert!(shown.contains("mentions: 1"), "{shown}");
            assert!(shown.contains("channels: 2"), "{shown}");
        }
    }

    #[test]
    fn debug_redacts() {
        let message = Message {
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
            id: "general-000".to_string(),
            room_id: RoomId("general".to_string()),
            author: "SENTINEL-AUTHOR-2b9d".to_string(),
            ts: 0,
            body: "SENTINEL-BODY-7f3a".to_string(),
            kind: MessageKind::Normal,
            send: SendState::Sent,
        };
        let shown = format!("{message:?}");
        assert!(!shown.contains("SENTINEL-BODY-7f3a"));
        assert!(!shown.contains("SENTINEL-AUTHOR-2b9d"));
        assert!(shown.contains("general-000"));
        assert!(shown.contains("general"));
        assert!(shown.contains("send: Sent"), "{shown}");
        let failed = Message {
            send: SendState::Failed,
            ..message
        };
        let shown = format!("{failed:?}");
        assert!(shown.contains("send: Failed"), "{shown}");
        assert!(!shown.contains("SENTINEL"), "{shown}");
    }

    #[test]
    fn send_state_predicates() {
        let all = [
            (SendState::Sent, false, false),
            (SendState::Queued { reconcile: false }, true, true),
            (SendState::Queued { reconcile: true }, true, true),
            (SendState::Sending, true, true),
            (SendState::Failed, false, true),
            (SendState::Unconfirmed, false, true),
        ];
        for (state, pending, unsent) in all {
            assert_eq!(state.is_pending(), pending, "{state:?}");
            assert_eq!(state.is_unsent(), unsent, "{state:?}");
        }
        assert_eq!(SendState::default(), SendState::Sent);
    }
}
