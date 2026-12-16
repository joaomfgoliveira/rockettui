//! Pure mapping from the wire types to the domain types of `data`. No IO, no clock.
//!
//! `subscriptions.get` says which rooms the user joined and how they show; `rooms.get` adds what
//! the subscription lacks (`encrypted`, `lm`, `teamMain`). The two are joined on the room id.

use crate::api::wire::{ApiDate, WireMsg, WirePrefs, WireRoom, WireSub};
use crate::api::{HistoryPage, SearchHits, THREAD_ROW_TEXT_CHARS, ThreadRow};
use crate::data::{
    AppBlock, Attachment, AttachmentKind, BlockAction, CustomEmoji, Folder, FolderId, LinkPreview,
    MenuOption, Message, MessageKind, NotifyLevel, NotifyPrefs, Press, Quote, Reaction, Refs, Room,
    RoomId, RoomInfo, RoomKind, SendState, ThreadUnread, Unread,
};
use std::collections::{HashMap, HashSet};

/// The kind of a joined room, `None` for kinds the sidebar does not show (livechat and anything
/// unknown). Direct messages first, then discussions, teams, channels and private groups.
fn kind_of(sub: &WireSub, room: &WireRoom) -> Option<RoomKind> {
    if sub.t == "d" {
        return Some(RoomKind::DirectMessage);
    }
    if sub.prid.is_some() || room.prid.is_some() {
        return Some(RoomKind::Discussion);
    }
    if room.team_main == Some(true) {
        return Some(RoomKind::Team);
    }
    match sub.t.as_str() {
        "c" => Some(RoomKind::Channel),
        "p" => Some(RoomKind::PrivateGroup),
        _ => None,
    }
}

/// The display name: a direct message uses the other user's username (`name`, never the full
/// name); everything else prefers `fname`. Falls back to the room id so a row is never blank.
fn display_name(sub: &WireSub, kind: RoomKind) -> String {
    let (first, second) = if kind == RoomKind::DirectMessage {
        (&sub.name, &sub.fname)
    } else {
        (&sub.fname, &sub.name)
    };
    first
        .as_deref()
        .filter(|s| !s.is_empty())
        .or(second.as_deref().filter(|s| !s.is_empty()))
        .unwrap_or(&sub.rid)
        .to_string()
}

/// True when a subscription is listed in the sidebar at all: joined and shown (`open`), not an
/// invitation or ban (`status`), not livechat.
fn is_listed(sub: &WireSub) -> bool {
    sub.open && sub.status.is_none() && sub.t != "l"
}

/// The room info texts of a `rooms.get` record: a missing field is an empty string.
pub fn info_of(record: &WireRoom) -> RoomInfo {
    let text = |field: &Option<String>| field.as_deref().unwrap_or("").trim().to_string();
    RoomInfo {
        topic: text(&record.topic),
        description: text(&record.description),
        announcement: text(&record.announcement),
    }
}

/// The server's notification preferences of a subscription. A level this client does not know is
/// read as `all`.
fn notify_of(sub: &WireSub) -> NotifyPrefs {
    NotifyPrefs {
        muted: sub.disable_notifications,
        level: match sub.desktop_notifications.as_deref() {
            Some("mentions") => NotifyLevel::Mentions,
            Some("nothing") => NotifyLevel::Nothing,
            _ => NotifyLevel::All,
        },
    }
}

/// The joined, open rooms, newest activity first, then name, then room id so ties are stable
/// across reloads. A subscription without a `rooms.get` record is skipped: its encrypted flag is
/// unknown, so it must not be listed (it could later request history).
pub fn rooms(subs: &[WireSub], records: &[WireRoom]) -> Vec<Room> {
    let by_id: HashMap<&str, &WireRoom> = records.iter().map(|r| (r.id.as_str(), r)).collect();
    let mut seen: HashSet<&str> = HashSet::new();
    let mut out: Vec<Room> = Vec::new();
    for sub in subs.iter().filter(|s| is_listed(s)) {
        let Some(record) = by_id.get(sub.rid.as_str()) else {
            continue;
        };
        let Some(kind) = kind_of(sub, record) else {
            continue;
        };
        if !seen.insert(sub.rid.as_str()) {
            continue;
        }
        let last_activity = record
            .lm
            .as_ref()
            .and_then(|d| d.secs())
            .or_else(|| sub.ts.as_ref().and_then(|d| d.secs()))
            .unwrap_or(0);
        out.push(Room {
            id: RoomId(sub.rid.clone()),
            name: display_name(sub, kind),
            kind,
            encrypted: record.encrypted.unwrap_or(false),
            private: sub.t == "p",
            unread: Unread {
                flagged: sub.alert,
                count: sub.unread,
                mentions: sub.user_mentions.saturating_add(sub.group_mentions),
            },
            last_seen: sub.ls.as_ref().and_then(|d| d.secs()),
            last_activity,
            threads: ThreadUnread {
                unread: sub.tunread.iter().cloned().collect(),
                user: sub.tunread_user.iter().cloned().collect(),
                group: sub.tunread_group.iter().cloned().collect(),
            },
            info: info_of(record),
            notify: notify_of(sub),
        });
    }
    out.sort_by(|a, b| {
        b.last_activity
            .cmp(&a.last_activity)
            .then_with(|| a.name.cmp(&b.name))
            .then_with(|| a.id.cmp(&b.id))
    });
    out
}

/// The sidebar folders (D-10, flagged assumption A6): a `Favorites` folder first, then the user's
/// custom categories in the order the server lists them.
///
/// `Favorites` holds the favorited rooms that have no category; it is shown only when it has a
/// room. Each custom category (`default` is false) holds the rooms whose subscription names it.
/// Assignment is exclusive per room, so no room is in two folders. A room is listed only if it is
/// in `rooms` (the mapped, non-skipped list), in that list's order, and a folder with no listed
/// rooms is omitted. Turning this into the literal D-10 reading ("categories, otherwise
/// Favorites") means dropping `Favorites` when any custom category has a room.
pub fn folders(subs: &[WireSub], rooms: &[Room], prefs: Option<&WirePrefs>) -> Vec<Folder> {
    let mut sub_of: HashMap<&str, &WireSub> = HashMap::new();
    for sub in subs {
        sub_of.entry(sub.rid.as_str()).or_insert(sub);
    }
    let has_category = |sub: &WireSub| sub.category.as_deref().is_some_and(|c| !c.is_empty());
    let room_ids = |wanted: &dyn Fn(&WireSub) -> bool| -> Vec<RoomId> {
        rooms
            .iter()
            .filter(|room| {
                sub_of
                    .get(room.id.0.as_str())
                    .is_some_and(|sub| wanted(sub))
            })
            .map(|room| room.id.clone())
            .collect()
    };

    let mut out = Vec::new();
    let favorites = room_ids(&|sub| sub.f && !has_category(sub));
    if !favorites.is_empty() {
        out.push(Folder {
            id: FolderId("favorites".to_string()),
            name: "Favorites".to_string(),
            room_ids: favorites,
        });
    }
    let categories = prefs.map_or(&[][..], |p| p.sidebar_categories.as_slice());
    for category in categories.iter().filter(|c| !c.default) {
        let members = room_ids(&|sub| sub.category.as_deref() == Some(category.id.as_str()));
        if members.is_empty() {
            continue;
        }
        out.push(Folder {
            id: FolderId(category.id.clone()),
            name: category.name.clone(),
            room_ids: members,
        });
    }
    out
}

/// `text` on one line (whitespace runs, line breaks included, become one space), or `None` when
/// nothing but whitespace is left.
fn one_line(text: &str) -> Option<String> {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    (!flat.is_empty()).then_some(flat)
}

/// The one-liner for a room setting (`topic`, `announcement`, `description`) set to `value`, or
/// cleared when `value` is blank.
fn setting_change(setting: &str, value: &str) -> String {
    match one_line(value) {
        Some(value) => format!("* changed the {setting} to: {value}"),
        None => format!("* cleared the {setting}"),
    }
}

/// The text shown for an end-to-end encrypted message found in a room's history (D-12, D-15).
/// The ciphertext is never copied into a body.
pub(crate) const ENCRYPTED_TEXT: &str = "[encrypted message]";

/// Kind and body of one wire message (D-15).
///
/// - `t` is `e2e`, or a `content` object is present without a system type: an end-to-end
///   leftover, `Normal` with the fixed text, `msg` and `content` ignored;
/// - any other `t` is a system message, drawn as a one-liner by type (`au` and `ru` append the
///   target user the server puts in `msg`);
/// - otherwise the text, followed by ` [attachment: <name> (<size>)]` for the file, each listed
///   file and each attachment title, every name once, the size when the server reports it. The
///   thumbnail the server makes of an image (`thumb-<name>`) is not listed.
fn kind_and_body(msg: &WireMsg) -> (MessageKind, String) {
    // `rm`: the server keeps a deleted message as this type when it shows deleted status. It is a
    // tombstone, not a system message; its text is already gone.
    if msg.t.as_deref() == Some("rm") {
        return (MessageKind::Deleted, String::new());
    }
    let system_type = msg.t.as_deref().filter(|t| *t != "e2e");
    if msg.t.as_deref() == Some("e2e") || (system_type.is_none() && msg.content.is_some()) {
        return (MessageKind::Normal, ENCRYPTED_TEXT.to_string());
    }
    if let Some(t) = system_type {
        let target = msg.msg.trim();
        let text = match t {
            "uj" => "* joined the room".to_string(),
            "ul" => "* left the room".to_string(),
            "au" => format!("* added {target}").trim_end().to_string(),
            "ru" => format!("* removed {target}").trim_end().to_string(),
            "r" => match one_line(&msg.msg) {
                Some(name) => format!("* renamed the room to {name}"),
                None => "* renamed the room".to_string(),
            },
            "room_changed_topic" => setting_change("topic", &msg.msg),
            "room_changed_announcement" => setting_change("announcement", &msg.msg),
            "room_changed_description" => setting_change("description", &msg.msg),
            "room_changed_privacy" => match one_line(&msg.msg) {
                Some(privacy) => format!("* changed the room to {privacy}"),
                None => "* changed the room privacy".to_string(),
            },
            "room_changed_avatar" => "* changed the room avatar".to_string(),
            "discussion-created" => match one_line(&msg.msg) {
                Some(name) => format!("* started a discussion: {name}"),
                None => "* started a discussion".to_string(),
            },
            _ => "* system message".to_string(),
        };
        return (MessageKind::System, text);
    }
    let mut body = msg.msg.clone();
    for attachment in attachments(msg) {
        if !body.is_empty() {
            body.push(' ');
        }
        match attachment.size {
            Some(size) => body.push_str(&format!(
                "[attachment: {} ({})]",
                attachment.name,
                human_size(size)
            )),
            None => body.push_str(&format!("[attachment: {}]", attachment.name)),
        }
    }
    (MessageKind::Normal, body)
}

/// The author of a message the server gave no username for. Not a user: it has no presence.
pub const UNKNOWN_AUTHOR: &str = "unknown";

/// One wire message as a domain `Message` of `room`: the author is `u.username` or `unknown`, `ts`
/// is whole seconds or 0 for an unparsable date, and the body follows `kind_and_body`. The one
/// per-message mapper: history uses it for every message and `chat.sendMessage` for its answer.
pub fn message(room: &RoomId, msg: WireMsg) -> Message {
    let (kind, body) = kind_and_body(&msg);
    let quote = if kind == MessageKind::Normal && msg.t.is_none() {
        quote_of(&msg)
    } else {
        None
    };
    let body = match &quote {
        Some(q) => strip_quote_link(&body, &q.link).to_string(),
        None => body,
    };
    let edited = msg.edited_at.is_some() && kind != MessageKind::Deleted;
    let plain_text = is_plain_text(&msg, kind);
    let attachments = if kind == MessageKind::Normal && msg.t.is_none() {
        attachments(&msg)
    } else {
        Vec::new()
    };
    let reactions = reactions(&msg, kind);
    let (tmid, tshow, tcount, tlm) = (
        msg.tmid.filter(|t| !t.is_empty()),
        msg.tshow,
        msg.tcount.unwrap_or(0),
        msg.tlm.as_ref().and_then(ApiDate::secs),
    );
    let followers = match msg.replies {
        Some(serde_json::Value::Array(ids)) => Some(
            ids.into_iter()
                .filter_map(|id| id.as_str().map(str::to_string))
                .collect(),
        ),
        _ => None,
    };
    let refs = refs(msg.mentions.as_ref(), msg.channels.as_ref());
    let previews = if kind == MessageKind::Normal && msg.t.is_none() {
        previews(msg.urls.as_ref())
    } else {
        Vec::new()
    };
    let blocks = if kind == MessageKind::Normal && msg.t.is_none() {
        app_blocks(msg.blocks.as_ref())
    } else {
        Vec::new()
    };
    Message {
        id: msg.id,
        room_id: room.clone(),
        author: msg.u.username.unwrap_or_else(|| UNKNOWN_AUTHOR.to_string()),
        ts: msg.ts.secs().unwrap_or(0),
        body,
        kind,
        send: SendState::Sent,
        edited,
        plain_text,
        reactions,
        tmid,
        tshow,
        tcount,
        tlm,
        followers,
        refs,
        attachments,
        quote,
        previews,
        blocks,
    }
}

/// Most block parts kept for one message; the pane draws fewer and says how many it left out.
const MAX_APP_BLOCKS: usize = 60;
/// Longest text kept for one block part, in characters.
const MAX_BLOCK_TEXT: usize = 500;

/// The text of a UI Kit text object (`plain_text` or `mrkdwn`, spelled `mrkdown` in some docs):
/// anything with a string `text`, trimmed and cut, `None` when empty.
fn block_text(object: Option<&serde_json::Value>) -> Option<String> {
    let s = object?.get("text")?.as_str()?.trim();
    (!s.is_empty()).then(|| s.chars().take(MAX_BLOCK_TEXT).collect())
}

/// True for an id made only of letters, digits, `-` and `_`: what an app id must be to be put in a
/// request path.
pub fn is_plain_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// The text field `key` of `a`, else of `b`, when it is a non-empty string.
fn first_id(key: &str, a: &serde_json::Value, b: &serde_json::Value) -> Option<String> {
    [a, b]
        .into_iter()
        .find_map(|v| v.get(key)?.as_str().filter(|s| !s.is_empty()))
        .map(str::to_string)
}

/// The options of an `overflow` menu that can be chosen: ids as for a button (`actionId` from the
/// menu, `appId` and `blockId` from the menu else the block) and the option's string `value`. A
/// menu with a `confirm` dialog gives none, and an option with a `url`, no text or no string value
/// is skipped.
fn menu_options(menu: &serde_json::Value, block: &serde_json::Value) -> Vec<MenuOption> {
    let ids = (menu.get("confirm").is_none())
        .then(|| {
            Some((
                first_id("appId", menu, block).filter(|a| is_plain_id(a))?,
                first_id("blockId", menu, block)?,
                first_id("actionId", menu, block)?,
            ))
        })
        .flatten();
    let (Some((app_id, block_id, action_id)), Some(serde_json::Value::Array(options))) =
        (ids, menu.get("options"))
    else {
        return Vec::new();
    };
    options
        .iter()
        .filter_map(|option| {
            if option.get("url").is_some_and(|u| !u.is_null()) {
                return None;
            }
            let value = option.get("value")?.as_str()?;
            Some(MenuOption {
                text: block_text(option.get("text"))?,
                press: Press {
                    app_id: app_id.clone(),
                    block_id: block_id.clone(),
                    action_id: action_id.clone(),
                    value: serde_json::Value::String(value.to_string()),
                },
            })
        })
        .take(MAX_MENU_OPTIONS)
        .collect()
}

/// Most options kept for one menu.
const MAX_MENU_OPTIONS: usize = 20;

/// A button as a label and, when it can be pressed, its ids: `appId` and `blockId` from the element
/// else from its `block`, `actionId` from the element, `value` as the element has it. A button with
/// a `confirm` dialog, a missing id or an `appId` that is not a plain id has a label only. An
/// overflow menu gives a fixed mark and no press. Any other accessory gives nothing.
fn block_action(
    accessory: Option<&serde_json::Value>,
    block: &serde_json::Value,
) -> Option<BlockAction> {
    let accessory = accessory?;
    match accessory.get("type")?.as_str()? {
        "button" => {
            let label = block_text(accessory.get("text"))?;
            let press = (accessory.get("confirm").is_none())
                .then(|| {
                    let app_id = first_id("appId", accessory, block).filter(|a| is_plain_id(a))?;
                    Some(Press {
                        app_id,
                        block_id: first_id("blockId", accessory, block)?,
                        action_id: first_id("actionId", accessory, block)?,
                        value: accessory
                            .get("value")
                            .cloned()
                            .unwrap_or(serde_json::Value::Null),
                    })
                })
                .flatten();
            Some(BlockAction {
                label,
                press,
                menu: Vec::new(),
            })
        }
        "overflow" => Some(BlockAction {
            label: "...".to_string(),
            press: None,
            menu: menu_options(accessory, block),
        }),
        _ => None,
    }
}

/// The blocks of one wire message flattened for drawing. `section` gives its text (then each field)
/// with the label of its button or menu on the first line; `context` gives the text of each of its
/// text elements, dim; `divider` gives a rule. Every other block, and any entry that does not fit,
/// is skipped. No URL is requested.
fn app_blocks(blocks: Option<&serde_json::Value>) -> Vec<AppBlock> {
    let Some(serde_json::Value::Array(entries)) = blocks else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries {
        match entry.get("type").and_then(|t| t.as_str()) {
            Some("section") => {
                let mut action = block_action(entry.get("accessory"), entry);
                if let Some(text) = block_text(entry.get("text")) {
                    out.push(AppBlock::Text {
                        text,
                        dim: false,
                        action: action.take(),
                    });
                }
                if let Some(serde_json::Value::Array(fields)) = entry.get("fields") {
                    for field in fields {
                        if let Some(text) = block_text(Some(field)) {
                            out.push(AppBlock::Text {
                                text,
                                dim: false,
                                action: action.take(),
                            });
                        }
                    }
                }
                // A button on a section with no text still shows.
                if let Some(label) = action {
                    out.push(AppBlock::Text {
                        text: String::new(),
                        dim: false,
                        action: Some(label),
                    });
                }
            }
            Some("context") => {
                if let Some(serde_json::Value::Array(elements)) = entry.get("elements") {
                    for element in elements {
                        if let Some(text) = block_text(Some(element)) {
                            out.push(AppBlock::Text {
                                text,
                                dim: true,
                                action: None,
                            });
                        }
                    }
                }
            }
            Some("divider") => out.push(AppBlock::Rule),
            _ => {}
        }
        if out.len() >= MAX_APP_BLOCKS {
            out.truncate(MAX_APP_BLOCKS);
            break;
        }
    }
    out
}

/// Most previews kept for one message: more than the pane draws, so it can say how many it left out.
const MAX_PREVIEWS: usize = 10;
/// Longest title and description kept, in characters; the rest is dropped here so a huge page text
/// is never held.
const MAX_PREVIEW_TITLE: usize = 200;
const MAX_PREVIEW_DESCRIPTION: usize = 500;

/// The link previews of one wire message: the `urls` entries that have a `url` and a title or a
/// description in their `meta`, in the server's order. The title is the first of `ogTitle`,
/// `twitterTitle`, `oembedTitle` (what a site such as YouTube gives) and `pageTitle`; the
/// description is the first of `ogDescription`, `twitterDescription` and `description`. Images,
/// headers and anything that is not a string are ignored, and an entry that does not fit is
/// skipped. No URL is requested.
fn previews(urls: Option<&serde_json::Value>) -> Vec<LinkPreview> {
    let Some(serde_json::Value::Array(entries)) = urls else {
        return Vec::new();
    };
    let text = |meta: &serde_json::Value, key: &str, max: usize| -> Option<String> {
        let s = meta.get(key)?.as_str()?.trim();
        (!s.is_empty()).then(|| s.chars().take(max).collect())
    };
    entries
        .iter()
        .filter_map(|entry| {
            let url = entry.get("url")?.as_str()?.trim();
            let meta = entry.get("meta")?;
            let first = |keys: &[&str], max: usize| keys.iter().find_map(|k| text(meta, k, max));
            let title = first(
                &["ogTitle", "twitterTitle", "oembedTitle", "pageTitle"],
                MAX_PREVIEW_TITLE,
            );
            let description = first(
                &["ogDescription", "twitterDescription", "description"],
                MAX_PREVIEW_DESCRIPTION,
            );
            if url.is_empty() || (title.is_none() && description.is_none()) {
                return None;
            }
            Some(LinkPreview {
                url: url.to_string(),
                title,
                description,
            })
        })
        .take(MAX_PREVIEWS)
        .collect()
}

/// The quote of one wire message: its first attachment that has a link, an author and a text, all
/// three non-empty. A message whose attachment lacks one of them has no quote and is drawn as
/// before.
fn quote_of(msg: &WireMsg) -> Option<Box<Quote>> {
    let non_empty = |v: &Option<String>| v.clone().filter(|s| !s.trim().is_empty());
    msg.attachments.iter().find_map(|a| {
        Some(Box::new(Quote {
            link: non_empty(&a.message_link)?,
            author: non_empty(&a.author_name)?,
            text: non_empty(&a.text)?,
        }))
    })
}

/// The id a message permalink points at: the value of its `msg` query parameter.
fn link_msg_id(link: &str) -> Option<&str> {
    let query = link.split_once('?')?.1;
    query
        .split('&')
        .find_map(|pair| pair.strip_prefix("msg="))
        .filter(|id| !id.is_empty())
}

/// True when two permalinks are the same link: equal, or pointing at the same message.
pub(crate) fn same_quote_link(a: &str, b: &str) -> bool {
    a == b || matches!((link_msg_id(a), link_msg_id(b)), (Some(x), Some(y)) if x == y)
}

/// `body` without the link the server keeps at the start of a quoting message (`[ ](link)`), and
/// the one space after it. Only that link is taken off, and only when it is the quote's own; any
/// other text or link stays.
pub(crate) fn strip_quote_link<'a>(body: &'a str, quote_link: &str) -> &'a str {
    let Some(rest) = body.strip_prefix("[ ](") else {
        return body;
    };
    let Some((link, after)) = rest.split_once(')') else {
        return body;
    };
    if !same_quote_link(link, quote_link) {
        return body;
    }
    // Other clients put a space or a line break between the link and the text.
    after.trim_start_matches([' ', '\r', '\n'])
}

/// The only prefix of a path the client may fetch: files the server itself stores.
pub(crate) const FILE_UPLOAD_PREFIX: &str = "/file-upload/";

/// True for a server path the client may request: under `/file-upload/`, with no query, fragment,
/// parent segment (written out or percent-encoded), backslash, encoded slash or control character. Anything else (an absolute address, a link
/// preview of another site) is never requested.
pub(crate) fn fetchable_path(path: &str) -> bool {
    path.starts_with(FILE_UPLOAD_PREFIX)
        && path.len() > FILE_UPLOAD_PREFIX.len()
        && !path.chars().any(|c| c.is_control() || "?#\\".contains(c))
        && !path.split('/').any(|seg| {
            let seg = seg.to_ascii_lowercase().replace("%2e", ".");
            seg == ".." || seg == "."
        })
        && !["%2f", "%5c", "%00"]
            .iter()
            .any(|enc| path.to_ascii_lowercase().contains(enc))
}

fn attachment_kind(mime: Option<&str>) -> AttachmentKind {
    match mime.map(|m| m.split('/').next().unwrap_or("")) {
        Some("image") => AttachmentKind::Image,
        Some("video") => AttachmentKind::Video,
        Some("audio") => AttachmentKind::Audio,
        _ => AttachmentKind::Other,
    }
}

/// A size in bytes as a short label: `812 B`, `34.5 KB`, `2.1 MB`, `1.3 GB`.
pub(crate) fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit + 1 < UNITS.len() {
        value /= 1024.0;
        unit += 1;
    }
    format!("{value:.1} {}", UNITS[unit])
}

/// The attachments of one wire message, in the order the server lists them: the file, each listed
/// file, then each attachment. Every name is kept once, the way the caption lists it; an
/// attachment that repeats the name of a file adds its path, type, size and dimensions to it.
fn attachments(msg: &WireMsg) -> Vec<Attachment> {
    let mut out: Vec<Attachment> = Vec::new();
    // The server stores a thumbnail of an image as a file of its own, `thumb-<name>`, next to the
    // original. It is the same picture, so it is not listed when the original is.
    let names: Vec<&str> = msg
        .file
        .iter()
        .chain(&msg.files)
        .filter_map(|f| f.name.as_deref())
        .chain(msg.attachments.iter().filter_map(|a| a.title.as_deref()))
        .collect();
    let is_thumb = |name: &str| {
        name.strip_prefix("thumb-")
            .is_some_and(|original| !original.is_empty() && names.contains(&original))
    };
    for f in msg.file.iter().chain(&msg.files) {
        let Some(name) = f.name.as_deref().filter(|n| !n.is_empty() && !is_thumb(n)) else {
            continue;
        };
        if out.iter().any(|a| a.name == name) {
            continue;
        }
        out.push(Attachment {
            kind: attachment_kind(f.mime.as_deref()),
            name: name.to_string(),
            path: None,
            full_path: None,
            mime: f.mime.clone(),
            size: f.size,
            dims: None,
        });
    }
    for a in msg.attachments.iter().filter(|a| a.message_link.is_none()) {
        let name = a.title.as_deref().unwrap_or("");
        // The file the attachment serves: an image, else a video, else an audio file, each with
        // its own media type and size.
        let (url, media_type, media_size) = if a.image_url.is_some() || a.image_type.is_some() {
            (
                a.image_url.as_deref(),
                a.image_type.as_deref(),
                a.image_size,
            )
        } else if a.video_url.is_some() || a.video_type.is_some() {
            (
                a.video_url.as_deref(),
                a.video_type.as_deref(),
                a.video_size,
            )
        } else if a.audio_url.is_some() || a.audio_type.is_some() {
            (
                a.audio_url.as_deref(),
                a.audio_type.as_deref(),
                a.audio_size,
            )
        } else {
            (None, None, None)
        };
        let path = url.filter(|p| fetchable_path(p));
        // The original, when `image_url` is a thumbnail of it.
        let full = a
            .title_link
            .as_deref()
            .filter(|p| fetchable_path(p) && Some(*p) != path);
        let dims = a
            .image_dimensions
            .as_ref()
            .and_then(|d| Some((d.width.filter(|w| *w > 0)?, d.height.filter(|h| *h > 0)?)));
        let default_type = if a.image_url.is_some() || a.image_type.is_some() {
            Some("image/")
        } else if a.video_url.is_some() || a.video_type.is_some() {
            Some("video/")
        } else if a.audio_url.is_some() || a.audio_type.is_some() {
            Some("audio/")
        } else {
            None
        };
        let kind = attachment_kind(media_type.or(default_type));
        if name.is_empty() || is_thumb(name) {
            continue;
        }
        if let Some(existing) = out.iter_mut().find(|e| e.name == name) {
            if existing.kind == AttachmentKind::Other {
                existing.kind = kind;
            }
            existing.path = existing.path.take().or(path.map(str::to_string));
            existing.full_path = existing.full_path.take().or(full.map(str::to_string));
            existing.mime = existing.mime.take().or(media_type.map(str::to_string));
            existing.size = existing.size.or(media_size);
            existing.dims = existing.dims.or(dims);
            continue;
        }
        out.push(Attachment {
            kind,
            name: name.to_string(),
            path: path.map(str::to_string),
            full_path: full.map(str::to_string),
            mime: media_type.map(str::to_string),
            size: media_size,
            dims,
        });
    }
    out
}

/// The names in a `mentions` (`username`) or `channels` (`name`) list: entries that are not
/// objects or have no usable string for `key` are skipped.
fn ref_names(list: &serde_json::Value, key: &str) -> Vec<String> {
    let serde_json::Value::Array(items) = list else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| item.get(key)?.as_str())
        .filter(|name| !name.is_empty())
        .map(str::to_string)
        .collect()
}

/// The references of a message. `None` when neither list is an array (absent, `null` or any other
/// shape): the text is then matched by shape alone.
fn refs(
    mentions: Option<&serde_json::Value>,
    channels: Option<&serde_json::Value>,
) -> Option<Refs> {
    let is_list = |v: Option<&serde_json::Value>| v.is_some_and(serde_json::Value::is_array);
    if !is_list(mentions) && !is_list(channels) {
        return None;
    }
    Some(Refs {
        mentions: mentions
            .map(|v| ref_names(v, "username"))
            .unwrap_or_default(),
        channels: channels.map(|v| ref_names(v, "name")).unwrap_or_default(),
    })
}

/// The custom emojis of an `emoji-custom.list` answer, in server order. An entry without a usable
/// name (absent, not a string, empty or with a colon) is skipped, and so is anything in `aliases`
/// that is not a usable name; an entry with a bad `aliases` simply has none.
/// The members of one page: an entry with no username is skipped. The real name is kept only when
/// it is a non-empty string.
pub fn members(resp: &crate::api::wire::MembersResp) -> Vec<crate::data::Member> {
    resp.members
        .iter()
        .filter_map(|entry| {
            let username = entry.get("username")?.as_str().filter(|u| !u.is_empty())?;
            let name = entry
                .get("name")
                .and_then(|n| n.as_str())
                .filter(|n| !n.is_empty())
                .map(str::to_string);
            Some(crate::data::Member {
                username: username.to_string(),
                name,
            })
        })
        .collect()
}

/// Every user a `users.presence` answer lists, with the status the client reads from the word:
/// `None` for a word it does not know, which stays unknown and is never taken for offline. The
/// flag says the answer is the full list of present users, so a user it does not name is offline.
pub fn presence(
    resp: crate::api::wire::PresenceResp,
) -> (Vec<(String, Option<crate::data::Status>)>, bool) {
    use crate::data::Status;
    let users = resp
        .users
        .iter()
        .filter_map(|user| {
            let name = user.username.as_deref().filter(|n| !n.is_empty())?;
            Some((
                name.to_string(),
                user.status.as_deref().and_then(Status::parse),
            ))
        })
        .collect();
    (users, resp.full == Some(true))
}

pub fn custom_emojis(resp: crate::api::wire::CustomEmojiResp) -> Vec<CustomEmoji> {
    let usable = |text: &str| !text.is_empty() && !text.contains(':');
    resp.emojis
        .update
        .iter()
        .filter_map(|entry| {
            let name = entry.get("name")?.as_str().filter(|n| usable(n))?;
            let aliases = entry
                .get("aliases")
                .and_then(|a| a.as_array())
                .map(|list| {
                    list.iter()
                        .filter_map(|a| a.as_str().filter(|a| usable(a)))
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default();
            let text = |key: &str| {
                entry
                    .get(key)
                    .and_then(|v| v.as_str())
                    .map(str::to_string)
                    .unwrap_or_default()
            };
            Some(CustomEmoji {
                name: name.to_string(),
                aliases,
                ext: text("extension"),
                etag: text("etag"),
            })
        })
        .collect()
}

/// The reactions of `msg` in server order, with the colons of the shortcode removed. An entry
/// whose name is empty without them is dropped. A deleted-message tombstone has none: it is one
/// dim line that shows nothing of the message.
fn reactions(msg: &WireMsg, kind: MessageKind) -> Vec<Reaction> {
    if kind == MessageKind::Deleted {
        return Vec::new();
    }
    msg.reactions
        .0
        .iter()
        .filter_map(|r| {
            let name = r.name.trim_matches(':');
            (!name.is_empty()).then(|| Reaction {
                name: name.to_string(),
                users: r.usernames.clone(),
            })
        })
        .collect()
}

/// True when the displayed body of `msg` is exactly the text the server stores (the
/// `Message.plain_text` property): an ordinary message with no file, no `files` entry and no
/// attachment, and not an end-to-end leftover. A system message, a tombstone, an encrypted message
/// and any message that gets ` [attachment: ..]` text appended are not plain.
fn is_plain_text(msg: &WireMsg, kind: MessageKind) -> bool {
    kind == MessageKind::Normal
        && msg.t.is_none()
        && msg.content.is_none()
        && msg.file.is_none()
        && msg.files.is_empty()
        && msg.attachments.iter().all(|a| a.message_link.is_some())
}

/// One page of history (the server sends it newest first) as oldest-first messages.
///
/// The order is the server timestamp in milliseconds, then the id, so two messages in the same
/// second keep their order even though `Message.ts` holds whole seconds. A message with an
/// unparsable timestamp gets `ts` 0 and sorts first; it is never dropped. `oldest_ts` is the raw
/// server timestamp string of the message with the smallest milliseconds, kept verbatim for the
/// `latest` query of the next page (Pitfall 7); it is `None` for an empty page.
pub fn history(room: &RoomId, msgs: Vec<WireMsg>) -> HistoryPage {
    let mut keyed: Vec<(i64, Message)> = Vec::with_capacity(msgs.len());
    let mut oldest: Option<(i64, String)> = None;
    for msg in msgs {
        let millis = msg.ts.millis();
        if let (Some(ms), Some(raw)) = (millis, msg.ts.raw_iso())
            && oldest.as_ref().is_none_or(|(best, _)| ms < *best)
        {
            oldest = Some((ms, raw));
        }
        keyed.push((millis.unwrap_or(0), message(room, msg)));
    }
    keyed.sort_by(|(a_ms, a), (b_ms, b)| a_ms.cmp(b_ms).then_with(|| a.id.cmp(&b.id)));
    HistoryPage {
        messages: keyed.into_iter().map(|(_, m)| m).collect(),
        oldest_ts: oldest.map(|(_, raw)| raw),
    }
}

/// Like `history`, but each message keeps the raw server timestamp string beside it (`None` when
/// it could not be read), oldest first. A forward page needs the raw timestamp of the newest
/// message it holds, to ask for the page after it.
pub fn history_with_raw(room: &RoomId, msgs: Vec<WireMsg>) -> Vec<(Message, Option<String>)> {
    let mut keyed: Vec<(i64, Message, Option<String>)> = msgs
        .into_iter()
        .map(|msg| {
            let raw = msg.ts.raw_iso();
            (msg.ts.millis().unwrap_or(0), message(room, msg), raw)
        })
        .collect();
    keyed.sort_by(|(a_ms, a, _), (b_ms, b, _)| a_ms.cmp(b_ms).then_with(|| a.id.cmp(&b.id)));
    keyed.into_iter().map(|(_, m, raw)| (m, raw)).collect()
}

/// A page of `chat.search` results mapped one by one, keeping the server's order (newest first):
/// unlike history, the list is not re-sorted. Each result keeps the raw server timestamp string
/// beside it (verbatim, never recomputed), the `latest` value of its context request.
pub fn search_page(room: &RoomId, msgs: Vec<WireMsg>) -> SearchHits {
    let raw_ts = msgs.iter().map(|m| m.ts.raw_iso()).collect();
    SearchHits {
        messages: msgs.into_iter().map(|msg| message(room, msg)).collect(),
        raw_ts,
    }
}

/// The rows of a `chat.getThreadsList` answer, in the server's order. A row keeps the author, the
/// first line of the text cut to `THREAD_ROW_TEXT_CHARS` characters, `tcount`, `tlm` in whole
/// seconds and the follower ids from `replies` (the user follows a thread when their id is there).
pub fn thread_rows(threads: Vec<WireMsg>) -> Vec<ThreadRow> {
    threads
        .into_iter()
        .map(|msg| {
            let followers = match msg.replies {
                Some(serde_json::Value::Array(ids)) => ids
                    .into_iter()
                    .filter_map(|id| id.as_str().map(str::to_string))
                    .collect(),
                _ => Vec::new(),
            };
            ThreadRow {
                id: msg.id,
                author: msg.u.username.unwrap_or_else(|| UNKNOWN_AUTHOR.to_string()),
                first_line: msg
                    .msg
                    .lines()
                    .next()
                    .unwrap_or("")
                    .chars()
                    .take(THREAD_ROW_TEXT_CHARS)
                    .collect(),
                replies: msg.tcount.unwrap_or(0),
                last_reply: msg.tlm.as_ref().and_then(ApiDate::secs),
                followers,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::wire::{HistoryResp, PreferencesResp, RoomsResp, SubscriptionsResp};

    const SUBS: &str = include_str!("fixtures/subscriptions.json");
    const ROOMS: &str = include_str!("fixtures/rooms.json");
    const PREFS: &str = include_str!("fixtures/preferences.json");
    const KINDS: &str = include_str!("fixtures/history_kinds.json");

    fn fixture_subs() -> Vec<WireSub> {
        serde_json::from_str::<SubscriptionsResp>(SUBS)
            .expect("subscriptions fixture")
            .update
    }

    fn fixture_rooms() -> Vec<WireRoom> {
        serde_json::from_str::<RoomsResp>(ROOMS)
            .expect("rooms fixture")
            .update
    }

    fn sub(json: &str) -> WireSub {
        serde_json::from_str(json).expect("sub json")
    }

    fn record(json: &str) -> WireRoom {
        serde_json::from_str(json).expect("room json")
    }

    #[test]
    fn notify_of_reads_mute_and_level() {
        let base = r#""rid":"r","t":"c","name":"n""#;
        let none = notify_of(&sub(&format!("{{{base}}}")));
        assert_eq!(none, NotifyPrefs::default());
        assert!(none.allows_ordinary());
        let muted = notify_of(&sub(&format!("{{{base},\"disableNotifications\":true}}")));
        assert!(muted.muted && !muted.allows_ordinary());
        let mentions = notify_of(&sub(&format!(
            "{{{base},\"desktopNotifications\":\"mentions\"}}"
        )));
        assert_eq!(mentions.level, NotifyLevel::Mentions);
        assert!(!mentions.allows_ordinary());
        let nothing = notify_of(&sub(&format!(
            "{{{base},\"desktopNotifications\":\"nothing\"}}"
        )));
        assert_eq!(nothing.level, NotifyLevel::Nothing);
        // A level this client does not know is read as all: louder, never silent.
        let odd = notify_of(&sub(&format!(
            "{{{base},\"desktopNotifications\":\"loud\"}}"
        )));
        assert_eq!(odd.level, NotifyLevel::All);
    }

    #[test]
    fn info_of_reads_all_three_texts() {
        let info = info_of(&record(
            r#"{"_id":"r","topic":" the topic ","description":"the description","announcement":"the news"}"#,
        ));
        assert_eq!(info.topic, "the topic");
        assert_eq!(info.description, "the description");
        assert_eq!(info.announcement, "the news");
        assert!(!info.is_empty());
    }

    #[test]
    fn info_of_missing_and_empty_fields_are_empty() {
        let info = info_of(&record(
            r#"{"_id":"r","topic":"only a topic","announcement":""}"#,
        ));
        assert_eq!(info.topic, "only a topic");
        assert_eq!(info.description, "");
        assert_eq!(info.announcement, "");
        assert!(info_of(&record(r#"{"_id":"r"}"#)).is_empty());
        assert!(info_of(&record(r#"{"_id":"r","topic":"  "}"#)).is_empty());
    }

    #[test]
    fn rooms_carry_their_info() {
        let subs = vec![sub(
            r#"{"_id":"s1","rid":"r1","t":"c","name":"general","open":true}"#,
        )];
        let records = vec![record(r#"{"_id":"r1","t":"c","topic":"hello"}"#)];
        let mapped = rooms(&subs, &records);
        assert_eq!(mapped[0].info.topic, "hello");
    }

    #[test]
    fn room_info_debug_prints_lengths_only() {
        let info = RoomInfo {
            topic: "SENTINEL-TOPIC".to_string(),
            description: "SENTINEL-DESC".to_string(),
            announcement: "SENTINEL-NEWS".to_string(),
        };
        let shown = format!("{info:?}");
        assert!(!shown.contains("SENTINEL"), "{shown}");
        assert!(shown.contains("topic_len"));
    }

    #[test]
    fn rooms_from_fixtures() {
        let mapped = rooms(&fixture_subs(), &fixture_rooms());
        let summary: Vec<(&str, RoomKind, bool, bool)> = mapped
            .iter()
            .map(|r| (r.name.as_str(), r.kind, r.unread.is_unread(), r.encrypted))
            .collect();
        assert_eq!(
            summary,
            [
                ("general", RoomKind::Channel, true, false),
                ("dev-team", RoomKind::PrivateGroup, true, false),
                ("alice", RoomKind::DirectMessage, true, false),
                ("random", RoomKind::Channel, false, false),
                ("platform", RoomKind::Team, false, false),
                ("Design review", RoomKind::Discussion, false, false),
                ("secrets", RoomKind::PrivateGroup, false, true),
            ]
        );
        let ids: Vec<&str> = mapped.iter().map(|r| r.id.0.as_str()).collect();
        for skipped in ["r-dm-carol", "r-livechat", "r-invited", "r-orphan"] {
            assert!(!ids.contains(&skipped), "{skipped} must be skipped");
        }
        assert!(
            mapped
                .windows(2)
                .all(|w| w[0].last_activity >= w[1].last_activity)
        );
        assert_eq!(mapped[0].last_activity, 1_794_823_200);
    }

    #[test]
    fn unread_counts_alert_and_summed_mentions() {
        let mapped = rooms(
            &[
                sub(
                    r#"{"rid":"r-a","t":"c","name":"a","unread":3,"alert":true,"userMentions":1,"groupMentions":2}"#,
                ),
                sub(r#"{"rid":"r-b","t":"c","name":"b","alert":true}"#),
                sub(r#"{"rid":"r-c","t":"c","name":"c"}"#),
            ],
            &[
                record(r#"{"_id":"r-a","lm":"2026-11-16T10:00:00.000Z"}"#),
                record(r#"{"_id":"r-b","lm":"2026-11-16T10:00:00.000Z"}"#),
                record(r#"{"_id":"r-c","lm":"2026-11-16T10:00:00.000Z"}"#),
            ],
        );
        let get = |name: &str| mapped.iter().find(|r| r.name == name).unwrap().unread;
        assert_eq!(
            get("a"),
            Unread {
                flagged: true,
                count: 3,
                mentions: 3
            }
        );
        assert_eq!(get("b"), Unread::flag());
        assert_eq!(get("c"), Unread::default());
    }

    #[test]
    fn thread_unread_present_absent_and_empty() {
        let mapped = rooms(
            &[
                sub(
                    r#"{"rid":"r-a","t":"c","name":"a","tunread":["t1","t2"],"tunreadUser":["t2"],"tunreadGroup":["t1"]}"#,
                ),
                sub(r#"{"rid":"r-b","t":"c","name":"b"}"#),
                sub(
                    r#"{"rid":"r-c","t":"c","name":"c","tunread":[],"tunreadUser":[],"tunreadGroup":[]}"#,
                ),
            ],
            &[
                record(r#"{"_id":"r-a","lm":"2026-11-16T10:00:00.000Z"}"#),
                record(r#"{"_id":"r-b","lm":"2026-11-16T10:00:00.000Z"}"#),
                record(r#"{"_id":"r-c","lm":"2026-11-16T10:00:00.000Z"}"#),
            ],
        );
        let get = |name: &str| {
            mapped
                .iter()
                .find(|r| r.name == name)
                .unwrap()
                .threads
                .clone()
        };
        let present = get("a");
        assert_eq!(present.count(), 2);
        assert!(present.is_unread("t1") && present.is_unread("t2") && !present.is_unread("t3"));
        assert!(present.has_mention());
        assert_eq!(present.user, HashSet::from(["t2".to_string()]));
        assert_eq!(present.group, HashSet::from(["t1".to_string()]));
        assert_eq!(get("b"), ThreadUnread::default());
        assert_eq!(get("c"), ThreadUnread::default());
        assert!(!get("b").has_mention());
    }

    #[test]
    fn thread_unread_from_docker_fixtures() {
        for (json, label) in [
            (
                include_str!("fixtures/docker/thread_unread_subscription.json"),
                "8.9.1",
            ),
            (
                include_str!("fixtures/docker/thread_unread_subscription_9.json"),
                "9.0.0",
            ),
        ] {
            let wire: WireSub = serde_json::from_str(json).expect("captured subscription");
            let record = record(&format!(
                r#"{{"_id":"{}","lm":"2026-11-16T10:00:00.000Z"}}"#,
                wire.rid
            ));
            let tunread: HashSet<String> = wire.tunread.iter().cloned().collect();
            let mapped = rooms(&[wire], &[record]);
            let threads = &mapped[0].threads;
            assert!(!threads.unread.is_empty(), "{label}: tunread is mapped");
            assert_eq!(threads.unread, tunread, "{label}");
            assert!(threads.has_mention(), "{label}: the fixture has mentions");
            // The mention sets are subsets of the unread set.
            assert!(threads.user.is_subset(&threads.unread), "{label}");
            assert!(threads.group.is_subset(&threads.unread), "{label}");
        }
    }

    #[test]
    fn rooms_edges() {
        assert!(rooms(&[], &[]).is_empty());

        // Same name and same lm, different ids: two rows, ordered by id.
        let subs = [
            sub(r#"{"rid":"r-b","t":"c","name":"twin"}"#),
            sub(r#"{"rid":"r-a","t":"c","name":"twin"}"#),
        ];
        let records = [
            record(r#"{"_id":"r-b","lm":"2026-11-16T10:00:00.000Z"}"#),
            record(r#"{"_id":"r-a","lm":"2026-11-16T10:00:00.000Z"}"#),
        ];
        let mapped = rooms(&subs, &records);
        let ids: Vec<&str> = mapped.iter().map(|r| r.id.0.as_str()).collect();
        assert_eq!(ids, ["r-a", "r-b"]);

        // No lm and no usable subscription ts: activity 0.
        let subs = [
            sub(r#"{"rid":"r-1","t":"c","name":"one"}"#),
            sub(r#"{"rid":"r-2","t":"c","name":"two","ts":"garbage"}"#),
        ];
        let records = [
            record(r#"{"_id":"r-1"}"#),
            record(r#"{"_id":"r-2","lm":"also garbage"}"#),
        ];
        let mapped = rooms(&subs, &records);
        assert_eq!(mapped.len(), 2);
        assert!(mapped.iter().all(|r| r.last_activity == 0));

        // One subscription: one row. The subscription ts is the fallback for a missing lm.
        let subs = [sub(
            r#"{"rid":"r-1","t":"p","name":"solo","ts":"2026-11-01T00:00:00.000Z"}"#,
        )];
        let records = [record(r#"{"_id":"r-1"}"#)];
        let mapped = rooms(&subs, &records);
        assert_eq!(mapped.len(), 1);
        assert_eq!(mapped[0].last_activity, 1_793_491_200);
    }

    #[test]
    fn same_name_rooms_stay_separate() {
        let subs = [
            sub(r#"{"rid":"r-1","t":"c","name":"same","fname":"same"}"#),
            sub(r#"{"rid":"r-2","t":"p","name":"same","fname":"same"}"#),
        ];
        let records = [record(r#"{"_id":"r-1"}"#), record(r#"{"_id":"r-2"}"#)];
        assert_eq!(rooms(&subs, &records).len(), 2);
    }

    #[test]
    fn last_message_text_is_ignored() {
        let records = fixture_rooms();
        assert!(ROOMS.contains("SENTINEL-LASTMSG"));
        let mapped = rooms(&fixture_subs(), &records);
        assert!(
            !mapped
                .iter()
                .any(|r| format!("{r:?}").contains("SENTINEL-LASTMSG"))
        );
    }

    fn fixture_prefs() -> WirePrefs {
        serde_json::from_str::<PreferencesResp>(PREFS)
            .expect("preferences fixture")
            .preferences
    }

    fn folder(id: &str, name: &str, rooms: &[&str]) -> Folder {
        Folder {
            id: FolderId(id.to_string()),
            name: name.to_string(),
            room_ids: rooms.iter().map(|r| RoomId((*r).to_string())).collect(),
        }
    }

    #[test]
    fn folders_union() {
        let subs = fixture_subs();
        let mapped = rooms(&subs, &fixture_rooms());
        let prefs = fixture_prefs();
        let made = folders(&subs, &mapped, Some(&prefs));
        assert_eq!(
            made,
            [
                folder("favorites", "Favorites", &["r-random"]),
                folder("cat-work", "Work", &["r-devteam", "r-platform"]),
            ]
        );
        // Each room is listed in at most one folder.
        let mut seen = HashSet::new();
        for room_id in made.iter().flat_map(|f| &f.room_ids) {
            assert!(seen.insert(room_id), "{room_id:?} listed twice");
        }
    }

    #[test]
    fn folders_no_categories() {
        let subs = fixture_subs();
        let mapped = rooms(&subs, &fixture_rooms());
        assert_eq!(
            folders(&subs, &mapped, None),
            [folder("favorites", "Favorites", &["r-random"])]
        );

        // No favorite and no category: no folder at all.
        let plain = [sub(r#"{"rid":"r-1","t":"c","name":"one"}"#)];
        let records = [record(r#"{"_id":"r-1"}"#)];
        let mapped = rooms(&plain, &records);
        assert!(folders(&plain, &mapped, None).is_empty());

        // A favorite whose subscription was skipped (open = false) is not listed.
        let hidden = [
            sub(r#"{"rid":"r-1","t":"c","name":"one","f":true,"open":false}"#),
            sub(r#"{"rid":"r-2","t":"c","name":"two"}"#),
        ];
        let records = [record(r#"{"_id":"r-1"}"#), record(r#"{"_id":"r-2"}"#)];
        let mapped = rooms(&hidden, &records);
        assert!(folders(&hidden, &mapped, None).is_empty());
    }

    const HISTORY: &str = include_str!("fixtures/history.json");

    fn history_msgs() -> Vec<WireMsg> {
        serde_json::from_str::<crate::api::wire::HistoryResp>(HISTORY)
            .expect("history fixture")
            .messages
    }

    #[test]
    fn history_oldest_first() {
        let room = RoomId("r-devteam".to_string());
        let page = history(&room, history_msgs());
        let ids: Vec<&str> = page.messages.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(ids, ["m1", "m2", "m3", "m4"]);
        // Two messages in one second keep their order although ts is whole seconds.
        assert_eq!(page.messages[1].ts, 1_794_823_200);
        assert_eq!(page.messages[2].ts, 1_794_823_200);
        assert_eq!(page.messages[0].author, "alice");
        assert_eq!(page.messages[0].room_id, room);
        assert_eq!(page.messages[3].body, "fourth and newest message");
        assert_eq!(page.oldest_ts.as_deref(), Some("2026-11-16T09:59:00.000Z"));
    }

    #[test]
    fn history_date_forms_and_edges() {
        let room = RoomId("r".to_string());
        let wire = |json: &str| -> Vec<WireMsg> { serde_json::from_str(json).expect("msgs") };

        // An EJSON ts parses to seconds, and its raw form is converted to ISO.
        let ejson =
            wire(r#"[{"_id":"e","msg":"x","ts":{"$date":1794823200123},"u":{"username":"a"}}]"#);
        let page = history(&room, ejson);
        assert_eq!(page.messages[0].ts, 1_794_823_200);
        assert_eq!(page.oldest_ts.as_deref(), Some("2026-11-16T10:00:00.123Z"));

        // An unparsable ts gets 0, sorts first and is still returned.
        let bad = wire(
            r#"[{"_id":"b","msg":"x","ts":"garbage","u":{}},
                {"_id":"g","msg":"y","ts":"2026-11-16T10:00:00.000Z","u":{"username":"a"}}]"#,
        );
        let page = history(&room, bad);
        assert_eq!(page.messages.len(), 2);
        assert_eq!(page.messages[0].id, "b");
        assert_eq!(page.messages[0].ts, 0);
        assert_eq!(page.messages[0].author, "unknown");
        assert_eq!(page.oldest_ts.as_deref(), Some("2026-11-16T10:00:00.000Z"));

        // An empty page has no oldest timestamp.
        let page = history(&room, Vec::new());
        assert!(page.messages.is_empty());
        assert_eq!(page.oldest_ts, None);

        // One message: it is both the newest and the oldest.
        let one =
            wire(r#"[{"_id":"o","msg":"x","ts":"2026-11-16T10:00:00.000Z","u":{"username":"a"}}]"#);
        let page = history(&room, one);
        assert_eq!(page.messages.len(), 1);
        assert_eq!(page.oldest_ts.as_deref(), Some("2026-11-16T10:00:00.000Z"));
    }

    #[test]
    fn rooms_private_flag() {
        let mapped = rooms(&fixture_subs(), &fixture_rooms());
        let private: Vec<(&str, bool)> = mapped
            .iter()
            .map(|r| (r.name.as_str(), r.private))
            .collect();
        assert!(private.contains(&("dev-team", true)));
        assert!(private.contains(&("secrets", true)));
        assert!(private.contains(&("general", false)));
        assert!(private.contains(&("alice", false)));
    }

    fn mapped(json: &str) -> Vec<Message> {
        let resp: HistoryResp = serde_json::from_str(json).expect("history json");
        history(&RoomId("r-general".to_string()), resp.messages).messages
    }

    fn one(json: &str) -> Message {
        let mut all = mapped(&format!("{{\"messages\":[{json}]}}"));
        assert_eq!(all.len(), 1);
        all.remove(0)
    }

    #[test]
    fn history_kinds() {
        let all = mapped(KINDS);
        let get = |id: &str| all.iter().find(|m| m.id == id).expect(id);
        let shape = |id: &str| (get(id).kind, get(id).author.clone(), get(id).body.clone());
        let sys =
            |author: &str, body: &str| (MessageKind::System, author.to_string(), body.to_string());
        let normal =
            |author: &str, body: &str| (MessageKind::Normal, author.to_string(), body.to_string());
        assert_eq!(shape("k-joined"), sys("carol", "* joined the room"));
        assert_eq!(shape("k-added"), sys("alice", "* added bob"));
        assert_eq!(
            shape("k-topic"),
            sys("alice", "* changed the topic to: a brand new topic")
        );
        assert_eq!(shape("k-unknown"), sys("alice", "* system message"));
        assert_eq!(
            shape("k-attach"),
            normal("bob", "see attached [attachment: report.pdf]")
        );
        assert_eq!(
            shape("k-files"),
            normal("alice", "[attachment: a.png] [attachment: b.txt]")
        );
        assert_eq!(shape("k-e2e"), normal("bob", "[encrypted message]"));
        for m in &all {
            assert!(
                !m.body.contains("U0VOVElORUwtQ0lQSEVS"),
                "ciphertext reached a body"
            );
        }
    }

    #[test]
    fn system_texts() {
        let sys = |t: &str, msg: &str| {
            let m = one(&format!(
                "{{\"_id\":\"s\",\"t\":\"{t}\",\"msg\":\"{msg}\",\"ts\":\"2026-11-16T10:00:00.000Z\",\"u\":{{\"username\":\"dave\"}}}}"
            ));
            assert_eq!(m.kind, MessageKind::System, "{t}");
            assert_eq!(m.author, "dave");
            m.body
        };
        assert_eq!(sys("ul", "dave"), "* left the room");
        assert_eq!(sys("ru", "erin"), "* removed erin");
        assert_eq!(sys("r", "new-name"), "* renamed the room to new-name");
        assert_eq!(sys("r", ""), "* renamed the room");
        assert_eq!(sys("au", "erin"), "* added erin");
        assert_eq!(sys("room_changed_topic", "x"), "* changed the topic to: x");
        assert_eq!(sys("room_changed_topic", ""), "* cleared the topic");
        assert_eq!(
            sys("room_changed_announcement", "ship it"),
            "* changed the announcement to: ship it"
        );
        assert_eq!(
            sys("room_changed_announcement", " "),
            "* cleared the announcement"
        );
        assert_eq!(
            sys("room_changed_description", "line one\\n\\nline  two"),
            "* changed the description to: line one line two"
        );
        assert_eq!(
            sys("room_changed_privacy", "Private"),
            "* changed the room to Private"
        );
        assert_eq!(
            sys("room_changed_privacy", ""),
            "* changed the room privacy"
        );
        assert_eq!(sys("room_changed_avatar", ""), "* changed the room avatar");
        assert_eq!(
            sys("discussion-created", "rt-discussion"),
            "* started a discussion: rt-discussion"
        );
        assert_eq!(sys("discussion-created", ""), "* started a discussion");
        assert_eq!(sys("something-new", "x"), "* system message");
    }

    #[test]
    fn content_object_is_encrypted_even_without_type() {
        let m = one(
            "{\"_id\":\"c\",\"msg\":\"U0VOVElORUwtQ0lQSEVS\",\"content\":{\"ciphertext\":\"x\"},\"ts\":\"2026-11-16T10:00:00.000Z\",\"u\":{\"username\":\"bob\"}}",
        );
        assert_eq!(m.kind, MessageKind::Normal);
        assert_eq!(m.body, "[encrypted message]");
    }

    #[test]
    fn plain_text_property() {
        let wire = |extra: &str| {
            one(&format!(
                "{{\"_id\":\"p\",\"msg\":\"hello\"{extra},\"ts\":\"2026-11-16T10:00:00.000Z\",\"u\":{{\"username\":\"bob\"}}}}"
            ))
        };
        assert!(wire("").plain_text, "a plain message");
        assert!(wire(",\"editedAt\":\"2026-11-16T10:05:00.000Z\"").plain_text);
        assert!(!wire(",\"file\":{\"name\":\"a.png\"}").plain_text, "a file");
        assert!(
            !wire(",\"files\":[{\"name\":\"a.png\"}]").plain_text,
            "a files entry"
        );
        assert!(
            !wire(",\"attachments\":[{\"title\":\"t.pdf\"}]").plain_text,
            "an attachment title"
        );
        assert!(
            !wire(",\"attachments\":[{}]").plain_text,
            "an attachment without a title"
        );
        assert!(
            !wire(",\"content\":{\"ciphertext\":\"x\"}").plain_text,
            "an encrypted message"
        );
        assert!(!wire(",\"t\":\"e2e\"").plain_text, "an e2e type");
        assert!(!wire(",\"t\":\"uj\"").plain_text, "a system message");
        assert!(!wire(",\"t\":\"rm\"").plain_text, "a tombstone");
    }

    #[test]
    fn attachment_alone_has_no_leading_space() {
        let m = one(
            "{\"_id\":\"a\",\"msg\":\"\",\"attachments\":[{\"title\":\"t.pdf\"},{}],\"ts\":\"2026-11-16T10:00:00.000Z\",\"u\":{\"username\":\"bob\"}}",
        );
        assert_eq!(m.body, "[attachment: t.pdf]");
    }

    // Captured from the real local Rocket.Chat 8.9.1 by `dev/seed.py capture` (plan 03-02). These
    // pin the mapping to real server output; the captured files are never edited to pass (T-03-31).
    const DOCKER_SUBS: &str = include_str!("fixtures/docker/subscriptions.json");
    const DOCKER_ROOMS: &str = include_str!("fixtures/docker/rooms.json");
    const DOCKER_PREFS: &str = include_str!("fixtures/docker/preferences.json");
    const DOCKER_RT_PUBLIC: &str = include_str!("fixtures/docker/history_rt_public.json");
    const DOCKER_DM_ALICE: &str = include_str!("fixtures/docker/history_dm_alice.json");

    fn docker_rooms() -> Vec<Room> {
        let subs = serde_json::from_str::<SubscriptionsResp>(DOCKER_SUBS)
            .expect("docker subscriptions")
            .update;
        let records = serde_json::from_str::<RoomsResp>(DOCKER_ROOMS)
            .expect("docker rooms")
            .update;
        rooms(&subs, &records)
    }

    fn docker_room<'a>(mapped: &'a [Room], name: &str) -> &'a Room {
        mapped
            .iter()
            .find(|r| r.name == name)
            .unwrap_or_else(|| panic!("room {name} is not listed"))
    }

    fn docker_history(json: &str) -> Vec<WireMsg> {
        serde_json::from_str::<crate::api::wire::HistoryResp>(json)
            .expect("docker history")
            .messages
    }

    #[test]
    fn docker_fixtures_last_seen() {
        // The 8.9.1 capture: `ls` is an ISO date with milliseconds, and a subscription that was
        // never read has none.
        let subs = serde_json::from_str::<crate::api::wire::SubscriptionsResp>(include_str!(
            "fixtures/docker/subscriptions.json"
        ))
        .expect("docker subscriptions")
        .update;
        assert!(
            subs.iter().any(|s| s.ls.is_none()),
            "one subscription has no ls"
        );
        let mapped = docker_rooms();
        let seen = mapped.iter().filter(|r| r.last_seen.is_some()).count();
        assert!(seen > 0 && seen < mapped.len());
        assert!(
            mapped
                .iter()
                .filter_map(|r| r.last_seen)
                .all(|s| s > 1_700_000_000)
        );
    }

    #[test]
    fn docker_fixtures_rooms() {
        let mapped = docker_rooms();
        let kind_of_name = |name: &str| docker_room(&mapped, name).kind;
        assert_eq!(kind_of_name("rt-public"), RoomKind::Channel);
        assert_eq!(kind_of_name("general"), RoomKind::Channel);
        assert_eq!(kind_of_name("rt-private"), RoomKind::PrivateGroup);
        assert!(docker_room(&mapped, "rt-private").private);
        // A9: a direct message is named by the other user's username, not the full name `Alice`.
        assert_eq!(kind_of_name("alice"), RoomKind::DirectMessage);
        assert!(mapped.iter().all(|r| r.name != "Alice"));
        assert_eq!(kind_of_name("secrets"), RoomKind::PrivateGroup);
        assert!(docker_room(&mapped, "secrets").encrypted);
        // The discussion subscription's `name` is the room id; the title comes from `fname`.
        assert_eq!(kind_of_name("rt-discussion"), RoomKind::Discussion);
        assert_eq!(kind_of_name("rt-team"), RoomKind::Team);
        // The closed bob DM (open = false) is not listed.
        assert!(mapped.iter().all(|r| r.name != "bob" && r.name != "Bob"));
        assert_eq!(mapped.len(), 7);
        // Only secrets is encrypted.
        let encrypted: Vec<&str> = mapped
            .iter()
            .filter(|r| r.encrypted)
            .map(|r| r.name.as_str())
            .collect();
        assert_eq!(encrypted, ["secrets"]);
        // A2: the real ISO dates parse, including for `general`, which has no `lm`.
        assert!(mapped.iter().all(|r| r.last_activity > 0));
    }

    #[test]
    fn docker_fixtures_folders() {
        let subs = serde_json::from_str::<SubscriptionsResp>(DOCKER_SUBS)
            .expect("docker subscriptions")
            .update;
        let prefs = serde_json::from_str::<PreferencesResp>(DOCKER_PREFS)
            .expect("docker preferences")
            .preferences;
        let mapped = docker_rooms();
        let made = folders(&subs, &mapped, Some(&prefs));
        let favorites = made
            .iter()
            .find(|f| f.name == "Favorites")
            .expect("a Favorites folder");
        assert_eq!(made[0].name, "Favorites", "Favorites comes first");
        assert_eq!(
            favorites.room_ids,
            [docker_room(&mapped, "rt-private").id.clone()]
        );
        // The Work folder exists when the captured preferences hold that category.
        if prefs
            .sidebar_categories
            .iter()
            .any(|c| c.name == "Work" && !c.default)
        {
            let work = made.iter().find(|f| f.name == "Work").expect("Work folder");
            assert_eq!(work.room_ids, [docker_room(&mapped, "rt-team").id.clone()]);
        }
        // Assignment is exclusive: no room sits in two folders.
        let mut all: Vec<&RoomId> = made.iter().flat_map(|f| f.room_ids.iter()).collect();
        let before = all.len();
        all.sort();
        all.dedup();
        assert_eq!(all.len(), before);
    }

    #[test]
    fn docker_fixtures_history() {
        let room = RoomId("r".to_string());
        let public = history(&room, docker_history(DOCKER_RT_PUBLIC));
        assert_eq!(public.messages.len(), 50);
        assert!(public.messages.iter().all(|m| m.ts > 0));
        assert!(public.messages.windows(2).all(|w| w[0].ts <= w[1].ts));
        // oldest_ts is the raw server string of the oldest message, parseable as a real date.
        let oldest = public.oldest_ts.expect("oldest_ts");
        let date: crate::api::wire::ApiDate =
            serde_json::from_str(&format!("\"{oldest}\"")).expect("date json");
        assert!(date.millis().is_some_and(|ms| ms > 0));
        assert!(
            public
                .messages
                .iter()
                .all(|m| m.author == "dev" || m.author == "alice")
        );
        // Real attachments carry the file title, listed once.
        assert!(
            public
                .messages
                .iter()
                .any(|m| m.body.contains("[attachment: report.pdf]")),
            "the report.pdf attachment is mapped"
        );
        // Every message the server marks with a type `t` is a System line, and the newest page
        // holds at least one (discussion-created); a `uj` join message maps the same way.
        let typed: Vec<String> = docker_history(DOCKER_RT_PUBLIC)
            .into_iter()
            .chain(docker_history(DOCKER_DM_ALICE))
            .filter(|m| m.t.is_some())
            .map(|m| m.id)
            .collect();
        assert!(
            !typed.is_empty(),
            "the captured pages hold a system message"
        );
        let alice = history(&room, docker_history(DOCKER_DM_ALICE));
        assert!(alice.messages.iter().all(|m| m.ts > 0));
        assert!(
            alice
                .messages
                .iter()
                .all(|m| m.author == "dev" || m.author == "alice")
        );
        assert!(alice.oldest_ts.is_some());
        for id in typed {
            let mapped = public
                .messages
                .iter()
                .chain(&alice.messages)
                .find(|m| m.id == id)
                .expect("typed message mapped");
            assert_eq!(mapped.kind, MessageKind::System, "{id}");
            assert!(mapped.body.starts_with("* "), "{id}");
        }
    }

    #[test]
    fn message_single() {
        // A sendMessage-shaped message maps through `message` to the fields history would produce.
        let json = r#"{"_id":"rt-test-1","rid":"r-general","msg":"hello","ts":"2026-11-17T10:00:00.123Z","u":{"_id":"u1","username":"smoke","name":"Smoke"},"md":[],"urls":[]}"#;
        let wire = || serde_json::from_str::<WireMsg>(json).expect("wire message");
        let room = RoomId("r-general".to_string());
        let single = message(&room, wire());
        assert_eq!(single.id, "rt-test-1");
        assert_eq!(single.room_id, room);
        assert_eq!(single.author, "smoke");
        assert_eq!(single.ts, 1_794_909_600);
        assert_eq!(single.body, "hello");
        assert_eq!(single.kind, MessageKind::Normal);
        assert_eq!(single.send, SendState::Sent);
        let page = history(&room, vec![wire()]);
        assert_eq!(page.messages, [single]);
    }

    fn emojis_of(json: &str) -> Vec<(String, Vec<String>)> {
        let resp: crate::api::wire::CustomEmojiResp = serde_json::from_str(json).expect("wire");
        custom_emojis(resp)
            .into_iter()
            .map(|e| (e.name, e.aliases))
            .collect()
    }

    #[test]
    fn custom_emojis_map_from_the_captured_server_fixture() {
        let got = emojis_of(include_str!("fixtures/docker/emoji_custom_list.json"));
        assert_eq!(
            got,
            [
                (
                    "rtshipit".to_string(),
                    vec!["rtship".to_string(), "rt_ship".to_string()]
                ),
                ("rtplain".to_string(), Vec::new()),
            ],
            "server order, aliases kept"
        );
    }

    #[test]
    fn custom_emojis_tolerate_empty_missing_and_odd_answers() {
        assert!(emojis_of(r#"{"emojis":{"update":[],"remove":[]},"success":true}"#).is_empty());
        assert!(emojis_of(r#"{"emojis":{"update":[]}}"#).is_empty());
        assert!(emojis_of(r#"{"emojis":{}}"#).is_empty());
        assert!(emojis_of(r#"{"success":true}"#).is_empty());
        // Entries without a usable name are skipped; the others survive.
        let got = emojis_of(
            r#"{"emojis":{"update":[
                {"aliases":["x"]},
                {"name":5},
                {"name":""},
                {"name":"has:colon"},
                "text",
                null,
                {"name":"good","aliases":["ok",7,"",":bad:",null,"fine"]},
                {"name":"noalias"},
                {"name":"weird","aliases":"nope"}
            ]}}"#,
        );
        assert_eq!(
            got,
            [
                (
                    "good".to_string(),
                    vec!["ok".to_string(), "fine".to_string()]
                ),
                ("noalias".to_string(), Vec::new()),
                ("weird".to_string(), Vec::new()),
            ]
        );
    }

    #[test]
    fn custom_emoji_debug_shows_no_name() {
        let e = CustomEmoji {
            name: "SENTINEL-NAME-1".to_string(),
            aliases: vec!["SENTINEL-ALIAS-2".to_string()],
            ..Default::default()
        };
        let shown = format!("{e:?} {e:#?}");
        assert!(!shown.contains("SENTINEL"), "{shown}");
    }

    #[test]
    fn reactions_map_from_the_captured_server_fixture() {
        let room = RoomId("r-public".to_string());
        let resp: crate::api::wire::HistoryResp =
            serde_json::from_str(include_str!("fixtures/docker/history_reactions.json"))
                .expect("fixture");
        let messages: Vec<Message> = resp
            .messages
            .into_iter()
            .map(|m| message(&room, m))
            .collect();
        let reacted = messages
            .iter()
            .find(|m| !m.reactions.is_empty())
            .expect("a message with reactions");
        let names: Vec<&str> = reacted.reactions.iter().map(|r| r.name.as_str()).collect();
        // No colons, and the order the server listed them in.
        assert_eq!(names, ["+1", "tada", "thumbsup_tone2", "rtpartyparrot"]);
        assert_eq!(reacted.reactions[0].users, ["dev", "alice", "bob"]);
        assert_eq!(reacted.reactions[1].users, ["alice"]);
        // The message whose only reaction was taken back has none, and is not edited by it.
        let undone = messages
            .iter()
            .find(|m| m.reactions.is_empty())
            .expect("a message without reactions");
        assert!(!undone.edited);
    }

    #[test]
    fn reactions_do_not_mark_a_message_edited() {
        let room = RoomId("r".to_string());
        let json = r#"{"_id":"m1","rid":"r","msg":"hi","ts":"2026-11-17T10:00:00.000Z","u":{"username":"a"},"reactions":{":+1:":{"usernames":["b"]}}}"#;
        let m = message(&room, serde_json::from_str(json).expect("wire message"));
        assert_eq!(m.reactions.len(), 1);
        assert!(!m.edited);
        assert!(m.plain_text);
    }

    #[test]
    fn reaction_names_without_a_name_are_dropped() {
        let room = RoomId("r".to_string());
        let json = r#"{"_id":"m1","rid":"r","msg":"hi","ts":"2026-11-17T10:00:00.000Z","u":{"username":"a"},"reactions":{"::":{"usernames":["b"]},":ok:":{"usernames":["c"]},"bare":{"usernames":["d"]}}}"#;
        let m = message(&room, serde_json::from_str(json).expect("wire message"));
        let names: Vec<&str> = m.reactions.iter().map(|r| r.name.as_str()).collect();
        // A name that the server wrote without colons is kept as is.
        assert_eq!(names, ["ok", "bare"]);
    }

    #[test]
    fn a_tombstone_has_no_reactions() {
        let room = RoomId("r".to_string());
        let json = r#"{"_id":"m1","rid":"r","msg":"","t":"rm","ts":"2026-11-17T10:00:00.000Z","u":{"username":"a"},"reactions":{":+1:":{"usernames":["b"]}}}"#;
        let m = message(&room, serde_json::from_str(json).expect("wire message"));
        assert_eq!(m.kind, MessageKind::Deleted);
        assert!(m.reactions.is_empty());
    }

    #[test]
    fn edited_flag_follows_edited_at() {
        let room = RoomId("r-general".to_string());
        let base = |extra: &str| -> Message {
            let json = format!(
                r#"{{"_id":"m1","rid":"r-general","msg":"hello","ts":"2026-11-17T10:00:00.123Z","u":{{"username":"alice"}}{extra}}}"#
            );
            message(&room, serde_json::from_str(&json).expect("wire message"))
        };
        assert!(!base("").edited);
        let edited = base(
            r#","editedAt":"2026-11-17T10:05:00.000Z","editedBy":{"_id":"u2","username":"bob"}"#,
        );
        assert!(edited.edited);
        // The EJSON date form (live stream) counts too.
        assert!(base(r#","editedAt":{"$date":1794909900000}"#).edited);
        assert_eq!(edited.body, "hello");
    }

    #[test]
    fn rm_message_is_a_tombstone_not_a_system_message() {
        let json = r#"{"_id":"m1","rid":"r","msg":"","t":"rm","ts":"2026-11-17T10:00:00.000Z","editedAt":"2026-11-17T10:05:00.000Z","u":{"username":"joliveira"}}"#;
        let m = message(
            &RoomId("r".to_string()),
            serde_json::from_str(json).unwrap(),
        );
        assert_eq!(m.kind, MessageKind::Deleted);
        assert_eq!(m.body, "");
        assert!(!m.edited);
    }

    /// The thread captures of both Docker servers: (thread messages, history, parent, stream).
    const THREAD_FIXTURES: [(&str, &str, &str, &str); 2] = [
        (
            include_str!("fixtures/docker/thread_messages.json"),
            include_str!("fixtures/docker/thread_history.json"),
            include_str!("fixtures/docker/thread_parent.json"),
            include_str!("fixtures/docker/thread_stream.json"),
        ),
        (
            include_str!("fixtures/docker/thread_messages_9.json"),
            include_str!("fixtures/docker/thread_history_9.json"),
            include_str!("fixtures/docker/thread_parent_9.json"),
            include_str!("fixtures/docker/thread_stream_9.json"),
        ),
    ];

    #[test]
    fn thread_fields_map_from_the_docker_captures() {
        let room = RoomId("r".to_string());
        for (thread, history, parent, stream) in THREAD_FIXTURES {
            // A parent: REST gives `tlm` as an ISO string.
            let parent: crate::api::wire::MessageResp =
                serde_json::from_str(parent).expect("parent");
            let parent = message(&room, parent.message);
            assert_eq!(parent.tmid, None);
            assert_eq!(parent.tcount, 3);
            assert!(parent.tlm.is_some_and(|t| t > 0));
            assert!(parent.in_main_flow());

            // The replies, oldest first; only the last was also sent to the channel.
            let replies = docker_history(thread);
            assert_eq!(replies.len(), 3);
            let replies: Vec<Message> = replies.into_iter().map(|m| message(&room, m)).collect();
            assert!(
                replies
                    .iter()
                    .all(|r| r.tmid.as_deref() == Some(parent.id.as_str()))
            );
            assert_eq!(
                replies.iter().map(|r| r.tshow).collect::<Vec<_>>(),
                [false, false, true]
            );
            assert!(replies.windows(2).all(|w| w[0].ts <= w[1].ts));
            assert_eq!(
                replies
                    .iter()
                    .map(Message::in_main_flow)
                    .collect::<Vec<_>>(),
                [false, false, true]
            );
            assert!(replies.iter().all(|r| r.tcount == 0 && r.tlm.is_none()));

            // History: the server already left out the plain replies; the plain message has no
            // thread fields.
            let history: Vec<Message> = docker_history(history)
                .into_iter()
                .map(|m| message(&room, m))
                .collect();
            let plain = history
                .iter()
                .find(|m| m.body.ends_with("plain"))
                .expect("plain");
            assert_eq!(
                (plain.tmid.clone(), plain.tshow, plain.tcount, plain.tlm),
                (None, false, 0, None)
            );
            assert!(history.iter().any(|m| m.id == replies[2].id && m.tshow));
            assert!(!history.iter().any(|m| m.id == replies[0].id));

            // The stream gives `tlm` as `{"$date": ms}` and the same fields on a reply.
            let events: Vec<serde_json::Value> = serde_json::from_str(stream).expect("stream");
            let mapped: Vec<Message> = events
                .into_iter()
                .map(|f| {
                    let first = f["args"][0].clone();
                    message(
                        &room,
                        serde_json::from_value(first).expect("stream message"),
                    )
                })
                .collect();
            let bumped: Vec<&Message> = mapped.iter().filter(|m| m.tcount > 0).collect();
            assert_eq!(
                bumped.iter().map(|m| m.tcount).collect::<Vec<_>>(),
                [1, 2, 3]
            );
            assert!(bumped.iter().all(|m| m.tlm.is_some() && m.id == parent.id));
            assert_eq!(bumped[2].tlm, parent.tlm);
            let live_reply = mapped
                .iter()
                .find(|m| m.id == replies[0].id)
                .expect("reply");
            assert_eq!(live_reply.tmid.as_deref(), Some(parent.id.as_str()));
            assert!(!live_reply.in_main_flow());
        }
    }

    #[test]
    fn the_follower_list_of_a_parent_is_read_and_compared_with_the_own_id() {
        let parse = |extra: &str| {
            let json = format!(
                r#"{{"_id":"m1","rid":"r","msg":"x","ts":"2026-11-17T10:00:00.123Z","u":{{"username":"a"}},"tcount":1{extra}}}"#
            );
            message(
                &RoomId("r".to_string()),
                serde_json::from_str(&json).unwrap(),
            )
        };
        let followed = parse(r#","replies":["u1","u2"]"#);
        assert!(followed.followed_by("u2"));
        assert!(!followed.followed_by("u3"));
        let nobody = parse(r#","replies":[]"#);
        assert_eq!(nobody.followers, Some(Vec::new()));
        assert!(!nobody.followed_by("u1"));
        let absent = parse("");
        assert_eq!(absent.followers, None, "absent means unknown");
        assert!(!absent.followed_by("u1"));
        let odd = parse(r#","replies":"u1""#);
        assert_eq!(odd.followers, None);
        let mixed = parse(r#","replies":["u1",7,null]"#);
        assert_eq!(mixed.followers, Some(vec!["u1".to_string()]));
    }

    #[test]
    fn mentions_and_channels_are_read_from_history() {
        let all = mapped(include_str!("fixtures/history_mentions.json"));
        let get = |id: &str| all.iter().find(|m| m.id == id).expect(id);
        let refs = |id: &str| get(id).refs.clone();
        let both = refs("mn-user").expect("both lists");
        assert_eq!(both.mentions, ["bob", "alice"]);
        assert_eq!(both.channels, ["dev-chat"]);
        assert_eq!(refs("mn-self").expect("lists").mentions, ["dev"]);
        // The group words are not listed by the server and stay in the text.
        let here = refs("mn-here").expect("empty lists are still lists");
        assert!(here.mentions.is_empty() && here.channels.is_empty());
        assert_eq!(
            refs("mn-two-channels").expect("lists").channels,
            ["dev-chat", "ops"]
        );
        // Odd entries are skipped, and a list that is not an array reads as empty.
        let odd = refs("mn-odd").expect("one list is an array");
        assert_eq!(odd.mentions, ["eve"]);
        assert!(odd.channels.is_empty());
        assert_eq!(refs("mn-none"), None, "no arrays means unknown");
    }

    #[test]
    fn an_empty_tmid_is_not_a_reply() {
        let json = r#"{"_id":"m1","rid":"r","msg":"x","ts":"2026-11-17T10:00:00.123Z","u":{"username":"a"},"tmid":"","tcount":null}"#;
        let m = message(&RoomId("r".into()), serde_json::from_str(json).unwrap());
        assert!(m.tmid.is_none() && m.in_main_flow() && m.tcount == 0);
    }

    #[test]
    fn thread_rows_from_both_servers() {
        use crate::api::wire::ThreadsListResp;
        for (text, label) in [
            (
                include_str!("fixtures/docker/thread_list_all.json"),
                "8.9.1",
            ),
            (
                include_str!("fixtures/docker/thread_list_all_9.json"),
                "9.0.0",
            ),
        ] {
            let resp: ThreadsListResp = serde_json::from_str(text).expect(label);
            let rows = thread_rows(resp.threads);
            assert_eq!(rows.len() as u32, resp.total, "{label}");
            // Newest activity first, as the server returns them.
            assert!(
                rows.windows(2).all(|w| w[0].last_reply >= w[1].last_reply),
                "{label}"
            );
            assert!(
                rows.iter()
                    .all(|r| r.replies >= 1 && r.last_reply.is_some()),
                "{label}"
            );
            // A thread the dev user started has them among its followers.
            let mine = rows.iter().find(|r| r.author == "dev").expect(label);
            assert!(
                mine.followers.iter().any(|id| mine.followed_by(id)),
                "{label}"
            );
            assert!(!mine.followed_by("nobody"), "{label}");
        }
    }

    #[test]
    fn thread_row_text_is_one_bounded_line() {
        let long = "x".repeat(THREAD_ROW_TEXT_CHARS * 2);
        let body = format!(
            "{{\"threads\":[{{\"_id\":\"t1\",\"msg\":\"first\\nsecond\",\"ts\":\"2026-01-01T00:00:00.000Z\",\"u\":{{\"_id\":\"u\",\"username\":\"ana\"}},\"tcount\":3,\"tlm\":\"2026-01-01T14:02:00.000Z\",\"replies\":[\"u1\"]}},\
             {{\"_id\":\"t2\",\"msg\":\"{long}\",\"ts\":\"2026-01-01T00:00:00.000Z\",\"u\":{{\"_id\":\"u\"}}}}],\"total\":2}}"
        );
        let resp: crate::api::wire::ThreadsListResp = serde_json::from_str(&body).expect("body");
        let rows = thread_rows(resp.threads);
        assert_eq!(rows[0].first_line, "first");
        assert_eq!((rows[0].replies, rows[0].author.as_str()), (3, "ana"));
        assert!(rows[0].followed_by("u1"));
        assert_eq!(rows[1].first_line.chars().count(), THREAD_ROW_TEXT_CHARS);
        assert_eq!((rows[1].author.as_str(), rows[1].replies), ("unknown", 0));
        assert!(rows[1].last_reply.is_none() && rows[1].followers.is_empty());
    }

    const ATTACHMENTS: &str = include_str!("fixtures/history_attachments.json");

    fn attach_msgs() -> Vec<Message> {
        mapped(ATTACHMENTS)
    }

    fn attach_msg(id: &str) -> Message {
        attach_msgs().into_iter().find(|m| m.id == id).expect(id)
    }

    #[test]
    fn image_attachment_keeps_metadata_and_caption() {
        let m = attach_msg("a-image");
        assert_eq!(m.body, "look [attachment: photo.png (2.0 KB)]");
        assert!(!m.plain_text);
        assert_eq!(m.attachments.len(), 1, "the file and the attachment merge");
        let a = &m.attachments[0];
        assert_eq!(a.kind, AttachmentKind::Image);
        assert_eq!(a.name, "photo.png");
        assert_eq!(a.path.as_deref(), Some("/file-upload/f1/photo.png"));
        assert_eq!(a.mime.as_deref(), Some("image/png"));
        assert_eq!(a.size, Some(2048));
        assert_eq!(a.dims, Some((800, 600)));
    }

    #[test]
    fn title_only_attachment_is_of_unknown_kind() {
        let m = attach_msg("a-title");
        assert_eq!(m.body, "[attachment: t.pdf]");
        assert_eq!(m.attachments.len(), 1);
        let a = &m.attachments[0];
        assert_eq!(a.kind, AttachmentKind::Other);
        assert!(a.path.is_none() && a.mime.is_none() && a.size.is_none() && a.dims.is_none());
    }

    #[test]
    fn file_only_message_gets_its_kind_from_the_type() {
        let m = attach_msg("a-file");
        assert_eq!(m.body, "[attachment: clip.mp4]");
        assert_eq!(m.attachments.len(), 1);
        assert_eq!(m.attachments[0].kind, AttachmentKind::Video);
        assert!(m.attachments[0].path.is_none());
    }

    #[test]
    fn link_preview_address_is_never_fetchable() {
        let m = attach_msg("a-preview");
        assert_eq!(m.attachments.len(), 1);
        assert_eq!(m.attachments[0].name, "Example");
        assert_eq!(m.attachments[0].kind, AttachmentKind::Image);
        assert!(m.attachments[0].path.is_none(), "an absolute address");
    }

    #[test]
    fn attachments_keep_server_order_and_drop_hostile_paths() {
        let m = attach_msg("a-two");
        assert_eq!(m.body, "[attachment: a.png (10 B)] [attachment: b.png]");
        let names: Vec<&str> = m.attachments.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, ["a.png", "b.png"]);
        assert_eq!(m.attachments[0].dims, Some((10, 20)));
        assert!(m.attachments[1].path.is_none(), "a parent segment");
    }

    #[test]
    fn a_video_attachment_keeps_its_path_type_and_size() {
        let m = attach_msg("a-video");
        assert_eq!(m.body, "[attachment: clip.mp4 (4.8 MB)]");
        assert_eq!(m.attachments.len(), 1, "the file and the attachment merge");
        let a = &m.attachments[0];
        assert_eq!(a.kind, AttachmentKind::Video);
        assert_eq!(a.path.as_deref(), Some("/file-upload/v1/clip.mp4"));
        assert!(a.full_path.is_none(), "the original is the path itself");
        assert_eq!(a.mime.as_deref(), Some("video/mp4"));
        assert_eq!(a.size, Some(5_000_000));
        assert!(a.dims.is_none());
    }

    #[test]
    fn an_audio_attachment_keeps_its_path_type_and_size() {
        let m = attach_msg("a-audio");
        assert_eq!(m.body, "[attachment: voice.ogg (4.0 KB)]");
        let a = &m.attachments[0];
        assert_eq!(a.kind, AttachmentKind::Audio);
        assert_eq!(a.path.as_deref(), Some("/file-upload/a1/voice.ogg"));
        assert_eq!(a.mime.as_deref(), Some("audio/ogg"));
        assert_eq!(a.size, Some(4096));
    }

    #[test]
    fn a_video_at_an_absolute_address_has_no_path() {
        let m = attach_msg("a-video-abs");
        let a = &m.attachments[0];
        assert_eq!(a.kind, AttachmentKind::Video);
        assert_eq!(a.mime.as_deref(), Some("video/mp4"));
        assert!(a.path.is_none() && a.full_path.is_none());
    }

    #[test]
    fn a_thumbnail_is_not_listed_and_the_original_is_kept_for_the_view() {
        let m = attach_msg("a-thumb");
        assert_eq!(m.body, "[attachment: big.png (3.5 MB)]");
        assert_eq!(m.attachments.len(), 1, "{:?}", m.attachments);
        let a = &m.attachments[0];
        assert_eq!(a.name, "big.png");
        assert_eq!(a.path.as_deref(), Some("/file-upload/t1/thumb-big.png"));
        assert_eq!(a.full_path.as_deref(), Some("/file-upload/o1/big.png"));
        assert_eq!(
            a.size,
            Some(3_670_016),
            "the original's size, from the file"
        );
    }

    #[test]
    fn sizes_read_short() {
        assert_eq!(human_size(0), "0 B");
        assert_eq!(human_size(1023), "1023 B");
        assert_eq!(human_size(1024), "1.0 KB");
        assert_eq!(human_size(3_670_016), "3.5 MB");
        assert_eq!(human_size(5 * 1024 * 1024 * 1024), "5.0 GB");
    }

    #[test]
    fn fetchable_path_rules() {
        assert!(fetchable_path("/file-upload/id/name.png"));
        for bad in [
            "",
            "/file-upload/",
            "https://h/file-upload/id/n.png",
            "//h/file-upload/id/n.png",
            "/other/id/n.png",
            "/file-upload/id/../x",
            "/file-upload/id/n.png?x=1",
            "/file-upload/id/n.png#f",
            "/file-upload/id/%2e%2e/x",
            "/file-upload/id/%2E%2E/x",
            "/file-upload/id/a%2Fb",
            "/file-upload/id/a%5cb",
            "/file-upload/id/a%00b",
            "/file-upload/id\\n.png",
            "/file-upload/id/n\u{1b}.png",
        ] {
            assert!(!fetchable_path(bad), "{bad:?}");
        }
    }

    fn with_urls(urls: &str) -> Message {
        one(&format!(
            "{{\"_id\":\"u1\",\"msg\":\"x\",\"urls\":{urls},\"ts\":\"2026-11-16T10:00:00.000Z\",\"u\":{{\"username\":\"bob\"}}}}"
        ))
    }

    #[test]
    fn previews_take_title_and_description_from_meta() {
        let m = with_urls(
            r#"[{"url":"https://example.com/a","meta":{"ogTitle":"T","pageTitle":"P","ogDescription":"D","ogImage":"https://x/i.png"},"headers":{"contentType":"text/html"}}]"#,
        );
        assert_eq!(m.previews.len(), 1);
        let p = &m.previews[0];
        assert_eq!(p.url, "https://example.com/a");
        assert_eq!(p.title.as_deref(), Some("T"), "ogTitle wins");
        assert_eq!(p.description.as_deref(), Some("D"));
    }

    #[test]
    fn previews_fall_back_to_the_page_title() {
        let m = with_urls(r#"[{"url":"https://example.com","meta":{"pageTitle":"P"}}]"#);
        assert_eq!(m.previews[0].title.as_deref(), Some("P"));
        assert_eq!(m.previews[0].description, None);
    }

    #[test]
    fn previews_use_the_other_title_and_description_keys_a_site_gives() {
        // YouTube: only oEmbed data.
        let m = with_urls(
            r#"[{"url":"https://www.youtube.com/shorts/x","meta":{"oembedTitle":"A Short","oembedAuthorName":"someone"}}]"#,
        );
        assert_eq!(m.previews[0].title.as_deref(), Some("A Short"));
        // A page with a title and a plain description.
        let m = with_urls(
            r#"[{"url":"https://a.example","meta":{"pageTitle":"P","description":"plain"}}]"#,
        );
        assert_eq!(m.previews[0].title.as_deref(), Some("P"));
        assert_eq!(m.previews[0].description.as_deref(), Some("plain"));
        // The order of preference.
        let m = with_urls(
            r#"[{"url":"https://a.example","meta":{"pageTitle":"P","oembedTitle":"O","twitterTitle":"W","ogTitle":"G","description":"d","twitterDescription":"t","ogDescription":"g"}}]"#,
        );
        assert_eq!(m.previews[0].title.as_deref(), Some("G"));
        assert_eq!(m.previews[0].description.as_deref(), Some("g"));
        let m = with_urls(
            r#"[{"url":"https://a.example","meta":{"pageTitle":"P","oembedTitle":"O","twitterTitle":"W","description":"d","twitterDescription":"t"}}]"#,
        );
        assert_eq!(m.previews[0].title.as_deref(), Some("W"));
        assert_eq!(m.previews[0].description.as_deref(), Some("t"));
        // Only keys that are not text give nothing.
        let m = with_urls(
            r#"[{"url":"https://a.example","meta":{"appleMobileWebAppTitle":"x","twitterCard":"summary"}}]"#,
        );
        assert!(m.previews.is_empty());
    }

    #[test]
    fn previews_skip_entries_without_text_or_url() {
        let m = with_urls(
            r#"[{"url":"https://a.example","meta":{}},{"url":"https://b.example"},{"meta":{"ogTitle":"T"}},{"url":"https://c.example","meta":{"ogTitle":"  "}},{"url":"https://d.example","meta":{"ogTitle":5}},"junk"]"#,
        );
        assert!(m.previews.is_empty(), "{:?}", m.previews.len());
    }

    #[test]
    fn previews_are_empty_for_no_urls() {
        assert!(with_urls("[]").previews.is_empty());
        assert!(with_urls("null").previews.is_empty());
        assert!(with_urls(r#""text""#).previews.is_empty());
        let none =
            one(r#"{"_id":"n","msg":"x","ts":"2026-11-16T10:00:00.000Z","u":{"username":"bob"}}"#);
        assert!(none.previews.is_empty(), "an absent urls key");
    }

    #[test]
    fn previews_cut_long_text_and_keep_ten() {
        let long_title = "t".repeat(5000);
        let long_desc = "d".repeat(5000);
        let mut entries = vec![format!(
            r#"{{"url":"https://a.example","meta":{{"ogTitle":"{long_title}","ogDescription":"{long_desc}"}}}}"#
        )];
        entries.extend(
            (0..11)
                .map(|i| format!(r#"{{"url":"https://h{i}.example","meta":{{"ogTitle":"t"}}}}"#)),
        );
        let m = with_urls(&format!("[{}]", entries.join(",")));
        assert_eq!(m.previews.len(), 10);
        assert_eq!(m.previews[0].title.as_ref().unwrap().chars().count(), 200);
        assert_eq!(
            m.previews[0].description.as_ref().unwrap().chars().count(),
            500
        );
    }

    #[test]
    fn a_system_message_has_no_previews() {
        let m = one(
            r#"{"_id":"s","t":"uj","msg":"x","urls":[{"url":"https://a.example","meta":{"ogTitle":"T"}}],"ts":"2026-11-16T10:00:00.000Z","u":{"username":"bob"}}"#,
        );
        assert!(m.previews.is_empty());
    }

    #[test]
    fn messages_without_files_have_no_attachments() {
        assert!(
            one(r#"{"_id":"p","msg":"hi","ts":"2026-11-16T10:00:00.000Z","u":{"username":"a"}}"#)
                .attachments
                .is_empty()
        );
    }

    // --- message-quote: the quote attachment and the link the server keeps in the text ---

    const QLINK: &str = "https://chat.example/channel/general?msg=abc123";

    fn quoting(text: &str, attachment: &str) -> Message {
        one(&format!(
            "{{\"_id\":\"q1\",\"msg\":{},\"attachments\":[{attachment}],\"ts\":\"2026-11-16T10:00:00.000Z\",\"u\":{{\"username\":\"bob\"}}}}",
            serde_json::to_string(text).unwrap()
        ))
    }

    fn quote_attachment(link: &str) -> String {
        format!(
            "{{\"message_link\":\"{link}\",\"author_name\":\"alice\",\"text\":\"deploy at 5\",\"ts\":\"2026-11-16T09:00:00.000Z\"}}"
        )
    }

    #[test]
    fn a_full_quote_is_kept_and_its_link_taken_off_the_body() {
        let m = quoting(&format!("[ ]({QLINK}) agreed"), &quote_attachment(QLINK));
        let q = m.quote.as_ref().expect("a quote");
        assert_eq!(
            (q.link.as_str(), q.author.as_str(), q.text.as_str()),
            (QLINK, "alice", "deploy at 5")
        );
        assert_eq!(m.body, "agreed");
        assert!(m.plain_text, "the quote does not make the message unplain");
        assert!(m.attachments.is_empty(), "a quote is not a file");
    }

    #[test]
    fn the_same_message_under_another_host_still_matches() {
        let other = "http://localhost:3000/channel/general?msg=abc123";
        let m = quoting(&format!("[ ]({other}) agreed"), &quote_attachment(QLINK));
        assert_eq!(m.body, "agreed");
    }

    #[test]
    fn a_different_leading_link_stays() {
        let text = "[ ](https://chat.example/channel/general?msg=zzz) agreed";
        let m = quoting(text, &quote_attachment(QLINK));
        assert!(m.quote.is_some());
        assert_eq!(m.body, text);
    }

    #[test]
    fn a_second_link_in_the_text_stays() {
        let m = quoting(
            &format!("[ ]({QLINK}) see [docs](https://example.org/x)"),
            &quote_attachment(QLINK),
        );
        assert_eq!(m.body, "see [docs](https://example.org/x)");
    }

    #[test]
    fn a_line_break_after_the_quote_link_is_not_left_on_the_body() {
        let link = "https://chat.example/channel/general?msg=abc";
        let body = format!("[ ]({link})\nfaaaah");
        assert_eq!(strip_quote_link(&body, link), "faaaah");
        let body = format!("[ ]({link}) \r\n faaaah");
        assert_eq!(strip_quote_link(&body, link), "faaaah");
    }

    #[test]
    fn an_attachment_without_text_or_author_is_no_quote() {
        let no_text = format!("{{\"message_link\":\"{QLINK}\",\"author_name\":\"alice\"}}");
        let m = quoting(&format!("[ ]({QLINK}) hi"), &no_text);
        assert!(m.quote.is_none());
        assert_eq!(m.body, format!("[ ]({QLINK}) hi"), "drawn as before");
        let blank =
            format!("{{\"message_link\":\"{QLINK}\",\"author_name\":\" \",\"text\":\"x\"}}");
        assert!(quoting("hi", &blank).quote.is_none());
    }

    #[test]
    fn a_message_without_attachments_has_no_quote() {
        let m = one(
            "{\"_id\":\"n1\",\"msg\":\"[ ](https://x/channel/g?msg=a) hi\",\"ts\":\"2026-11-16T10:00:00.000Z\",\"u\":{\"username\":\"bob\"}}",
        );
        assert!(m.quote.is_none());
        assert_eq!(m.body, "[ ](https://x/channel/g?msg=a) hi");
    }

    #[test]
    fn a_quote_next_to_a_file_keeps_both() {
        let m = quoting(
            &format!("[ ]({QLINK}) look"),
            &format!("{},{{\"title\":\"t.pdf\"}}", quote_attachment(QLINK)),
        );
        assert!(m.quote.is_some());
        assert_eq!(m.attachments.len(), 1);
        assert!(!m.plain_text, "a real attachment still makes it unplain");
        assert_eq!(m.body, "look [attachment: t.pdf]");
    }

    #[test]
    fn debug_of_a_quoting_message_hides_the_quote() {
        let m = quoting(&format!("[ ]({QLINK}) agreed"), &quote_attachment(QLINK));
        let shown = format!("{m:?}");
        for secret in ["alice", "deploy at 5", "abc123", "chat.example", "agreed"] {
            assert!(!shown.contains(secret), "{secret} reached Debug: {shown}");
        }
        assert!(shown.contains("text_len"));
    }

    fn blocks_of(blocks: serde_json::Value) -> Vec<AppBlock> {
        let wire: WireMsg = serde_json::from_value(serde_json::json!({
            "_id": "p1", "msg": "Lunch?", "rid": "r1",
            "ts": "2024-01-01T00:00:00.000Z",
            "u": {"_id": "u1", "username": "alice"},
            "blocks": blocks,
        }))
        .unwrap();
        message(&RoomId("r1".to_string()), wire).blocks
    }

    fn plain(t: &str) -> serde_json::Value {
        serde_json::json!({"type": "plain_text", "text": t})
    }

    #[test]
    fn a_poll_message_flattens_to_text_rules_and_labels() {
        let blocks = blocks_of(serde_json::json!([
            {"type": "section", "text": plain("Lunch?"),
             "accessory": {"type": "overflow", "actionId": "finish", "options": []}},
            {"type": "divider"},
            {"type": "section", "text": plain("Pizza"),
             "accessory": {"type": "button", "actionId": "vote", "value": "0", "text": plain("Vote")}},
            {"type": "context", "elements": [{"type": "mrkdwn", "text": "2 votes"}]},
            {"type": "context", "elements": [{"type": "mrkdown", "text": "alice, bob"}]},
        ]));
        let shown: Vec<(String, bool, Option<String>)> = blocks
            .iter()
            .map(|b| match b {
                AppBlock::Text { text, dim, action } => {
                    (text.clone(), *dim, action.as_ref().map(|a| a.label.clone()))
                }
                AppBlock::Rule => ("--".to_string(), false, None),
            })
            .collect();
        assert_eq!(
            shown,
            [
                ("Lunch?".to_string(), false, Some("...".to_string())),
                ("--".to_string(), false, None),
                ("Pizza".to_string(), false, Some("Vote".to_string())),
                ("2 votes".to_string(), true, None),
                ("alice, bob".to_string(), true, None),
            ]
        );
    }

    #[test]
    fn blocks_that_do_not_fit_are_skipped() {
        assert!(blocks_of(serde_json::json!("nope")).is_empty());
        assert!(blocks_of(serde_json::json!([1, null, {"type": 3}, {"type": "image"}])).is_empty());
        let kept = blocks_of(serde_json::json!([
            {"type": "input"},
            {"type": "section", "text": {"type": "plain_text"}},
            {"type": "section", "fields": [plain("a"), 5, plain("b")]},
        ]));
        assert_eq!(kept.len(), 2, "the two fields stay, the rest is skipped");
    }

    #[test]
    fn huge_blocks_are_bounded() {
        let many: Vec<_> = (0..500)
            .map(|i| serde_json::json!({"type": "section", "text": plain(&format!("o{i}"))}))
            .collect();
        assert_eq!(
            blocks_of(serde_json::Value::Array(many)).len(),
            MAX_APP_BLOCKS
        );
        let long = "x".repeat(5000);
        let one = blocks_of(serde_json::json!([{"type": "section", "text": plain(&long)}]));
        match &one[0] {
            AppBlock::Text { text, .. } => assert_eq!(text.chars().count(), MAX_BLOCK_TEXT),
            AppBlock::Rule => panic!("a text"),
        }
    }

    fn press_of(section: serde_json::Value) -> Option<Press> {
        match blocks_of(serde_json::json!([section])).into_iter().next()? {
            AppBlock::Text { action, .. } => action?.press,
            AppBlock::Rule => None,
        }
    }

    fn vote_section(button: serde_json::Value, block: serde_json::Value) -> serde_json::Value {
        let mut section = serde_json::json!({
            "type": "section", "text": plain("Pizza"), "accessory": button,
        });
        section
            .as_object_mut()
            .unwrap()
            .extend(block.as_object().unwrap().clone());
        section
    }

    fn vote_button() -> serde_json::Value {
        serde_json::json!({
            "type": "button", "text": plain("Vote"), "actionId": "vote", "value": "2",
            "appId": "poll-app", "blockId": "b-1",
        })
    }

    #[test]
    fn a_button_with_every_id_can_be_pressed() {
        let press = press_of(vote_section(vote_button(), serde_json::json!({}))).unwrap();
        assert_eq!(press.app_id, "poll-app");
        assert_eq!(press.block_id, "b-1");
        assert_eq!(press.action_id, "vote");
        assert_eq!(press.value, serde_json::json!("2"));
    }

    #[test]
    fn the_app_and_block_ids_may_sit_on_the_block() {
        let mut button = vote_button();
        let map = button.as_object_mut().unwrap();
        map.remove("appId");
        map.remove("blockId");
        let section = vote_section(
            button,
            serde_json::json!({"appId": "poll-app", "blockId": "b-9"}),
        );
        let press = press_of(section).unwrap();
        assert_eq!(
            (press.app_id.as_str(), press.block_id.as_str()),
            ("poll-app", "b-9")
        );
    }

    #[test]
    fn a_button_that_lacks_an_id_or_asks_for_confirmation_only_has_a_label() {
        for key in ["appId", "blockId", "actionId"] {
            let mut button = vote_button();
            button.as_object_mut().unwrap().remove(key);
            let section = vote_section(button, serde_json::json!({}));
            assert!(press_of(section.clone()).is_none(), "{key}");
            assert_eq!(blocks_of(serde_json::json!([section])).len(), 1, "{key}");
        }
        let mut button = vote_button();
        button["confirm"] = serde_json::json!({"title": plain("Sure?")});
        assert!(press_of(vote_section(button, serde_json::json!({}))).is_none());
    }

    #[test]
    fn an_app_id_that_could_change_the_path_is_not_pressable() {
        for bad in ["../x", "a/b", "a b", "a?b", "", "a%2fb", "x\u{1b}"] {
            let mut button = vote_button();
            button["appId"] = serde_json::json!(bad);
            assert!(
                press_of(vote_section(button, serde_json::json!({}))).is_none(),
                "{bad:?}"
            );
        }
        assert!(is_plain_id("poll-app_2"));
        assert!(!is_plain_id(&"a".repeat(129)));
    }

    #[test]
    fn a_menu_is_never_pressable_and_a_value_keeps_its_json_type() {
        let menu = serde_json::json!({"type": "overflow", "actionId": "finish", "appId": "poll-app", "options": []});
        assert!(press_of(vote_section(menu, serde_json::json!({"blockId": "b"}))).is_none());
        let mut button = vote_button();
        button["value"] = serde_json::json!(3);
        let press = press_of(vote_section(button, serde_json::json!({}))).unwrap();
        assert_eq!(press.value, serde_json::json!(3));
    }

    fn finish_menu() -> serde_json::Value {
        serde_json::json!({
            "type": "overflow", "actionId": "finish", "appId": "poll-app", "blockId": "b-0",
            "options": [{"text": plain("Finish the poll"), "value": "finish"}],
        })
    }

    fn menu_of(section: serde_json::Value) -> Vec<MenuOption> {
        match blocks_of(serde_json::json!([section])).into_iter().next() {
            Some(AppBlock::Text {
                action: Some(action),
                ..
            }) => action.menu,
            _ => Vec::new(),
        }
    }

    fn question(menu: serde_json::Value) -> serde_json::Value {
        serde_json::json!({"type": "section", "text": plain("Lunch?"), "accessory": menu})
    }

    #[test]
    fn the_options_of_a_menu_can_be_chosen_with_the_element_ids() {
        let menu = menu_of(question(finish_menu()));
        assert_eq!(menu.len(), 1);
        assert_eq!(menu[0].text, "Finish the poll");
        let press = &menu[0].press;
        assert_eq!(press.app_id, "poll-app");
        assert_eq!(press.block_id, "b-0");
        assert_eq!(press.action_id, "finish");
        assert_eq!(press.value, serde_json::json!("finish"));
    }

    #[test]
    fn a_menu_keeps_its_mark_and_has_no_press_of_its_own() {
        let blocks = blocks_of(serde_json::json!([question(finish_menu())]));
        match &blocks[0] {
            AppBlock::Text {
                action: Some(action),
                ..
            } => {
                assert_eq!(action.label, "...");
                assert!(action.press.is_none());
            }
            _ => panic!("a text with a menu"),
        }
    }

    #[test]
    fn menu_options_that_cannot_be_sent_are_skipped() {
        let mut menu = finish_menu();
        menu["options"] = serde_json::json!([
            {"text": plain("Link"), "value": "x", "url": "https://example.com"},
            {"text": plain("No value")},
            {"text": plain("Number"), "value": 3},
            {"value": "no-text"},
            {"text": plain("Fine"), "value": "ok"},
        ]);
        let options = menu_of(question(menu));
        assert_eq!(options.len(), 1);
        assert_eq!(options[0].text, "Fine");
    }

    #[test]
    fn a_menu_with_a_confirm_dialog_a_missing_id_or_a_hostile_app_id_gives_no_options() {
        let mut with_confirm = finish_menu();
        with_confirm["confirm"] = serde_json::json!({"title": plain("Sure?")});
        assert!(menu_of(question(with_confirm)).is_empty());
        for key in ["appId", "blockId", "actionId"] {
            let mut menu = finish_menu();
            menu.as_object_mut().unwrap().remove(key);
            assert!(menu_of(question(menu)).is_empty(), "{key}");
        }
        let mut hostile = finish_menu();
        hostile["appId"] = serde_json::json!("../x");
        assert!(menu_of(question(hostile)).is_empty());
    }

    #[test]
    fn the_menu_ids_may_sit_on_the_block() {
        let mut menu = finish_menu();
        let map = menu.as_object_mut().unwrap();
        map.remove("appId");
        map.remove("blockId");
        let mut section = question(menu);
        section["appId"] = serde_json::json!("poll-app");
        section["blockId"] = serde_json::json!("b-7");
        let options = menu_of(section);
        assert_eq!(options[0].press.block_id, "b-7");
    }
}
