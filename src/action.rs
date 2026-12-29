//! The single `Action` enum of the Elm/TEA architecture.
//!
//! Unit variants are keymap-bindable. `Key`, `Resize`, `Clock`, `Paste` and the `*Loaded`
//! variants are event Actions that no keymap row may bind.
//!
//! `Action` carries typed, pasted and message text, so its `Debug` is written by hand and never
//! derived (T-01-03).

use crate::data::{Folder, Message, Room, RoomId, Status, UnreadUpdate};
use crossterm::event::KeyEvent;

#[derive(Clone, PartialEq)]
pub enum Action {
    MoveDown,
    MoveUp,
    MoveLeft,
    MoveRight,
    GotoTop,
    GotoBottom,
    HalfPageDown,
    HalfPageUp,
    Select,
    ToggleFold,
    FocusLeft,
    FocusDown,
    FocusRight,
    /// Cycle focus forward through the sidebar and the messages pane, skipping the input bar
    /// (vim-extras `<Tab>`, D-14).
    FocusNext,
    /// Cycle focus backward, the reverse of `FocusNext` (vim-extras `<S-Tab>`, D-14).
    FocusPrev,
    EnterCommand,
    Cancel,
    /// Enter Insert mode on the input bar (`i`, `a`, `o`).
    EnterInsert,
    InsertChar(char),
    DeleteBack,
    InsertNewline,
    DeleteWordBack,
    DeleteForward,
    DeleteWordForward,
    CursorWordLeft,
    CursorWordRight,
    DeleteToLineStart,
    CursorLeft,
    CursorRight,
    CursorUp,
    CursorDown,
    CursorHome,
    CursorEnd,
    /// Enter in Insert mode: send the draft to the open room (D-15).
    SubmitInput,
    /// Normal mode, messages pane focused, cursor on a `Failed` or `Unconfirmed` message of the open
    /// room: put it back in its room's queue under the same client id (D-06, D-07). Anything else
    /// is a silent no-op. Not a motion, so a count repeats it.
    RetrySend,
    /// Normal mode, messages pane focused, cursor on a `Failed` or `Unconfirmed` message of the open
    /// room: remove it from the room (D-06). Anything else is a silent no-op. Not a motion, so a
    /// count repeats it, each repetition re-reading the cursor message.
    DiscardSend,
    /// Normal mode, messages pane focused, cursor on one of the user's own plain-text server
    /// messages (see `app::edit::editable`): load its text into the input and start editing it.
    /// Anything else is a silent no-op.
    EditMessage,
    /// Normal mode, messages pane focused: on a `Failed` or `Unconfirmed` local row discard it
    /// (like `DiscardSend`); on one of the user's own server messages open the confirmation
    /// prompt of a delete. Anything else is a silent no-op. Not a motion, so a count repeats it,
    /// but an open prompt is never opened twice.
    DeleteMessage,
    /// Normal mode, messages pane focused, cursor on a message the server holds (`+`): open the
    /// reaction picker, to add a reaction or take one back. Anything else is a silent no-op, and a
    /// detached room or an unknown own username is refused with a status line.
    ReactMessage,
    /// Normal mode (`Ctrl-k`): open the room switcher, a search over the joined rooms that opens
    /// the chosen one. It changes neither the mode, the focus nor the open room.
    SwitchRoom,
    /// Normal mode, messages pane focused, cursor on a message that has reactions (`gr`): open the
    /// popup that lists who gave each one. Anything else is a silent no-op.
    ShowReactions,
    /// Normal mode, messages pane focused, cursor on a message that references a channel (`gc`):
    /// open the room it names, or a small picker when it names several. A room the user is not
    /// subscribed to gets a status notice and nothing else: the client never joins a room. Anything
    /// else is a silent no-op.
    OpenChannel,
    /// Normal mode, messages pane focused, cursor on a message with an image attachment (`gp`):
    /// open its first image at the largest size the terminal allows. A message with no image, an
    /// image that is not ready or a terminal without images gets a status notice.
    ShowImage,
    /// Normal mode, messages pane focused, cursor on a message with an image, video or audio
    /// attachment (`go`): download the first one to the cache and open it with the configured
    /// external program. A message with none gets a status notice.
    OpenAttachment,
    /// Normal mode, messages pane focused, cursor on a message with a link (`gx`): list the links of
    /// the message in a picker, and open the chosen one with the configured external program. A
    /// message with none gets a status notice.
    OpenLink,
    /// Choose a button of the app blocks of the message under the cursor and press it.
    AppAction,
    /// Normal mode, messages pane focused, cursor on a message with a video (`gv`): step that
    /// video's box (placeholder, poster, playing, back to the poster). Elsewhere a no-op.
    PlayVideo,
    /// Normal mode, messages pane focused, cursor on a message with a video (`gV`): play it in
    /// the fullscreen overlay, or expand the inline run that is already going. Elsewhere a no-op.
    PlayVideoFullscreen,
    /// Video player keys (the `[video]` table, only while a video plays or is paused): pause or
    /// resume.
    VideoPause,
    /// Player: seek 5 seconds back.
    VideoSeekBack,
    /// Player: seek 5 seconds forward.
    VideoSeekForward,
    /// Player: seek 30 seconds back.
    VideoSeekBackFar,
    /// Player: seek 30 seconds forward.
    VideoSeekForwardFar,
    /// Player: stop the video and give the keys back.
    VideoStop,
    /// Normal mode, messages pane focused (`gt`): open the thread of the message under the cursor
    /// in the thread pane. A message with no thread says so on the status line.
    OpenThread,
    /// Normal mode (`gT`): open the thread list of the open room, an overlay to find and open a
    /// thread. With no room open, or an encrypted one, the status line says why.
    ListThreads,
    /// Normal mode, messages or thread pane focused (`gR`): start a reply to the message under the
    /// cursor, opening its thread (empty when it has no replies yet).
    ReplyInThread,
    /// Normal mode, messages or thread pane focused (`gq`): quote the message under the cursor in
    /// the draft of that pane and start typing.
    QuoteMessage,
    /// Insert mode (`<C-q>`): drop the quote of the draft being written, keeping its text.
    CancelQuote,
    /// Normal mode (`gi`): show or hide the room info banner (topic, description, announcement)
    /// at the top of the message pane.
    ToggleRoomInfo,
    /// Read the system clipboard: an image becomes a chip in the draft, text is pasted as a paste
    /// (`clipboard-image-paste`). Asks for `Effect::ReadClipboard`.
    PasteClipboard,
    /// Insert mode (`<C-b>`), reply to a thread: toggle whether it is also shown in the channel.
    ToggleReplyToChannel,
    /// Normal mode, messages or thread pane focused (`gf`): follow the thread of the message under
    /// the cursor, or the open thread, or unfollow it when it is already followed.
    ToggleFollowThread,
    /// Close the thread pane (`Esc` with the pane focused; no default key otherwise).
    CloseThread,
    /// Open the help overlay (no default key; `?` then `?` or `:help`); while it is open, close it.
    ShowHelp,
    /// Open the context popup (`?`): the actions that apply to the selected object.
    ShowContext,
    /// Open the search prompt on the command row (`/`): find text in the open room.
    SearchStart,
    /// Jump to the next match toward older messages (`n`), loading older history if needed.
    SearchNext,
    /// Jump to the previous match, toward newer messages (`N`).
    SearchPrev,
    ExecuteCommand,
    /// Insert mode (`<C-o>`): open the file picker to attach files from disk to the draft
    /// (`file-attach`).
    AttachFile,
    Quit,
    /// A `:` command line bound in keymap.toml as `cmd:<command>`; produced only by the keymap.
    /// The text is user configuration, so `Debug` never prints it (T-02-12).
    RunCommand(String),
    /// A raw key event, resolved through the keymap by the reducer.
    Key(KeyEvent),
    Resize(u16, u16),
    /// Seconds since the Unix epoch, produced by the run loop (the reducer never reads a clock).
    Clock(i64),
    Paste(String),
    /// What `Effect::ReadClipboard` found. `Debug` prints sizes only.
    ClipboardRead(Result<crate::clipboard::Clip, crate::clipboard::ClipboardError>),
    RoomsLoaded(Vec<Room>),
    FoldersLoaded(Vec<Folder>),
    MessagesLoaded(RoomId, Vec<Message>),
    /// The user's own username from `GET /api/v1/me` (D-17). Its `Debug` never prints it.
    MeLoaded(String),
    /// The user's own id from the same answer, to tell their follows from the others'. Its `Debug`
    /// never prints it.
    OwnIdLoaded(String),
    /// The wait before the open room is marked read is over (the loop's timer fired).
    MarkReadDue,
    /// The server marked `room` read.
    MarkReadDone {
        room: RoomId,
    },
    /// The wait before the open thread is marked read is over (the loop's second timer fired).
    MarkThreadReadDue,
    /// The server marked thread `parent_id` of `room` read.
    MarkThreadReadDone {
        room: RoomId,
        parent_id: String,
    },
    /// The room load failed; the error is a fixed kind with no payload text.
    LoadFailed(crate::api::ApiError),
    /// A page of history arrived, oldest first. `oldest_ts` is the raw server timestamp of its
    /// oldest message; `older` is true for a page requested by scrolling back.
    HistoryLoaded {
        room: RoomId,
        messages: Vec<Message>,
        oldest_ts: Option<String>,
        older: bool,
    },
    /// A page of server search results arrived, newest first. `offset` is where the page started
    /// (0 for the first page); `search_id` tells which `:search` asked for it.
    SearchPage {
        room: RoomId,
        search_id: u64,
        offset: u32,
        result: Result<crate::api::SearchHits, crate::api::ApiError>,
    },
    /// The history around a search result arrived. `context_id` tells which open request asked
    /// for it; a stale one is dropped.
    ContextLoaded {
        room: RoomId,
        context_id: u64,
        window: crate::api::ContextWindow,
    },
    /// A page of messages after the newest one of a detached room arrived (`newer_id` tells which
    /// request asked for it; a stale one is dropped).
    NewerLoaded {
        room: RoomId,
        newer_id: u64,
        page: crate::api::NewerPage,
    },
    /// A forward page failed; the error is a fixed kind with no payload text.
    NewerFailed {
        room: RoomId,
        newer_id: u64,
        error: crate::api::ApiError,
    },
    /// A context request failed; the error is a fixed kind with no payload text.
    ContextFailed {
        room: RoomId,
        context_id: u64,
        error: crate::api::ApiError,
    },
    /// A page of a thread's replies arrived, oldest first, for the thread `parent_id` of `room`.
    /// `offset` is where the page started; `parent` is the parent message when the request had to
    /// fetch it (it was not held by the main flow).
    ThreadLoaded {
        room: RoomId,
        parent_id: String,
        offset: u32,
        parent: Option<Message>,
        page: crate::api::ThreadPage,
    },
    /// A page of the thread list of `room` arrived (or failed), for the query `generation`. An
    /// answer for an older query is dropped.
    ThreadListPage {
        room: RoomId,
        generation: u64,
        offset: u32,
        result: Result<crate::api::ThreadListPage, crate::api::ApiError>,
    },
    /// The typing delay of the thread list ran out: send the search request.
    ThreadListSearchDue,
    /// The parent of the thread chosen in the thread list arrived, or could not be fetched.
    ThreadListParent {
        room: RoomId,
        parent_id: String,
        result: Result<Message, crate::api::ApiError>,
    },
    /// A thread request failed; the error is a fixed kind with no payload text.
    ThreadLoadFailed {
        room: RoomId,
        parent_id: String,
        offset: u32,
        error: crate::api::ApiError,
    },
    /// A history request failed; the error is a fixed kind with no payload text.
    HistoryFailed {
        room: RoomId,
        older: bool,
        error: crate::api::ApiError,
    },
    /// The server accepted a sent message and answered with its stored copy. `id` is the client
    /// id the message was sent under; the reducer applies the answer by `room` and `id`, never by
    /// the current room.
    MessageSent {
        room: RoomId,
        id: String,
        message: Message,
    },
    /// A send failed; the error is a fixed kind with no payload text. Applied by `room` and `id`
    /// like `MessageSent`.
    SendFailed {
        room: RoomId,
        id: String,
        error: crate::api::ApiError,
    },
    /// The server accepted an edit of message `id` of `room` and answered with the stored copy.
    /// Applied by `room` and `id`, never by the current room.
    EditDone {
        room: RoomId,
        id: String,
        message: Message,
    },
    /// An edit failed; the error is a fixed kind with no payload text.
    EditFailed {
        room: RoomId,
        id: String,
        error: crate::api::ApiError,
    },
    /// The server accepted the delete of message `id` of `room`.
    DeleteDone {
        room: RoomId,
        id: String,
    },
    /// A delete failed; the error is a fixed kind with no payload text.
    DeleteFailed {
        room: RoomId,
        id: String,
        error: crate::api::ApiError,
    },
    /// The answer to `Effect::BlockAction`: the server took the press or it failed with a fixed
    /// kind. The new state of the message arrives through the realtime update.
    BlockActionDone(Result<(), crate::api::ApiError>),
    /// A reaction could not be sent; the error is a fixed kind with no payload text. A reaction
    /// that was sent produces no action: the server streams the reacted message back.
    ReactFailed {
        error: crate::api::ApiError,
    },
    /// The server accepted a follow (`follow`) or unfollow of thread `parent_id` of `room`.
    FollowDone {
        room: RoomId,
        parent_id: String,
        follow: bool,
    },
    /// A follow or unfollow request failed; the error is a fixed kind with no payload text.
    FollowFailed {
        follow: bool,
        error: crate::api::ApiError,
    },
    /// The members of a room arrived (`Effect::LoadMembers`). Private: the names are never printed.
    MembersLoaded {
        room: RoomId,
        members: Vec<crate::data::Member>,
    },
    /// The members of a room could not be had; the mention box offers the people of the history.
    MembersFailed {
        room: RoomId,
    },
    /// The server's custom emojis arrived (`Effect::LoadCustomEmojis`).
    CustomEmojisLoaded(Vec<crate::data::CustomEmoji>),
    /// The custom emojis could not be fetched; the picker goes on without them.
    CustomEmojisFailed,
    /// The room's topic, description and announcement arrived (`Effect::LoadRoomInfo`).
    RoomInfoLoaded {
        room: RoomId,
        info: crate::data::RoomInfo,
    },
    /// The server's own address arrived (`Effect::LoadSiteUrl`).
    SiteUrlLoaded(String),
    /// The server's own address could not be had; quoting says so and asks again next time.
    SiteUrlFailed,
    /// The emoji box's state file was read (`Effect::LoadRecents`): empty when it was missing or
    /// unusable.
    RecentsLoaded(crate::app::emoji_recents::Recents),
    /// The room info banner's saved flag was read (`Effect::LoadRoomInfoFlag`): `false` when the
    /// file was missing or unusable.
    RoomInfoFlagLoaded(bool),
    /// `config.toml` was written with one setting changed (`Effect::SaveSetting`): the settings
    /// the new file gives, or why nothing was written. The text holds a key and a validator
    /// message, never a line of the file.
    /// `keymap.toml` changed, or a preset change needs the keymap built again
    /// (`Effect::SaveKeymapEdit`, `Effect::SaveSetting` of `keymap_preset`): the text of the file
    /// now (`None` when there is no file) or why nothing changed. The text is key notation and
    /// action names, never message text.
    KeymapSaved {
        result: Result<Option<String>, String>,
    },
    SettingSaved {
        key: &'static str,
        result: Result<Box<crate::config::Settings>, String>,
    },
    /// A config file changed on disk and stayed quiet for the debounce time (the file watcher).
    /// Starts a reload when `auto_reload` is on.
    ConfigFilesChanged,
    /// The files were read again and are valid (`Effect::ReloadConfig`). Carries no connection.
    ConfigReloaded(Box<crate::config::Reloaded>),
    /// The files were read again and are not valid: nothing was changed. The text is the
    /// loader's own (file, position, key, message), never a line of a file.
    ConfigReloadFailed(crate::config::ReloadFailure),
    /// The image of a custom emoji was fetched and decoded (`Effect::FetchEmojiImage`).
    EmojiImageReady {
        emoji: crate::effect::EmojiRef,
        image: crate::emoji_image::Rgba,
    },
    /// The image of a custom emoji could not be fetched or decoded. Final for the session.
    EmojiImageFailed(crate::effect::EmojiRef),
    /// An attachment image was fetched and decoded for its inline box
    /// (`Effect::FetchAttachmentImage`).
    AttachmentImageReady {
        image: crate::effect::AttachmentRef,
        decoded: crate::emoji_image::Rgba,
    },
    /// An attachment image could not be fetched or decoded. Final for the session.
    AttachmentImageFailed(crate::effect::AttachmentRef),
    /// An attachment image was read from the cache and decoded for the full-size view
    /// (`Effect::LoadAttachmentView`).
    AttachmentViewReady {
        image: crate::effect::AttachmentRef,
        decoded: crate::emoji_image::Rgba,
    },
    /// The full-size image could not be read from the cache or decoded; the view keeps the
    /// smaller image it already has.
    AttachmentViewFailed(crate::effect::AttachmentRef),
    /// An attachment is on disk, downloaded or already there (`Effect::DownloadAttachment`).
    AttachmentDownloaded {
        download: crate::effect::DownloadRef,
        file: std::path::PathBuf,
    },
    /// An attachment could not be downloaded.
    AttachmentDownloadFailed {
        download: crate::effect::DownloadRef,
        error: crate::api::DownloadError,
    },
    /// A video's poster is ready (`Effect::LoadVideoPoster`).
    VideoPosterReady {
        video: crate::effect::VideoRef,
        decoded: crate::emoji_image::Rgba,
    },
    /// A video's poster could not be made; the kind is fixed text. Final for the session.
    VideoPosterFailed {
        video: crate::effect::VideoRef,
        error: crate::video::VideoError,
    },
    /// A playback run was started (`Effect::StartVideo`): its token ends it, and `duration` is the
    /// video's length when the probe could read it (always `None` for a run that did not probe).
    VideoStarted {
        generation: u64,
        duration: Option<std::time::Duration>,
        handle: crate::video::PlaybackToken,
    },
    /// A playback run could not be started; the kind is fixed text.
    VideoStartFailed {
        generation: u64,
        error: crate::video::VideoError,
    },
    /// The player read a frame: `generation` names the run (a seek starts a new one), `index` is
    /// its number in the run and `pixels` is one RGBA frame of the poster's size. Its `Debug`
    /// never prints the pixels.
    VideoFrame {
        generation: u64,
        index: u64,
        pixels: std::sync::Arc<[u8]>,
    },
    /// The player's run ended: the stream is over (or its program died).
    VideoEnded {
        generation: u64,
    },
    /// The external program was started (`Ok`), could not be, or failed at once
    /// (`Effect::OpenFile`).
    AttachmentOpened(Result<(), crate::effect::OpenError>),
    /// The program of a link was started (`Ok`), could not be, or failed at once
    /// (`Effect::OpenUrl`).
    LinkOpened(Result<(), crate::effect::OpenError>),
    /// What the system's file chooser answered (`Effect::ChooseFiles`): the paths picked (none
    /// when cancelled), or why there was no answer. `Debug` prints a count, never a path.
    FilesChosen(Result<Vec<std::path::PathBuf>, crate::attach::ChooseError>),
    /// The realtime connection is live (logged in and subscribed). Produced only by the realtime
    /// task. The reducer decides from `App.rt_seen_live` whether it is a reconnect.
    RtConnected,
    /// The realtime connection dropped and the task is about to retry.
    RtDisconnected,
    /// The server rejected the realtime login; the task stops retrying until `:reconnect`.
    RtRejected,
    /// A new message arrived on the realtime stream, already mapped (sanitizing and the
    /// encrypted-message rule included). Its `Debug` never prints the body.
    RtMessage(Message),
    /// The statuses the server gave (the answer to the presence request), as `(username,
    /// status)`, `None` for a status word the client does not know. `complete` says the list holds
    /// every user that is present, so a user it does not name is offline. Its `Debug` shows only
    /// the count.
    PresenceLoaded {
        users: Vec<(String, Option<Status>)>,
        complete: bool,
    },
    /// The server reported a new status for one user (the realtime stream). Its `Debug` shows nothing of the user or the status.
    PresenceChanged {
        username: String,
        status: Status,
    },
    /// The terminal gained (`true`) or lost focus.
    Focus(bool),
    /// A desktop notification could not be shown.
    NotifyFailed,
    /// The server reported a change to the user's subscription to `room`: what it now says about unread (alert, counts, mentions).
    RtSubscription {
        room: RoomId,
        update: UnreadUpdate,
    },
    /// A message of `room` was deleted (`stream-notify-room` `<rid>/deleteMessage`). The payload
    /// has only the id, so there is no text to print.
    /// Someone started or stopped typing in `room`, or in its thread `thread`. `Debug` never
    /// prints the name.
    RtTyping {
        room: RoomId,
        thread: Option<String>,
        name: String,
        typing: bool,
    },
    /// The name the server expects in this user's own typing notices.
    TypingName(String),
    RtDeleted {
        room: RoomId,
        id: String,
    },
    /// The pending key sequence timed out; produced by the run loop's deadline, never by a key.
    KeyTimeout,
    /// An action with a typed count prefix (`5j`), produced by the reducer from the matcher.
    Counted(u32, Box<Action>),
}

impl Action {
    /// True for the motions that the per-pane router handles and that accept a count as a jump.
    pub fn is_motion(&self) -> bool {
        matches!(
            self,
            Action::MoveDown
                | Action::MoveUp
                | Action::MoveLeft
                | Action::MoveRight
                | Action::GotoTop
                | Action::GotoBottom
                | Action::HalfPageDown
                | Action::HalfPageUp
                | Action::Select
                | Action::ToggleFold
        )
    }
}

/// Redacting `Debug`: never prints typed characters, pasted text or message text. The match is
/// exhaustive on purpose, so every variant a later plan adds must choose how it prints.
impl std::fmt::Debug for Action {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Action::MoveDown => write!(f, "MoveDown"),
            Action::MoveUp => write!(f, "MoveUp"),
            Action::MoveLeft => write!(f, "MoveLeft"),
            Action::MoveRight => write!(f, "MoveRight"),
            Action::GotoTop => write!(f, "GotoTop"),
            Action::GotoBottom => write!(f, "GotoBottom"),
            Action::HalfPageDown => write!(f, "HalfPageDown"),
            Action::HalfPageUp => write!(f, "HalfPageUp"),
            Action::Select => write!(f, "Select"),
            Action::ToggleFold => write!(f, "ToggleFold"),
            Action::FocusLeft => write!(f, "FocusLeft"),
            Action::FocusDown => write!(f, "FocusDown"),
            Action::FocusRight => write!(f, "FocusRight"),
            Action::FocusNext => write!(f, "FocusNext"),
            Action::FocusPrev => write!(f, "FocusPrev"),
            Action::EnterCommand => write!(f, "EnterCommand"),
            Action::Cancel => write!(f, "Cancel"),
            Action::EnterInsert => write!(f, "EnterInsert"),
            Action::InsertChar(_) => write!(f, "InsertChar(..)"),
            Action::DeleteBack => write!(f, "DeleteBack"),
            Action::InsertNewline => write!(f, "InsertNewline"),
            Action::DeleteWordBack => write!(f, "DeleteWordBack"),
            Action::DeleteForward => write!(f, "DeleteForward"),
            Action::DeleteWordForward => write!(f, "DeleteWordForward"),
            Action::CursorWordLeft => write!(f, "CursorWordLeft"),
            Action::CursorWordRight => write!(f, "CursorWordRight"),
            Action::DeleteToLineStart => write!(f, "DeleteToLineStart"),
            Action::CursorLeft => write!(f, "CursorLeft"),
            Action::CursorRight => write!(f, "CursorRight"),
            Action::CursorUp => write!(f, "CursorUp"),
            Action::CursorDown => write!(f, "CursorDown"),
            Action::CursorHome => write!(f, "CursorHome"),
            Action::CursorEnd => write!(f, "CursorEnd"),
            Action::SubmitInput => write!(f, "SubmitInput"),
            Action::RetrySend => write!(f, "RetrySend"),
            Action::DiscardSend => write!(f, "DiscardSend"),
            Action::EditMessage => write!(f, "EditMessage"),
            Action::DeleteMessage => write!(f, "DeleteMessage"),
            Action::ShowReactions => write!(f, "ShowReactions"),
            Action::OpenChannel => write!(f, "OpenChannel"),
            Action::ShowImage => write!(f, "ShowImage"),
            Action::OpenAttachment => write!(f, "OpenAttachment"),
            Action::OpenLink => write!(f, "OpenLink"),
            Action::AppAction => write!(f, "AppAction"),
            Action::PlayVideo => write!(f, "PlayVideo"),
            Action::PlayVideoFullscreen => write!(f, "PlayVideoFullscreen"),
            Action::VideoPause => write!(f, "VideoPause"),
            Action::VideoSeekBack => write!(f, "VideoSeekBack"),
            Action::VideoSeekForward => write!(f, "VideoSeekForward"),
            Action::VideoSeekBackFar => write!(f, "VideoSeekBackFar"),
            Action::VideoSeekForwardFar => write!(f, "VideoSeekForwardFar"),
            Action::VideoStop => write!(f, "VideoStop"),
            Action::ReactMessage => write!(f, "ReactMessage"),
            Action::SwitchRoom => write!(f, "SwitchRoom"),
            Action::OpenThread => write!(f, "OpenThread"),
            Action::ListThreads => write!(f, "ListThreads"),
            Action::ThreadListSearchDue => write!(f, "ThreadListSearchDue"),
            Action::ThreadListPage {
                room,
                generation,
                offset,
                result,
            } => write!(
                f,
                "ThreadListPage({room:?}, gen={generation}, offset={offset}, {result:?})"
            ),
            Action::ThreadListParent {
                room,
                parent_id,
                result,
            } => write!(
                f,
                "ThreadListParent({room:?}, {parent_id}, {})",
                if result.is_ok() { "ok" } else { "err" }
            ),
            Action::ReplyInThread => write!(f, "ReplyInThread"),
            Action::QuoteMessage => write!(f, "QuoteMessage"),
            Action::CancelQuote => write!(f, "CancelQuote"),
            Action::ToggleRoomInfo => write!(f, "ToggleRoomInfo"),
            Action::PasteClipboard => write!(f, "PasteClipboard"),
            Action::ToggleReplyToChannel => write!(f, "ToggleReplyToChannel"),
            Action::CloseThread => write!(f, "CloseThread"),
            Action::ShowHelp => write!(f, "ShowHelp"),
            Action::ShowContext => write!(f, "ShowContext"),
            Action::SearchStart => write!(f, "SearchStart"),
            Action::SearchNext => write!(f, "SearchNext"),
            Action::SearchPrev => write!(f, "SearchPrev"),
            Action::ExecuteCommand => write!(f, "ExecuteCommand"),
            Action::AttachFile => write!(f, "AttachFile"),
            Action::Quit => write!(f, "Quit"),
            Action::RunCommand(_) => write!(f, "RunCommand(..)"),
            Action::Key(_) => write!(f, "Key(..)"),
            Action::Resize(w, h) => write!(f, "Resize({w}, {h})"),
            Action::Clock(secs) => write!(f, "Clock({secs})"),
            Action::Paste(text) => write!(f, "Paste(<{} bytes>)", text.len()),
            Action::ClipboardRead(read) => write!(f, "ClipboardRead({read:?})"),
            Action::RoomsLoaded(rooms) => write!(f, "RoomsLoaded(<{} rooms>)", rooms.len()),
            Action::FoldersLoaded(folders) => {
                write!(f, "FoldersLoaded(<{} folders>)", folders.len())
            }
            Action::MessagesLoaded(room_id, messages) => {
                write!(
                    f,
                    "MessagesLoaded({:?}, <{} messages>)",
                    room_id,
                    messages.len()
                )
            }
            Action::MeLoaded(_) => write!(f, "MeLoaded(..)"),
            Action::OwnIdLoaded(_) => write!(f, "OwnIdLoaded(..)"),
            Action::ToggleFollowThread => write!(f, "ToggleFollowThread"),
            Action::FollowDone { follow, .. } => write!(f, "FollowDone({follow})"),
            Action::FollowFailed { follow, error } => {
                write!(f, "FollowFailed({follow}, {error:?})")
            }
            Action::MarkReadDue => write!(f, "MarkReadDue"),
            Action::MarkReadDone { room } => write!(f, "MarkReadDone({room:?})"),
            Action::MarkThreadReadDue => write!(f, "MarkThreadReadDue"),
            Action::MarkThreadReadDone { room, .. } => {
                write!(f, "MarkThreadReadDone({room:?})")
            }
            Action::LoadFailed(err) => write!(f, "LoadFailed({err:?})"),
            Action::HistoryLoaded {
                room,
                messages,
                older,
                ..
            } => write!(
                f,
                "HistoryLoaded({:?}, <{} messages>, older={older})",
                room,
                messages.len()
            ),
            Action::SearchPage {
                room,
                search_id,
                offset,
                result,
            } => match result {
                Ok(found) => write!(
                    f,
                    "SearchPage({room:?}, #{search_id}, offset={offset}, <{} messages>)",
                    found.messages.len()
                ),
                Err(error) => write!(
                    f,
                    "SearchPage({room:?}, #{search_id}, offset={offset}, {error:?})"
                ),
            },
            Action::ContextLoaded {
                room,
                context_id,
                window,
            } => write!(f, "ContextLoaded({room:?}, #{context_id}, {window:?})"),
            Action::NewerLoaded {
                room,
                newer_id,
                page,
            } => write!(f, "NewerLoaded({room:?}, #{newer_id}, {page:?})"),
            Action::NewerFailed {
                room,
                newer_id,
                error,
            } => write!(f, "NewerFailed({room:?}, #{newer_id}, {error:?})"),
            Action::ContextFailed {
                room,
                context_id,
                error,
            } => write!(f, "ContextFailed({room:?}, #{context_id}, {error:?})"),
            Action::ThreadLoaded {
                room,
                parent_id,
                offset,
                page,
                ..
            } => write!(
                f,
                "ThreadLoaded({room:?}, {parent_id}, offset={offset}, {page:?})"
            ),
            Action::ThreadLoadFailed {
                room,
                parent_id,
                offset,
                error,
            } => write!(
                f,
                "ThreadLoadFailed({room:?}, {parent_id}, offset={offset}, {error:?})"
            ),
            Action::HistoryFailed { room, older, error } => {
                write!(f, "HistoryFailed({room:?}, older={older}, {error:?})")
            }
            Action::MessageSent { room, id, .. } => write!(f, "MessageSent({room:?}, {id})"),
            Action::SendFailed { room, id, error } => {
                write!(f, "SendFailed({room:?}, {id}, {error:?})")
            }
            Action::EditDone { room, id, .. } => write!(f, "EditDone({room:?}, {id})"),
            Action::EditFailed { room, id, error } => {
                write!(f, "EditFailed({room:?}, {id}, {error:?})")
            }
            Action::DeleteDone { room, id } => write!(f, "DeleteDone({room:?}, {id})"),
            Action::DeleteFailed { room, id, error } => {
                write!(f, "DeleteFailed({room:?}, {id}, {error:?})")
            }
            Action::BlockActionDone(result) => write!(f, "BlockActionDone({result:?})"),
            Action::ReactFailed { error } => write!(f, "ReactFailed({error:?})"),
            Action::MembersLoaded { room, members } => {
                write!(f, "MembersLoaded({room:?}, <{}>)", members.len())
            }
            Action::MembersFailed { room } => write!(f, "MembersFailed({room:?})"),
            Action::CustomEmojisLoaded(list) => write!(f, "CustomEmojisLoaded(<{}>)", list.len()),
            Action::CustomEmojisFailed => write!(f, "CustomEmojisFailed"),
            Action::RoomInfoLoaded { room, info } => {
                write!(f, "RoomInfoLoaded({room:?}, {info:?})")
            }
            Action::SiteUrlLoaded(url) => write!(f, "SiteUrlLoaded(<{}> bytes)", url.len()),
            Action::SiteUrlFailed => write!(f, "SiteUrlFailed"),
            Action::RecentsLoaded(recents) => write!(f, "RecentsLoaded({recents:?})"),
            Action::RoomInfoFlagLoaded(on) => write!(f, "RoomInfoFlagLoaded({on})"),
            Action::KeymapSaved { result } => {
                write!(f, "KeymapSaved(ok: {})", result.is_ok())
            }
            Action::SettingSaved { key, result } => {
                write!(f, "SettingSaved({key}, ok: {})", result.is_ok())
            }
            Action::ConfigFilesChanged => write!(f, "ConfigFilesChanged"),
            Action::ConfigReloaded(_) => write!(f, "ConfigReloaded"),
            Action::ConfigReloadFailed(failure) => {
                write!(f, "ConfigReloadFailed(+{} more)", failure.more)
            }
            Action::EmojiImageReady { emoji, image } => {
                write!(f, "EmojiImageReady({emoji:?}, {image:?})")
            }
            Action::EmojiImageFailed(emoji) => write!(f, "EmojiImageFailed({emoji:?})"),
            Action::AttachmentImageReady { image, decoded } => {
                write!(f, "AttachmentImageReady({image:?}, {decoded:?})")
            }
            Action::AttachmentImageFailed(image) => {
                write!(f, "AttachmentImageFailed({image:?})")
            }
            Action::AttachmentViewReady { image, decoded } => {
                write!(f, "AttachmentViewReady({image:?}, {decoded:?})")
            }
            Action::AttachmentViewFailed(image) => write!(f, "AttachmentViewFailed({image:?})"),
            // The file is a path built from a hash, and the outcome is fixed text; the download
            // reference prints lengths only.
            Action::AttachmentDownloaded { download, file } => write!(
                f,
                "AttachmentDownloaded({download:?}, <{}> bytes)",
                file.as_os_str().len()
            ),
            Action::AttachmentDownloadFailed { download, error } => {
                write!(f, "AttachmentDownloadFailed({download:?}, {error:?})")
            }
            Action::AttachmentOpened(result) => write!(f, "AttachmentOpened({result:?})"),
            Action::LinkOpened(result) => write!(f, "LinkOpened({result:?})"),
            Action::FilesChosen(Ok(paths)) => write!(f, "FilesChosen(<{}> paths)", paths.len()),
            Action::FilesChosen(Err(why)) => write!(f, "FilesChosen({why:?})"),
            Action::VideoPosterReady { video, decoded } => {
                write!(f, "VideoPosterReady({video:?}, {decoded:?})")
            }
            Action::VideoPosterFailed { video, error } => {
                write!(f, "VideoPosterFailed({video:?}, {error:?})")
            }
            Action::VideoFrame {
                generation,
                index,
                pixels,
            } => write!(
                f,
                "VideoFrame({generation}, {index}, <{}> bytes)",
                pixels.len()
            ),
            Action::VideoEnded { generation } => write!(f, "VideoEnded({generation})"),
            Action::VideoStarted {
                generation,
                duration,
                handle,
            } => write!(f, "VideoStarted({generation}, {duration:?}, {handle:?})"),
            Action::VideoStartFailed { generation, error } => {
                write!(f, "VideoStartFailed({generation}, {error:?})")
            }
            Action::RtConnected => write!(f, "RtConnected"),
            Action::RtDisconnected => write!(f, "RtDisconnected"),
            Action::RtRejected => write!(f, "RtRejected"),
            Action::RtMessage(message) => write!(f, "RtMessage({message:?})"),
            Action::PresenceLoaded { users, .. } => {
                write!(f, "PresenceLoaded(<{} users>)", users.len())
            }
            Action::PresenceChanged { .. } => write!(f, "PresenceChanged(..)"),
            Action::Focus(on) => write!(f, "Focus({on})"),
            Action::NotifyFailed => write!(f, "NotifyFailed"),
            Action::RtSubscription { room, update } => {
                write!(f, "RtSubscription({room:?}, {update:?})")
            }
            Action::RtTyping { room, typing, .. } => write!(f, "RtTyping({room:?}, {typing})"),
            Action::TypingName(_) => write!(f, "TypingName(..)"),
            Action::RtDeleted { room, id } => write!(f, "RtDeleted({room:?}, {id})"),
            Action::KeyTimeout => write!(f, "KeyTimeout"),
            Action::Counted(n, inner) => write!(f, "Counted({n}, {inner:?})"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::{MessageKind, SendState};
    use crossterm::event::{KeyCode, KeyModifiers};

    #[test]
    fn debug_redacts() {
        let paste = format!("{:?}", Action::Paste("SENTINEL-PASTE-91c2".to_string()));
        assert!(!paste.contains("SENTINEL-PASTE-91c2"));

        let image = crate::clipboard::ClipboardImage {
            kind: crate::clipboard::ImageKind::Png,
            bytes: std::sync::Arc::from(&b"SENTINEL-IMAGE-5e1a"[..]),
        };
        let read = format!(
            "{:?}",
            Action::ClipboardRead(Ok(crate::clipboard::Clip::Image(image)))
        );
        assert!(!read.contains("SENTINEL-IMAGE-5e1a"));
        let read = format!(
            "{:?}",
            Action::ClipboardRead(Ok(crate::clipboard::Clip::Text("SENTINEL-CLIP-77".into())))
        );
        assert!(!read.contains("SENTINEL-CLIP-77"));

        let insert = format!("{:?}", Action::InsertChar('Z'));
        assert!(!insert.contains('Z'));
        let key = format!(
            "{:?}",
            Action::Key(KeyEvent::new(KeyCode::Char('Z'), KeyModifiers::NONE))
        );
        assert!(!key.contains('Z'));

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
            author: "alice".to_string(),
            ts: 0,
            body: "SENTINEL-BODY-7f3a".to_string(),
            kind: MessageKind::Normal,
            send: SendState::Sent,
        };
        let loaded = format!(
            "{:?}",
            Action::MessagesLoaded(RoomId("general".to_string()), vec![message])
        );
        assert!(!loaded.contains("SENTINEL-BODY-7f3a"));
        assert!(loaded.contains("general"));
        assert!(loaded.contains('1'));

        assert!(format!("{:?}", Action::Clock(42)).contains("42"));

        let run = format!("{:?}", Action::RunCommand("SENTINEL-CMD-5e2a".to_string()));
        assert!(!run.contains("SENTINEL-CMD-5e2a"));
        assert_eq!(run, "RunCommand(..)");

        let me = format!("{:?}", Action::MeLoaded("SENTINEL-AUTHOR-2b9d".to_string()));
        assert!(!me.contains("SENTINEL-AUTHOR-2b9d"), "{me}");
        assert_eq!(me, "MeLoaded(..)");

        let failed = format!(
            "{:?}",
            Action::LoadFailed(crate::api::ApiError::Server(502))
        );
        assert_eq!(failed, "LoadFailed(Server(502))");

        let history = Action::HistoryLoaded {
            room: RoomId("r-general".to_string()),
            messages: vec![Message {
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
                id: "m1".to_string(),
                room_id: RoomId("r-general".to_string()),
                author: "alice".to_string(),
                ts: 0,
                body: "SENTINEL-BODY-7f3a".to_string(),
                kind: MessageKind::Normal,
                send: SendState::Sent,
            }],
            oldest_ts: Some("2026-11-16T09:59:00.000Z".to_string()),
            older: false,
        };
        let shown = format!("{history:?}");
        assert!(!shown.contains("SENTINEL-BODY-7f3a"), "{shown}");
        assert!(!shown.contains("2026-11-16"), "{shown}");
        assert_eq!(
            shown,
            "HistoryLoaded(RoomId(\"r-general\"), <1 messages>, older=false)"
        );
        let failed = format!(
            "{:?}",
            Action::HistoryFailed {
                room: RoomId("r-general".to_string()),
                older: true,
                error: crate::api::ApiError::Timeout,
            }
        );
        assert_eq!(
            failed,
            "HistoryFailed(RoomId(\"r-general\"), older=true, Timeout)"
        );

        let sent = Action::MessageSent {
            room: RoomId("r-general".to_string()),
            id: "rt-test-1".to_string(),
            message: Message {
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
                id: "rt-test-1".to_string(),
                room_id: RoomId("r-general".to_string()),
                author: "smoke".to_string(),
                ts: 0,
                body: "SENTINEL-BODY-7f3a".to_string(),
                send: SendState::Sent,
                kind: MessageKind::Normal,
            },
        };
        let shown = format!("{sent:?}");
        assert!(!shown.contains("SENTINEL-BODY-7f3a"), "{shown}");
        assert_eq!(shown, "MessageSent(RoomId(\"r-general\"), rt-test-1)");
        let failed = Action::SendFailed {
            room: RoomId("r-general".to_string()),
            id: "rt-test-1".to_string(),
            error: crate::api::ApiError::Server(502),
        };
        assert_eq!(
            format!("{failed:?}"),
            "SendFailed(RoomId(\"r-general\"), rt-test-1, Server(502))"
        );
    }
}
