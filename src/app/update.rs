//! The pure reducer: the only function that changes `App`.
//!
//! Key bindings never live here; keys are resolved through `app.keymap` (D-07).

use crate::action::Action;
use crate::app::emoji::EmojiView;
use crate::app::input_buf::InputBuffer;
use crate::app::{
    App, ConnState, Focus, LOCAL_AUTHOR, MAX_CMDLINE, Mode, app_actions, attachments, channels,
    clipboard, command, edit, emoji, follow, help, history, image_view, jump, links, mention, open,
    presence, quote, react, reactions, read, realtime, results, room_info, search, send, sidebar,
    switcher, thread, thread_list, typing, video,
};
use crate::input::key::normalize;
use crate::input::matcher::{MAX_COUNT, Outcome};
use crate::ui::sanitize::sanitize_line;
use ratatui::layout::Size;

pub fn update(app: &mut App, action: Action) {
    // A frame changes only the player; measuring rows for every frame would be wasted work.
    let is_frame = matches!(action, Action::VideoFrame { .. });
    let before = typing::draft(app);
    reduce(app, action);
    typing::sync(app, before);
    // A live change can leave the reactions popup with nothing to show; it closes at once.
    reactions::close_if_stale(app);
    channels::close_if_stale(app);
    links::close_if_stale(app);
    app_actions::close_if_stale(app);
    image_view::close_if_stale(app);
    react::close_if_stale(app);
    mention::close_if_stale(app);
    switcher::refresh(app);
    // Whatever the action changed, the room on screen may now name a custom emoji not seen yet.
    emoji::request_images(app);
    attachments::request_images(app);
    image_view::sync(app);
    if !is_frame {
        video::sync(app);
    }
    // Quitting ends the video too, so nothing keeps running while the program exits.
    if app.should_quit {
        video::stop(app);
    }
}

fn reduce(app: &mut App, action: Action) {
    match action {
        Action::Key(ev) => {
            app.status_msg = None;
            let chord = normalize(ev);
            // A video that plays or is paused takes every key (see `app::video`).
            if app.video.is_some() {
                video::key(app, chord);
                return;
            }
            // An open search prompt takes every key before anything else (see `app::search`).
            if app.search_prompt.is_some() {
                search::prompt_key(app, chord);
                return;
            }
            // An open reaction picker takes every key, so letters are the search (see `app::react`).
            if app.emoji_box.is_some() {
                react::key(app, chord);
                return;
            }
            // An open mention box takes every key too (see `app::mention`).
            if app.mention_box.is_some() {
                mention::key(app, chord);
                return;
            }
            // An open channel picker takes every key (see `app::channels`).
            if app.channel_picker.is_some() {
                channels::key(app, chord);
                return;
            }
            // So does an open link picker (see `app::links`).
            if app.link_picker.is_some() {
                links::key(app, chord);
                return;
            }
            // So does an open button picker (see `app::app_actions`).
            if app.app_action_picker.is_some() {
                app_actions::key(app, chord);
                return;
            }
            // An open image view takes every key (see `app::image_view`).
            if app.image_view.is_some() {
                image_view::key(app, chord);
                return;
            }
            // An open file picker takes every key (see `app::file_picker`).
            if app.attach.picker.is_some() {
                crate::app::file_picker::key(app, chord);
                return;
            }
            // An open room switcher takes every key, so letters are the search (see
            // `app::switcher`).
            if app.switcher.is_some() {
                switcher::key(app, chord);
                return;
            }
            // The focused thread list takes its search line's keys and its fixed keys first; the
            // rest of its keys go through the keymap (see `app::thread_list`).
            if app.focus == Focus::ThreadList
                && app.mode == Mode::Normal
                && app.thread_list_shown()
                && thread_list::key(app, chord)
            {
                return;
            }
            // An open keymap page takes every key (see `app::keymap_page`).
            if app.keymap_page.is_some() {
                crate::app::keymap_page::key(app, chord);
                return;
            }
            // An open theme picker takes every key (see `app::theme_picker`).
            if app.theme_picker.is_some() {
                crate::app::theme_picker::key(app, chord);
                return;
            }
            // An open settings page takes every key (see `app::settings_page`).
            if app.settings_page.is_some() {
                crate::app::settings_page::key(app, chord);
                return;
            }
            // An open help overlay takes the keys next (see `app::help`).
            if app.help.is_some() {
                help_key(app, chord);
                return;
            }
            // An open context popup closes on any key and consumes it (see `app::context`).
            if app.context {
                context_key(app, chord);
                return;
            }
            // An open reactions popup closes on any key and consumes it (see `app::reactions`).
            if app.reactions_popup.is_some() {
                app.matcher.reset();
                app.reactions_popup = None;
                return;
            }
            // An open confirmation takes exactly this key, before any keymap lookup.
            if let Some(confirm) = app.confirm.take() {
                edit::on_confirm_key(app, confirm, chord);
                return;
            }
            // An open results list takes the Normal-mode keys (see `app::results`); the command
            // line, once opened with `:`, takes its own keys as usual.
            if app.results.is_some() && app.mode == Mode::Normal {
                results::key(app, chord);
                return;
            }
            let outcome = app.matcher.feed(app.keymap.trie(app.mode), app.mode, chord);
            dispatch(app, outcome);
        }
        Action::KeyTimeout => {
            // The pause that ends a recording on the keymap page.
            if app.keymap_page.is_some() {
                crate::app::keymap_page::on_timeout(app);
                return;
            }
            if app.search_prompt.is_some()
                || app.context
                || app.reactions_popup.is_some()
                || app.emoji_box.is_some()
                || app.mention_box.is_some()
                || app.switcher.is_some()
                || app.attach.picker.is_some()
                || app.channel_picker.is_some()
                || app.link_picker.is_some()
                || app.app_action_picker.is_some()
                || app.image_view.is_some()
                || app.settings_page.is_some()
                || app.theme_picker.is_some()
                || app.thread_list.as_ref().is_some_and(|l| l.searching)
            {
                return;
            }
            if app.help.is_some() {
                let outcome = app.matcher.timeout(app.keymap.trie(Mode::Normal));
                help_dispatch(app, outcome);
                return;
            }
            if app.results.is_some() && app.mode == Mode::Normal {
                let outcome = app.matcher.timeout(app.keymap.trie(Mode::Normal));
                results::dispatch(app, outcome);
                return;
            }
            let outcome = app.matcher.timeout(app.keymap.trie(app.mode));
            dispatch(app, outcome);
        }
        Action::Counted(n, inner) => {
            let n = n.min(MAX_COUNT);
            if inner.is_motion() {
                // Motions apply a count as one clamped jump, not n redraws.
                apply_motion(app, &inner, Some(n));
            } else {
                for _ in 0..n {
                    update(app, (*inner).clone());
                    if app.should_quit {
                        break;
                    }
                }
            }
        }
        Action::RoomsLoaded(rooms) => {
            app.rooms = rooms;
            app.conn = ConnState::Ready;
            presence::request(app);
            sidebar::on_rows_changed(app);
            emoji::ensure_loaded(app);
        }
        Action::LoadFailed(err) => app.conn = ConnState::Failed(err),
        Action::MeLoaded(name) => own_username_loaded(app, name),
        Action::OwnIdLoaded(id) => app.own_user_id = Some(id),
        Action::ToggleFollowThread => follow::toggle(app),
        Action::FollowDone {
            room,
            parent_id,
            follow,
        } => follow::on_done(app, &room, &parent_id, follow),
        Action::FollowFailed { follow, error } => follow::on_failed(app, follow, error),
        Action::MarkReadDue => read::on_due(app),
        Action::MarkReadDone { room } => read::on_done(app, &room),
        Action::MarkThreadReadDue => read::on_thread_due(app),
        Action::MarkThreadReadDone { room, parent_id } => {
            read::on_thread_done(app, &room, &parent_id);
        }
        Action::FoldersLoaded(folders) => {
            app.folders = folders;
            sidebar::on_rows_changed(app);
        }
        Action::MessagesLoaded(room_id, messages) => {
            // The fake source has no paging: its rooms are complete, so they are never fetched.
            app.history.insert(
                room_id.clone(),
                history::HistoryState::Loaded {
                    oldest_ts: None,
                    exhausted: true,
                    loading_older: false,
                },
            );
            app.messages.insert(room_id, messages);
        }
        Action::HistoryLoaded {
            room,
            messages,
            oldest_ts,
            older,
        } => history::on_loaded(app, room, messages, oldest_ts, older),
        Action::SearchPage {
            room,
            search_id,
            offset,
            result,
        } => results::on_page(app, room, search_id, offset, result),
        Action::ContextLoaded {
            room,
            context_id,
            window,
        } => jump::on_loaded(app, &room, context_id, window),
        Action::ContextFailed {
            room,
            context_id,
            error,
        } => jump::on_failed(app, &room, context_id, error),
        Action::NewerLoaded {
            room,
            newer_id,
            page,
        } => jump::on_newer_loaded(app, &room, newer_id, page),
        Action::NewerFailed {
            room,
            newer_id,
            error,
        } => jump::on_newer_failed(app, &room, newer_id, error),
        Action::HistoryFailed { room, older, error } => {
            history::on_failed(app, room, older, error);
        }
        Action::ThreadLoaded {
            room,
            parent_id,
            offset,
            parent,
            page,
        } => thread::on_loaded(app, &room, &parent_id, offset, parent, page),
        Action::ThreadLoadFailed {
            room,
            parent_id,
            offset,
            error,
        } => thread::on_failed(app, &room, &parent_id, offset, error),
        Action::MessageSent { room, id, message } => send::on_sent(app, room, id, message),
        Action::SendFailed { room, id, error } => send::on_failed(app, room, id, error),
        Action::EditDone { room, id, message } => edit::on_edit_done(app, room, id, message),
        Action::EditFailed { room, id, error } => edit::on_edit_failed(app, &room, &id, error),
        Action::DeleteDone { room, id } => edit::on_delete_done(app, &room, &id),
        Action::DeleteFailed { error, .. } => edit::on_delete_failed(app, error),
        Action::ReactFailed { error } => react::on_react_failed(app, error),
        Action::CustomEmojisLoaded(list) => emoji::on_loaded(app, list),
        Action::CustomEmojisFailed => emoji::on_failed(app),
        Action::SiteUrlLoaded(url) => quote::on_site_url(app, Some(url)),
        Action::SiteUrlFailed => quote::on_site_url(app, None),
        Action::RecentsLoaded(loaded) => app.emoji_recents.merge_loaded(loaded),
        Action::KeymapSaved { result } => crate::app::keymap_page::on_saved(app, result),
        Action::SettingSaved { key, result } => {
            if key == crate::app::theme_picker::KEY {
                crate::app::theme_picker::on_saved(app, result.map(|s| *s));
            } else {
                crate::app::settings_page::on_saved(app, key, result.map(|s| *s));
            }
        }
        Action::ConfigFilesChanged => crate::app::config_reload::on_files_changed(app),
        Action::ConfigReloaded(reloaded) => crate::app::config_reload::on_reloaded(app, *reloaded),
        Action::ConfigReloadFailed(failure) => crate::app::config_reload::on_failed(app, &failure),
        Action::RoomInfoFlagLoaded(on) => room_info::on_flag_loaded(app, on),
        Action::EmojiImageReady { emoji, image } => emoji::on_image_ready(app, emoji, image),
        Action::EmojiImageFailed(emoji) => emoji::on_image_failed(app, emoji),
        Action::AttachmentImageReady { image, decoded } => {
            attachments::on_image_ready(app, image, decoded)
        }
        Action::AttachmentImageFailed(image) => attachments::on_image_failed(app, image),
        Action::AttachmentViewReady { image, decoded } => {
            image_view::on_view_ready(app, image, decoded)
        }
        Action::AttachmentViewFailed(image) => image_view::on_view_failed(app, image),
        Action::AttachmentDownloaded { download, file } => open::on_downloaded(app, download, file),
        Action::AttachmentDownloadFailed { download, error } => {
            open::on_download_failed(app, download, error)
        }
        Action::AttachmentOpened(result) => open::on_opened(app, result),
        Action::LinkOpened(result) => links::on_opened(app, result),
        Action::FilesChosen(result) => crate::app::file_picker::on_files_chosen(app, result),
        Action::BlockActionDone(result) => app_actions::on_done(app, result),
        Action::VideoPosterReady { video, decoded } => {
            video::on_poster_ready(app, video, decoded);
        }
        Action::VideoPosterFailed { video, error } => video::on_poster_failed(app, video, error),
        Action::VideoStarted {
            generation,
            duration,
            handle,
        } => video::on_started(app, generation, duration, handle),
        Action::VideoStartFailed { generation, error } => {
            video::on_start_failed(app, generation, error);
        }
        Action::VideoFrame {
            generation,
            index,
            pixels,
        } => video::on_frame(app, generation, index, pixels),
        Action::VideoEnded { generation } => video::on_ended(app, generation),
        Action::RtConnected => realtime::on_connected(app),
        Action::RtDisconnected => realtime::on_disconnected(app),
        Action::RtRejected => realtime::on_rejected(app),
        Action::RtMessage(message) => realtime::on_message(app, message),
        Action::PresenceLoaded { users, complete } => presence::on_loaded(app, users, complete),
        Action::PresenceChanged { username, status } => presence::on_changed(app, username, status),
        Action::Focus(on) => app.focused = on,
        Action::NotifyFailed => super::notify::on_failed(app),
        Action::RtSubscription { room, update } => realtime::on_subscription(app, &room, update),
        Action::RtTyping {
            room,
            thread,
            name,
            typing,
        } => typing::on_typing(app, room, thread, name, typing),
        Action::TypingName(name) => app.typing.own_name = Some(name),
        Action::RtDeleted { room, id } => realtime::on_deleted(app, &room, &id),
        Action::Resize(w, h) => {
            app.size = Size::new(w, h);
        }
        Action::Clock(secs) => {
            app.clock_secs = secs;
            typing::expire(app);
        }
        Action::MembersLoaded { room, members } => mention::on_members_loaded(app, room, members),
        Action::MembersFailed { room } => mention::on_members_failed(app, room),
        Action::MoveDown
        | Action::MoveUp
        | Action::MoveLeft
        | Action::MoveRight
        | Action::GotoTop
        | Action::GotoBottom
        | Action::HalfPageDown
        | Action::HalfPageUp
        | Action::Select
        | Action::ToggleFold => apply_motion(app, &action, None),
        // Absolute focus targets from any pane (A11).
        // The thread pane sits right of the messages: `l` from the messages goes into it (when it
        // is open) and `h` from it comes back.
        Action::FocusLeft => {
            app.focus = if matches!(app.focus, Focus::Thread | Focus::ThreadList) {
                Focus::Messages
            } else {
                Focus::Sidebar
            }
        }
        Action::FocusRight => {
            app.focus = if app.focus == Focus::Messages && app.thread_list_shown() {
                Focus::ThreadList
            } else if app.focus == Focus::Messages && app.thread.is_some() {
                Focus::Thread
            } else {
                Focus::Messages
            }
        }
        Action::FocusDown => {
            // Going down from the thread pane lands in the thread's input bar.
            thread::retarget(app, thread::target_for_focus(app));
            app.focus = Focus::Input;
        }
        // Like the absolute targets above, the cycle acts in any mode it is bound in (A28).
        Action::FocusNext => app.focus = cycle_focus(app, true),
        Action::FocusPrev => app.focus = cycle_focus(app, false),
        Action::EnterCommand => {
            app.mode = Mode::Command;
            app.cmdline.clear();
        }
        Action::Cancel => match app.mode {
            Mode::Command => {
                app.cmdline.clear();
                app.mode = Mode::Normal;
            }
            Mode::Normal if app.focus == Focus::Thread => thread::close(app),
            Mode::Normal if app.focus == Focus::ThreadList => thread_list::close(app),
            Mode::Normal => {
                app.status_msg = None;
                search::clear(app);
            }
            // Esc and Ctrl-c leave Insert mode and never quit; the draft is kept (D-17).
            Mode::Insert => {
                // Cancelling an edit puts the room's earlier draft back.
                edit::cancel(app);
                app.mode = Mode::Normal;
                app.focus = app.prev_focus;
            }
        },
        Action::EnterInsert => {
            if app.mode == Mode::Normal {
                thread::retarget(app, thread::target_for_focus(app));
                app.prev_focus = app.focus;
                app.focus = Focus::Input;
                app.mode = Mode::Insert;
            }
        }
        Action::InsertChar(c) => match app.mode {
            Mode::Command => {
                if app.cmdline.chars().count() < MAX_CMDLINE {
                    app.cmdline.push(c);
                }
            }
            Mode::Insert => {
                let mut inserted = false;
                edit_input(app, |input, _| inserted = input.insert_char(c));
                if inserted {
                    match c {
                        ':' => react::open_insert(app),
                        '@' => mention::open_insert(app, mention::Sigil::At),
                        '#' => mention::open_insert(app, mention::Sigil::Hash),
                        _ => {}
                    }
                }
            }
            Mode::Normal => {}
        },
        Action::DeleteBack => match app.mode {
            Mode::Command => {
                if app.cmdline.pop().is_none() {
                    app.mode = Mode::Normal;
                }
            }
            Mode::Insert => edit_input(app, InputBuffer::backspace),
            Mode::Normal => {}
        },
        Action::InsertNewline => edit_input(app, |input, _| input.newline()),
        Action::DeleteWordBack => edit_input(app, InputBuffer::delete_word_back),
        Action::DeleteForward => edit_input(app, InputBuffer::delete_forward),
        Action::DeleteWordForward => edit_input(app, InputBuffer::delete_word_forward),
        Action::CursorWordLeft => edit_input(app, InputBuffer::word_left),
        Action::CursorWordRight => edit_input(app, InputBuffer::word_right),
        Action::DeleteToLineStart => edit_input(app, |input, _| input.delete_to_line_start()),
        Action::CursorLeft => edit_input(app, InputBuffer::left),
        Action::CursorRight => edit_input(app, InputBuffer::right),
        Action::CursorUp => edit_input(app, InputBuffer::up),
        Action::CursorDown => edit_input(app, InputBuffer::down),
        Action::CursorHome => edit_input(app, |input, _| input.home()),
        Action::CursorEnd => edit_input(app, |input, _| input.end()),
        Action::SubmitInput => {
            if app.editing.is_some() {
                edit::save(app);
            } else if !(app.mode == Mode::Insert
                && !app.input.text().trim().is_empty()
                && jump::refuse_if_detached(app))
            {
                send::submit(app);
            }
        }
        Action::RetrySend => send::retry(app),
        Action::DiscardSend => send::discard(app),
        Action::EditMessage if jump::refuse_if_detached(app) => {}
        Action::DeleteMessage if jump::refuse_if_detached(app) => {}
        Action::EditMessage => edit::start(app),
        Action::DeleteMessage => edit::delete(app),
        Action::ShowHelp => app.help = Some(0),
        Action::ShowContext => app.context = true,
        Action::ShowReactions => reactions::open(app),
        Action::OpenChannel => channels::open(app),
        Action::ShowImage => image_view::open(app),
        Action::OpenAttachment => open::open(app),
        Action::OpenLink => links::open(app),
        Action::AppAction => app_actions::open(app),
        Action::PlayVideo => video::play(app),
        Action::PlayVideoFullscreen => video::play_fullscreen(app),
        Action::VideoPause
        | Action::VideoSeekBack
        | Action::VideoSeekForward
        | Action::VideoSeekBackFar
        | Action::VideoSeekForwardFar
        | Action::VideoStop => video::apply(app, action),
        Action::OpenThread => thread::open(app),
        Action::ListThreads => thread_list::open(app),
        Action::ThreadListSearchDue => thread_list::on_search_due(app),
        Action::ThreadListPage {
            room,
            generation,
            offset,
            result,
        } => thread_list::on_page(app, &room, generation, offset, result),
        Action::ThreadListParent {
            room,
            parent_id,
            result,
        } => thread_list::on_parent(app, &room, &parent_id, result),
        Action::ReplyInThread => thread::start_reply(app),
        Action::ToggleRoomInfo => room_info::toggle(app),
        Action::RoomInfoLoaded { room, info } => room_info::on_loaded(app, &room, info),
        Action::QuoteMessage => quote::start(app),
        Action::CancelQuote => quote::cancel(app),
        Action::PasteClipboard => clipboard::request(app),
        Action::AttachFile => crate::app::file_picker::open(app),
        Action::ClipboardRead(read) => clipboard::on_read(app, read),
        Action::ToggleReplyToChannel => thread::toggle_also_in_channel(app),
        Action::CloseThread => thread::close(app),
        Action::ReactMessage => react::open(app),
        Action::SwitchRoom => switcher::open(app),
        Action::SearchStart if app.focus == Focus::ThreadList => thread_list::start_search(app),
        Action::SearchStart => search::start(app),
        Action::SearchNext => search::next(app),
        Action::SearchPrev => search::prev(app),
        Action::ExecuteCommand => {
            if app.mode == Mode::Command {
                let line = std::mem::take(&mut app.cmdline);
                app.mode = Mode::Normal;
                command::execute(app, &line);
            }
        }
        // A paste is one insert and never a submit (T-01-22).
        Action::Paste(text) if app.search_prompt.is_some() => search::prompt_paste(app, &text),
        Action::Paste(text) if app.emoji_box.is_some() => react::paste(app, &text),
        Action::Paste(text) if app.mention_box.is_some() => mention::paste(app, &text),
        Action::Paste(text) if app.attach.picker.is_some() => {
            crate::app::file_picker::paste(app, &text)
        }
        Action::Paste(text) if app.switcher.is_some() => switcher::paste(app, &text),
        Action::Paste(text) if app.thread_list.is_some() => thread_list::paste(app, &text),
        Action::Paste(text) => match app.mode {
            Mode::Insert => edit_input(app, |input, _| {
                input.insert_str(&text);
            }),
            Mode::Command => {
                let room = MAX_CMDLINE.saturating_sub(app.cmdline.chars().count());
                app.cmdline.extend(sanitize_line(&text).chars().take(room));
            }
            Mode::Normal => {}
        },
        Action::Quit => {
            app.should_quit = true;
        }
        // A `cmd:<command>` binding: runs exactly as typing `:<command><CR>` would.
        Action::RunCommand(line) => command::execute(app, &line),
    }
}

/// The own username arrived (D-17): keep it in memory only, so every message sent from now on is
/// authored by it while pending. A row composed before it arrived carries the `LOCAL_AUTHOR`
/// fallback and is renamed, in every room; a `Sent` row (the server's own copy) and a row by any
/// other author are left alone.
fn own_username_loaded(app: &mut App, name: String) {
    for held in app.messages.values_mut() {
        for message in held
            .iter_mut()
            .filter(|m| m.send.is_unsent() && m.author == LOCAL_AUTHOR)
        {
            message.author.clone_from(&name);
        }
    }
    app.own_username = Some(name);
}

/// Apply an edit to the draft (Insert mode only), then keep the view on the cursor.
pub(super) fn edit_input(app: &mut App, edit: impl FnOnce(&mut InputBuffer, &EmojiView)) {
    if app.mode != Mode::Insert {
        return;
    }
    let (input, view) = app.input_and_view();
    edit(input, &view);
    app.settle_input();
}

/// A key while the context popup is open: it closes and does nothing else. The one exception is
/// a single key that the Normal keymap binds to `show_context` or `show_help`, which opens the
/// full help overlay in its place.
fn context_key(app: &mut App, chord: crate::input::key::Chord) {
    app.matcher.reset();
    app.context = false;
    if matches!(
        app.keymap.lookup(Mode::Normal, &[chord]),
        crate::input::trie::Lookup::Exact(Action::ShowContext | Action::ShowHelp)
    ) {
        app.help = Some(0);
    }
}

/// A key while the help overlay is open. `q`, Esc and Ctrl-c always close it, so a user who
/// rebinds everything is never locked in. Every other key goes through the Normal keymap, and only
/// scrolling and closing actions get through (`help_dispatch`).
fn help_key(app: &mut App, chord: crate::input::key::Chord) {
    use crossterm::event::{KeyCode, KeyModifiers};
    let plain = |c: char| chord.code == KeyCode::Char(c) && chord.mods.is_empty();
    if plain('q')
        || (chord.code == KeyCode::Esc && chord.mods.is_empty())
        || (chord.code == KeyCode::Char('c') && chord.mods == KeyModifiers::CONTROL)
    {
        app.matcher.reset();
        app.help = None;
        return;
    }
    let outcome = app
        .matcher
        .feed(app.keymap.trie(Mode::Normal), Mode::Normal, chord);
    help_dispatch(app, outcome);
}

/// Apply what the matcher produced while help is open: scroll, close, or nothing.
fn help_dispatch(app: &mut App, outcome: Outcome) {
    let Outcome::Fire { action, count } = outcome else {
        return;
    };
    let Some(offset) = app.help else {
        return;
    };
    let height = help::viewport_height(app);
    let max = help::max_scroll(help::build(&app.keymap).len(), height);
    let n = count.map_or(1, |c| c as usize);
    let half = (height / 2).max(1);
    let next = match action {
        Action::Cancel | Action::ShowHelp | Action::ShowContext => {
            app.help = None;
            return;
        }
        Action::MoveDown => offset.saturating_add(n),
        Action::MoveUp => offset.saturating_sub(n),
        Action::HalfPageDown => offset.saturating_add(half.saturating_mul(n)),
        Action::HalfPageUp => offset.saturating_sub(half.saturating_mul(n)),
        Action::GotoTop => 0,
        Action::GotoBottom => max,
        _ => return,
    };
    app.help = Some(next.min(max));
}

/// Turn what the matcher produced into reducer work.
fn dispatch(app: &mut App, outcome: Outcome) {
    match outcome {
        Outcome::Fire {
            action,
            count: None,
        } => update(app, action),
        Outcome::Fire {
            action,
            count: Some(n),
        } => update(app, Action::Counted(n, Box::new(action))),
        Outcome::Text(c) => update(app, Action::InsertChar(c)),
        Outcome::Pending | Outcome::Cancelled | Outcome::NoMatch => {}
    }
}

/// The panes `<Tab>` cycles through, in order: the sidebar, the messages and, while the thread
/// column is open, the thread pane or the thread list. The input bar is not one of them: it is reached on purpose (`Ctrl-w j`,
/// `i`).
fn cycle_panes(app: &App) -> Vec<Focus> {
    let mut panes = vec![Focus::Sidebar, Focus::Messages];
    if app.thread_list_shown() {
        panes.push(Focus::ThreadList);
    } else if app.thread.is_some() {
        panes.push(Focus::Thread);
    }
    panes
}

/// The pane after (`forward`) or before the focused one in [`cycle_panes`], wrapping around. From
/// a pane outside the cycle (the input bar) forward lands on the first pane and backward on the
/// last.
fn cycle_focus(app: &App, forward: bool) -> Focus {
    let panes = cycle_panes(app);
    let n = panes.len();
    match (panes.iter().position(|f| *f == app.focus), forward) {
        (Some(i), true) => panes[(i + 1) % n],
        (Some(i), false) => panes[(i + n - 1) % n],
        (None, true) => panes[0],
        (None, false) => panes[n - 1],
    }
}

/// The one router every Normal-mode motion goes through: it dispatches on the focused pane.
fn apply_motion(app: &mut App, motion: &Action, count: Option<u32>) {
    match app.focus {
        Focus::Sidebar => sidebar::apply_motion(app, motion, count),
        Focus::Messages => {
            if jump::return_if_at_end(app, motion, count) {
                return;
            }
            crate::app::messages::apply_motion(app, motion, count);
            history::maybe_load_older(app);
            jump::maybe_load_newer(app);
        }
        Focus::Thread => {
            crate::app::thread::apply_motion(app, motion, count);
        }
        Focus::ThreadList => thread_list::apply_motion(app, motion, count),
        Focus::Input => input_motion(app, motion, count),
    }
}

/// D-18: with the input bar focused, the Normal-mode motions move inside the draft. They never
/// change the text, the mode, the focus, the current room or the sidebar selection. Select and
/// ToggleFold do nothing in this pane (A25).
fn input_motion(app: &mut App, motion: &Action, count: Option<u32>) {
    let n = count.map_or(1, |c| c as usize);
    let jump = count.map(|c| (c as usize).saturating_sub(1));
    let (width, height) = app.input_viewport();
    let (input, view) = app.input_and_view();
    match motion {
        Action::MoveLeft => input.left_in_line(n, &view),
        Action::MoveRight => input.right_in_line(n, &view),
        Action::MoveDown => input.move_line(i64::from(count.unwrap_or(1)), &view),
        Action::MoveUp => input.move_line(-i64::from(count.unwrap_or(1)), &view),
        Action::GotoTop => input.goto_line(jump.unwrap_or(0)),
        Action::GotoBottom => input.goto_line(jump.unwrap_or(usize::MAX)),
        Action::HalfPageDown => input.half_page(width, height, n, true, &view),
        Action::HalfPageUp => input.half_page(width, height, n, false, &view),
        _ => return,
    }
    input.settle(width, height, &view);
}

#[cfg(test)]
mod tests {
    use crate::action::Action;
    use crate::app::{App, Focus, MAX_CMDLINE, sidebar};
    use crate::app::{Mode, update::update};
    use crate::data::{Message, MessageKind, RoomId, SendState, fake};
    use crate::test_util::{app_80x24, press};
    use ratatui::layout::Size;

    fn general() -> RoomId {
        RoomId("general".to_string())
    }

    #[test]
    fn tracer_seed_keys_quit() {
        let mut app = App::new(Size::new(80, 24));
        assert!(app.rooms.is_empty());
        assert!(sidebar::selected_room(&app).is_none());
        for action in fake::seed() {
            update(&mut app, action);
        }
        assert_eq!(sidebar::selected_room(&app), Some(general()));
        press(&mut app, "j");
        assert_ne!(sidebar::selected_room(&app), Some(general()));
        press(&mut app, "k");
        assert_eq!(sidebar::selected_room(&app), Some(general()));
        press(&mut app, ":");
        assert_eq!(app.mode, Mode::Command);
        assert_eq!(app.mode.label(), "COMMAND");
        press(&mut app, "q");
        assert_eq!(app.cmdline, "q");
        press(&mut app, "<CR>");
        assert!(app.should_quit);
        assert_eq!(app.mode, Mode::Normal);
    }

    #[test]
    fn motion_j_k_sidebar() {
        let mut app = app_80x24();
        let first = sidebar::selected_room(&app);
        assert_eq!(first, Some(general()));
        press(&mut app, "j");
        let second = sidebar::selected_room(&app);
        assert_ne!(second, first);
        press(&mut app, "k");
        assert_eq!(sidebar::selected_room(&app), first);
        press(&mut app, "k");
        assert_eq!(sidebar::selected_room(&app), first);
        for _ in 0..50 {
            press(&mut app, "j");
        }
        let last = sidebar::selected_room(&app);
        press(&mut app, "j");
        assert_eq!(sidebar::selected_room(&app), last);
        assert_ne!(last, first);
    }

    #[test]
    fn mode_colon_enters_command() {
        let mut app = app_80x24();
        assert_eq!(app.mode.label(), "NORMAL");
        press(&mut app, ":");
        assert_eq!(app.mode, Mode::Command);
        assert_eq!(app.mode.label(), "COMMAND");
        assert!(app.cmdline.is_empty());
    }

    #[test]
    fn mode_esc_and_ctrl_c_cancel_command() {
        for cancel in ["<Esc>", "<C-c>"] {
            let mut app = app_80x24();
            press(&mut app, ":ab");
            assert_eq!(app.cmdline, "ab");
            press(&mut app, cancel);
            assert_eq!(app.mode, Mode::Normal, "{cancel}");
            assert!(app.cmdline.is_empty(), "{cancel}");
            assert!(!app.should_quit, "{cancel}");
        }
    }

    #[test]
    fn mode_ctrl_c_and_esc_in_normal_do_not_quit() {
        let mut app = app_80x24();
        press(&mut app, "<C-c><C-c><Esc><Esc>");
        assert!(!app.should_quit);
        assert_eq!(app.mode, Mode::Normal);
    }

    #[test]
    fn command_bs_on_empty_returns_normal() {
        let mut app = app_80x24();
        press(&mut app, ":a<BS>");
        assert_eq!(app.mode, Mode::Command);
        assert!(app.cmdline.is_empty());
        press(&mut app, "<BS>");
        assert_eq!(app.mode, Mode::Normal);
        assert!(!app.should_quit);
    }

    #[test]
    fn command_line_capped_at_max() {
        let mut app = app_80x24();
        press(&mut app, ":");
        press(&mut app, &"a".repeat(300));
        assert_eq!(app.cmdline.chars().count(), MAX_CMDLINE);
        assert_eq!(app.mode, Mode::Command);
    }

    #[test]
    fn motion_count_5j_equals_five_j() {
        let mut counted = app_80x24();
        let initial = sidebar::selected_room(&counted);
        press(&mut counted, "5j");
        let mut repeated = app_80x24();
        press(&mut repeated, "jjjjj");
        assert_ne!(sidebar::selected_room(&counted), initial);
        assert_eq!(
            sidebar::selected_room(&counted),
            sidebar::selected_room(&repeated)
        );
        assert!(!counted.keys_pending());
    }

    #[test]
    fn motion_huge_count_clamps() {
        let mut huge = app_80x24();
        press(&mut huge, "99999999999j");
        let mut twenty = app_80x24();
        for _ in 0..20 {
            press(&mut twenty, "j");
        }
        assert_eq!(
            sidebar::selected_room(&huge),
            sidebar::selected_room(&twenty)
        );
        assert!(!huge.keys_pending());
    }

    #[test]
    fn pending_count_tracked() {
        let mut app = app_80x24();
        assert!(!app.keys_pending());
        press(&mut app, "5");
        assert!(app.keys_pending());
        assert_eq!(app.pending_display(), "5");
        press(&mut app, "<Esc>");
        assert!(!app.keys_pending());
        assert_eq!(app.pending_display(), "");
        assert!(!app.should_quit);
    }

    #[test]
    fn pending_timeout_clears() {
        let mut app = app_80x24();
        let before = sidebar::selected_room(&app);
        press(&mut app, "5");
        assert!(app.keys_pending());
        update(&mut app, Action::KeyTimeout);
        assert!(!app.keys_pending());
        assert_eq!(sidebar::selected_room(&app), before);
        // A timeout with nothing pending is harmless.
        update(&mut app, Action::KeyTimeout);
        assert!(!app.should_quit);
    }

    #[test]
    fn counted_non_motion_repeats() {
        let mut app = app_80x24();
        update(&mut app, Action::Counted(3, Box::new(Action::EnterCommand)));
        assert_eq!(app.mode, Mode::Command);
    }

    #[test]
    fn focus_ctrl_w_moves_focus() {
        let mut app = app_80x24();
        assert_eq!(app.focus, Focus::Sidebar);
        press(&mut app, "<C-w>");
        assert!(app.keys_pending());
        assert_eq!(app.pending_display(), "<C-w>");
        press(&mut app, "l");
        assert_eq!(app.focus, Focus::Messages);
        assert!(!app.keys_pending());
        press(&mut app, "<C-w>j");
        assert_eq!(app.focus, Focus::Input);
        press(&mut app, "<C-w>h");
        assert_eq!(app.focus, Focus::Sidebar);
        // Absolute targets from any pane.
        press(&mut app, "<C-w>l<C-w>l");
        assert_eq!(app.focus, Focus::Messages);
    }

    #[test]
    fn focus_ctrl_w_wrong_key_drops() {
        let mut app = app_80x24();
        press(&mut app, "<C-w>x");
        assert_eq!(app.focus, Focus::Sidebar);
        assert!(!app.keys_pending());
        press(&mut app, "<C-w>");
        update(&mut app, Action::KeyTimeout);
        assert_eq!(app.focus, Focus::Sidebar);
        assert!(!app.keys_pending());
        // The dropped key is not replayed as a fresh key: no mode change, no quit.
        press(&mut app, "<C-w>:");
        assert_eq!(app.mode, Mode::Normal);
        assert!(!app.should_quit);
    }

    #[test]
    fn focus_open_room_focuses_messages() {
        let mut app = app_80x24();
        assert_eq!(app.current_room, None);
        app.open_room(general());
        assert_eq!(app.current_room, Some(general()));
        assert_eq!(app.focus, Focus::Messages);
    }

    #[test]
    fn resize_updates_size() {
        let mut app = app_80x24();
        press(&mut app, ":ab");
        let rooms = app.rooms.len();
        let clock = app.clock_secs;
        update(&mut app, Action::Resize(120, 40));
        assert_eq!(app.size, Size::new(120, 40));
        assert_eq!(app.mode, Mode::Command);
        assert_eq!(app.cmdline, "ab");
        assert_eq!(app.rooms.len(), rooms);
        assert_eq!(app.clock_secs, clock);
        assert!(!app.should_quit);
    }

    #[test]
    fn clock_sets_clock_secs() {
        let mut app = app_80x24();
        update(&mut app, Action::Clock(42));
        assert_eq!(app.clock_secs, 42);
        assert_eq!(app.mode, Mode::Normal);
        press(&mut app, ":ab");
        update(&mut app, Action::Clock(43));
        assert_eq!(app.clock_secs, 43);
        assert_eq!(app.mode, Mode::Command);
        assert_eq!(app.cmdline, "ab");
    }

    /// Draft "alpha\nbeta\ngamma" with the input bar focused in Normal mode, cursor at the end.
    fn input_app(draft: &str) -> App {
        let mut app = app_80x24();
        press(&mut app, "<C-w>j");
        app.input.insert_str(draft);
        app
    }

    fn pos(app: &App) -> (usize, usize) {
        (app.input.row(), app.input.col())
    }

    #[test]
    fn input_normal_h_l_within_line() {
        let mut app = input_app("alpha\nbeta\ngamma");
        press(&mut app, "h");
        assert_eq!(pos(&app), (2, 4));
        press(&mut app, "3h");
        assert_eq!(pos(&app), (2, 1));
        press(&mut app, "10h");
        assert_eq!(pos(&app), (2, 0));
        press(&mut app, "l");
        assert_eq!(pos(&app), (2, 1));
        press(&mut app, "99l");
        assert_eq!(pos(&app), (2, 5));
    }

    #[test]
    fn input_normal_j_k_lines() {
        let mut app = input_app("alpha\nbeta\ngamma");
        press(&mut app, "k");
        assert_eq!(pos(&app), (1, 4));
        press(&mut app, "5k");
        assert_eq!(app.input.row(), 0);
        press(&mut app, "j");
        assert_eq!(app.input.row(), 1);
        press(&mut app, "9j");
        assert_eq!(app.input.row(), 2);
        let text = app.input.text();
        let line = text.lines().nth(2).unwrap_or_default();
        assert!(line.is_char_boundary(app.input.col()));
    }

    #[test]
    fn input_normal_gg_g() {
        let mut app = input_app("alpha\nbeta\ngamma");
        press(&mut app, "gg");
        assert_eq!(pos(&app), (0, 0));
        press(&mut app, "G");
        assert_eq!(pos(&app), (2, 0));
        press(&mut app, "2gg");
        assert_eq!(pos(&app), (1, 0));
        press(&mut app, "G");
        press(&mut app, "2G");
        assert_eq!(pos(&app), (1, 0));
    }

    #[test]
    fn input_normal_half_page() {
        let mut short = input_app("a\nb\nc");
        let before = pos(&short);
        press(&mut short, "<C-d>");
        assert_eq!(pos(&short), before);
        press(&mut short, "<C-u>");
        assert_eq!(pos(&short), before);

        let draft: Vec<String> = (0..12).map(|i| format!("l{i}")).collect();
        let mut tall = input_app(&draft.join("\n"));
        press(&mut tall, "gg");
        press(&mut tall, "<C-d>");
        assert_eq!(tall.input.row(), 2);
        press(&mut tall, "<C-u>");
        assert_eq!(tall.input.row(), 0);
        press(&mut tall, "3<C-d>");
        assert_eq!(tall.input.row(), 6);
    }

    #[test]
    fn input_normal_motions_keep_state() {
        let mut app = input_app("alpha\nbeta\ngamma");
        let text = app.input.text();
        let room = app.current_room.clone();
        let selected = sidebar::selected_room(&app);
        for keys in [
            "h", "l", "j", "k", "gg", "G", "3h", "2gg", "<C-d>", "<C-u>", "5j", "9k",
        ] {
            press(&mut app, keys);
            assert_eq!(app.input.text(), text, "{keys}");
            assert_eq!(app.mode, Mode::Normal, "{keys}");
            assert_eq!(app.focus, Focus::Input, "{keys}");
            assert_eq!(app.current_room, room, "{keys}");
            assert_eq!(sidebar::selected_room(&app), selected, "{keys}");
            assert!(!app.keys_pending(), "{keys}");
        }
    }

    fn open_general_app() -> App {
        let mut app = app_80x24();
        app.open_room(general());
        app
    }

    #[test]
    fn mode_i_a_o_enter_insert_and_esc_restores_focus() {
        for key in ["i", "a", "o"] {
            let mut app = app_80x24();
            press(&mut app, key);
            assert_eq!(app.mode, Mode::Insert, "{key}");
            assert_eq!(app.focus, Focus::Input, "{key}");
            press(&mut app, "<Esc>");
            assert_eq!(app.mode, Mode::Normal, "{key}");
            assert_eq!(app.focus, Focus::Sidebar, "{key}");
        }
        let mut app = app_80x24();
        press(&mut app, "<C-w>li<Esc>");
        assert_eq!(app.focus, Focus::Messages);
        press(&mut app, "<C-w>ji<Esc>");
        assert_eq!(app.mode, Mode::Normal);
        assert_eq!(app.focus, Focus::Input);
        // D-18 applies there: a motion moves inside the draft.
        app.input.insert_str("ab\ncd");
        press(&mut app, "gg");
        assert_eq!(app.input.row(), 0);
    }

    #[test]
    fn mode_ctrl_c_in_insert_returns_normal_without_quitting() {
        let mut app = app_80x24();
        press(&mut app, "iabc<C-c>");
        assert_eq!(app.mode, Mode::Normal);
        assert_eq!(app.focus, Focus::Sidebar);
        assert!(!app.should_quit);
        assert_eq!(app.input.text(), "abc");
    }

    #[test]
    fn insert_editing_keys() {
        let mut app = app_80x24();
        press(&mut app, "ihello world<C-w>");
        assert_eq!(app.input.text(), "hello ");
        press(&mut app, "<C-u>");
        assert_eq!(app.input.text(), "");
        press(&mut app, "abc<Left>");
        assert_eq!(app.input.col(), 2);
        press(&mut app, "<Right>");
        assert_eq!(app.input.col(), 3);
        press(&mut app, "<Home>");
        assert_eq!(app.input.col(), 0);
        press(&mut app, "<End>");
        assert_eq!(app.input.col(), 3);
        press(&mut app, "<A-CR>de<Up>");
        assert_eq!(app.input.row(), 0);
        press(&mut app, "<Down>");
        assert_eq!(app.input.row(), 1);
        press(&mut app, "<BS><BS><BS>");
        assert_eq!(app.input.text(), "abc");
        assert_eq!(app.mode, Mode::Insert);
    }

    #[test]
    fn insert_newline_keys() {
        let mut app = app_80x24();
        press(&mut app, "ia<A-CR>b<C-j>c");
        assert_eq!(app.input.text(), "a\nb\nc");
        assert_eq!(app.input.line_count(), 3);
        assert_eq!(app.mode, Mode::Insert);
    }

    #[test]
    fn insert_keys_never_pend() {
        let mut app = app_80x24();
        press(&mut app, "i");
        for key in ["g", "h", "j", "k", "l"] {
            press(&mut app, key);
            assert!(!app.keys_pending(), "{key}");
        }
        assert_eq!(app.input.text(), "ghjkl");
    }

    #[test]
    fn submit_appends_pending_and_sends() {
        let mut app = open_general_app();
        let before = app.messages[&general()].len();
        update(&mut app, Action::Clock(fake::FAKE_EPOCH + 43_200));
        press(&mut app, "ihi there<CR>");
        let msgs = &app.messages[&general()];
        assert_eq!(msgs.len(), before + 1);
        let last = &msgs[before];
        assert_eq!(last.body, "hi there");
        assert_eq!(last.author, "me");
        assert_eq!(last.ts, fake::FAKE_EPOCH + 43_200);
        assert!(last.id.starts_with("local-"));
        assert_eq!(last.send, SendState::Sending);
        assert!(app.input.is_empty());
        assert_eq!(app.mode, Mode::Insert);
        let v = crate::app::messages::view(&app, &general());
        assert_eq!(v.cursor, before);
        update(&mut app, Action::Clock(fake::FAKE_EPOCH + 43_260));
        press(&mut app, "again<CR>");
        let msgs = &app.messages[&general()];
        assert_eq!(msgs[before + 1].ts, fake::FAKE_EPOCH + 43_260);
        assert_eq!(
            msgs[before + 1].send,
            SendState::Queued { reconcile: false }
        );
        assert_ne!(msgs[before].id, msgs[before + 1].id);
        // One request in flight: the second message waits behind the first.
        assert_eq!(app.effects.len(), 1);
        assert!(matches!(
            &app.effects[0],
            crate::effect::Effect::SendMessage { id, .. } if *id == msgs[before].id
        ));
    }

    #[test]
    fn submit_blank_is_noop() {
        let mut app = open_general_app();
        let before = app.messages[&general()].len();
        press(&mut app, "i<CR>");
        press(&mut app, "  <CR>");
        assert_eq!(app.messages[&general()].len(), before);
        assert!(app.status_msg.is_none());
        assert_eq!(app.mode, Mode::Insert);
    }

    #[test]
    fn submit_without_room_errors_and_keeps_draft() {
        let mut app = app_80x24();
        press(&mut app, "ihello<CR>");
        assert_eq!(app.input.text(), "hello");
        match &app.status_msg {
            Some(crate::app::StatusMsg::Error(text)) => {
                assert_eq!(text, "No room open: select a room with Enter");
            }
            _ => panic!("expected an error status"),
        }
        assert_eq!(app.mode, Mode::Insert);
    }

    #[test]
    fn paste_is_one_insert_never_submits() {
        let mut app = open_general_app();
        let before = app.messages[&general()].len();
        press(&mut app, "i");
        update(&mut app, Action::Paste("l1\nl2\nl3".to_string()));
        assert_eq!(app.input.line_count(), 3);
        assert_eq!(app.messages[&general()].len(), before);
        update(&mut app, Action::Paste("\u{1b}[2Jx\r\ny".to_string()));
        assert!(!app.input.text().contains('\u{1b}'));
        assert!(!app.input.text().contains('\r'));
        assert_eq!(app.messages[&general()].len(), before);
        let out = crate::test_util::render_to_string(&app, 80, 24);
        assert!(!out.chars().any(|c| c.is_control() && c != '\n'));
    }

    #[test]
    fn paste_in_command_joins_one_line() {
        let mut app = app_80x24();
        press(&mut app, ":");
        update(&mut app, Action::Paste("q\nx".to_string()));
        assert_eq!(app.cmdline, "q x");
        update(&mut app, Action::Paste("z".repeat(500)));
        assert_eq!(app.cmdline.chars().count(), MAX_CMDLINE);
        assert!(app.input.is_empty());
        let mut normal = app_80x24();
        update(&mut normal, Action::Paste("zz".to_string()));
        assert!(normal.input.is_empty());
        assert!(normal.cmdline.is_empty());
    }

    #[test]
    fn mode_edges_and_repeats() {
        let mut app = app_80x24();
        press(&mut app, "<Esc><Esc>");
        assert_eq!(app.mode, Mode::Normal);
        assert!(!app.should_quit);
        press(&mut app, "ii");
        assert_eq!(app.input.text(), "i");
        press(&mut app, "<Esc>::");
        assert_eq!(app.cmdline, ":");
        press(&mut app, "<BS><BS>");
        assert_eq!(app.mode, Mode::Normal);
        assert!(!app.should_quit);
    }

    #[test]
    fn focus_cycle() {
        let mut app = app_80x24();
        assert_eq!(app.focus, Focus::Sidebar);
        update(&mut app, Action::FocusNext);
        assert_eq!(app.focus, Focus::Messages);
        update(&mut app, Action::FocusNext);
        assert_eq!(app.focus, Focus::Sidebar);
        update(&mut app, Action::FocusPrev);
        assert_eq!(app.focus, Focus::Messages);
        update(&mut app, Action::FocusPrev);
        assert_eq!(app.focus, Focus::Sidebar);
    }

    #[test]
    fn focus_cycle_leaves_the_input_bar() {
        let mut app = app_80x24();
        app.focus = Focus::Input;
        update(&mut app, Action::FocusNext);
        assert_eq!(app.focus, Focus::Sidebar);
        app.focus = Focus::Input;
        update(&mut app, Action::FocusPrev);
        assert_eq!(app.focus, Focus::Messages);
    }

    #[test]
    fn me_loaded_sets_author() {
        let mut app = app_80x24();
        app.open_room(general());
        assert_eq!(app.own_username, None);
        update(&mut app, Action::MeLoaded("smoke".to_string()));
        assert_eq!(app.own_username.as_deref(), Some("smoke"));
        press(&mut app, "ihello<CR>");
        let sent = app.messages[&general()].last().expect("the pending row");
        assert_eq!(sent.body, "hello");
        assert_eq!(sent.author, "smoke");
        assert!(sent.send.is_unsent());
    }

    fn row(room: &str, id: &str, author: &str, send: SendState) -> Message {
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
            room_id: RoomId(room.to_string()),
            author: author.to_string(),
            ts: 0,
            body: "text".to_string(),
            kind: MessageKind::Normal,
            send,
        }
    }

    fn authors(app: &App, room: &str) -> Vec<String> {
        app.messages[&RoomId(room.to_string())]
            .iter()
            .map(|m| m.author.clone())
            .collect()
    }

    #[test]
    fn me_loaded_renames_pending() {
        let mut app = app_80x24();
        let general_before = app.messages[&general()].len();
        let random = RoomId("random".to_string());
        let random_before = app.messages[&random].len();
        app.messages.get_mut(&general()).unwrap().extend([
            row("general", "g-sending", "me", SendState::Sending),
            row("general", "g-failed", "me", SendState::Failed),
            row("general", "g-unconfirmed", "me", SendState::Unconfirmed),
            row("general", "g-sent", "me", SendState::Sent),
        ]);
        app.messages.get_mut(&random).unwrap().push(row(
            "random",
            "r-queued",
            "me",
            SendState::Queued { reconcile: false },
        ));

        update(&mut app, Action::MeLoaded("smoke".to_string()));

        let general_authors = authors(&app, "general");
        assert_eq!(
            general_authors[general_before..],
            ["smoke", "smoke", "smoke", "me"],
            "the three unsent rows are renamed, the Sent one is left alone"
        );
        assert_eq!(authors(&app, "random")[random_before..], ["smoke"]);
        assert_eq!(app.own_username.as_deref(), Some("smoke"));
    }

    #[test]
    fn me_loaded_keeps_other_authors() {
        let mut app = app_80x24();
        let before = app.messages[&general()].len();
        app.messages.get_mut(&general()).unwrap().extend([
            row("general", "g-other", "alice", SendState::Failed),
            row("general", "g-mine", "me", SendState::Failed),
        ]);
        update(&mut app, Action::MeLoaded("smoke".to_string()));
        assert_eq!(authors(&app, "general")[before..], ["alice", "smoke"]);
        // A second, different name does not rename rows that already carry the first one.
        update(&mut app, Action::MeLoaded("other".to_string()));
        assert_eq!(authors(&app, "general")[before..], ["alice", "smoke"]);
        assert_eq!(app.own_username.as_deref(), Some("other"));
    }

    #[test]
    fn run_command_executes() {
        let mut app = app_80x24();
        update(&mut app, Action::RunCommand("quit".to_string()));
        assert!(app.should_quit);

        let mut app = app_80x24();
        update(&mut app, Action::RunCommand("bogus".to_string()));
        assert!(!app.should_quit);
        assert!(matches!(
            &app.status_msg,
            Some(crate::app::StatusMsg::Error(msg)) if msg == "Unknown command: bogus"
        ));
    }

    // ---- custom emojis in the draft (draft-emoji) ----

    fn draft_emoji_app(text: &str) -> App {
        let mut app = open_general_app();
        app.graphics = crate::app::emoji::Graphics::Supported;
        app.custom_emojis =
            crate::app::emoji::CustomEmojis::Loaded(vec![crate::data::CustomEmoji {
                name: "rtshipit".to_string(),
                aliases: vec!["rtship".to_string()],
                ext: "png".to_string(),
                etag: "e".to_string(),
            }]);
        press(&mut app, "i");
        app.input.insert_str(text);
        app
    }

    #[test]
    fn one_backspace_removes_a_whole_drawn_emoji_and_left_passes_over_it() {
        let mut app = draft_emoji_app("ship :rtshipit:");
        press(&mut app, "<Left>");
        assert_eq!(app.input.col(), 5);
        press(&mut app, "<Right><BS>");
        assert_eq!(app.input.text(), "ship ");
    }

    #[test]
    fn the_sent_text_is_the_typed_text_whatever_is_drawn() {
        for typed in ["nice :rtshipit:", "nice :rtship:"] {
            let mut app = draft_emoji_app(typed);
            app.effects.clear();
            press(&mut app, "<CR>");
            let sent: Vec<String> = app
                .effects
                .iter()
                .filter_map(|e| match e {
                    crate::effect::Effect::SendMessage { text, .. } => {
                        Some(text.as_str().to_string())
                    }
                    _ => None,
                })
                .collect();
            assert_eq!(sent, [typed], "{typed}");
        }
    }

    #[test]
    fn the_draft_kept_for_a_room_holds_the_same_text() {
        let mut app = draft_emoji_app("keep :rtshipit:");
        let other = app.rooms[1].id.clone();
        app.open_room(other);
        app.open_room(general());
        assert_eq!(app.input.text(), "keep :rtshipit:");
    }
}
