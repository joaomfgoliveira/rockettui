//! The thread pane: the open thread's parent and replies, drawn with the same rows as the main
//! flow and its own cursor. It draws only the window `app::thread::view` selects, from the same row
//! model `app::thread` scrolls with.

use crate::app::thread::{self, ThreadLoad};
use crate::app::{App, Focus};
use crate::ui::sanitize::sanitize_line;
use crate::ui::wrap;
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::text::Line;
use ratatui::widgets::Paragraph;

/// The pane block: the usual focused or unfocused border, with `thread_pane.border` laid over it.
fn block<'a>(app: &App, title: &'a str) -> ratatui::widgets::Block<'a> {
    let focused = app.focus == Focus::Thread;
    let theme = &app.theme;
    let base = if focused {
        theme.border_focused
    } else {
        theme.border_unfocused
    };
    let style = base.patch(theme.thread_pane_border);
    crate::ui::pane_block(title, focused, theme)
        .border_style(style)
        .title_style(style)
}

/// Draw the thread pane into `area`. Nothing is drawn while no thread is open.
pub fn render(frame: &mut Frame, area: Rect, app: &App) {
    let Some(pane) = app.thread.as_ref() else {
        return;
    };
    // The header says whether the user follows the thread.
    let following = app.own_user_id.as_deref().is_some_and(|id| {
        pane.messages
            .first()
            .is_some_and(|m| m.id == pane.parent_id && m.followed_by(id))
    });
    let title = if following {
        " Thread, following "
    } else {
        " Thread "
    };
    let block = crate::ui::with_typing(
        block(app, title),
        app,
        &pane.room,
        Some(&pane.parent_id),
        area.width,
    );
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let notice = app.theme.messages_notice;

    // A first page in flight or failed leaves the parent (when held) with a line under it: the
    // failure class only, never message text.
    let status = match pane.load {
        ThreadLoad::Loading => Some("Loading…".to_string()),
        ThreadLoad::Failed(error) => {
            Some(sanitize_line(&format!("Could not load thread: {error}")).into_owned())
        }
        ThreadLoad::Loaded => None,
    };
    let msgs = pane.messages.as_slice();
    if msgs.is_empty() {
        let text = status.unwrap_or_else(|| "No messages".to_string());
        frame.render_widget(Paragraph::new(Line::styled(text, notice)), inner);
        return;
    }

    let v = thread::view(app);
    let ctx = app.thread_row_ctx(msgs);
    let mut lines: Vec<Line> = Vec::new();
    let mut cursor_rows = 0..0;
    let joins = wrap::continuation_flags(msgs, &ctx);
    for (i, msg) in msgs.iter().enumerate() {
        let prev = i.checked_sub(1).map(|p| &msgs[p]);
        let (dividers, block) = wrap::block_lines(msg, prev, joins[i], inner.width, &ctx);
        if i == v.cursor {
            cursor_rows = lines.len() + dividers..lines.len() + block.len();
        }
        lines.extend(block);
    }
    if let Some(text) = status {
        lines.push(Line::styled(text, notice));
    }
    let highlight = if app.focus == Focus::Thread {
        app.theme.messages_cursor
    } else {
        app.theme.messages_cursor_unfocused
    };
    let window: Vec<Line> = lines
        .into_iter()
        .skip(v.top_row)
        .take(usize::from(inner.height))
        .collect();
    let first = cursor_rows.start.max(v.top_row);
    let end = cursor_rows.end.min(v.top_row + usize::from(inner.height));
    frame.render_widget(Paragraph::new(window), inner);
    for row in first..end {
        let y = inner.y + u16::try_from(row - v.top_row).unwrap_or(u16::MAX);
        frame
            .buffer_mut()
            .set_style(Rect::new(inner.x, y, inner.width, 1), highlight);
        crate::ui::emoji::keep_image_ids(frame.buffer_mut(), Rect::new(inner.x, y, inner.width, 1));
    }
}

#[cfg(test)]
mod tests {
    use crate::action::Action;
    use crate::api::ThreadPage;
    use crate::app::update::update;
    use crate::app::{App, Focus};
    use crate::data::{Message, MessageKind, RoomId, SendState};
    use crate::test_util::{press, render_buffer, render_to_string};
    use ratatui::layout::Size;
    use ratatui::style::Modifier;

    fn msg(id: &str, ts: i64, author: &str, body: &str) -> Message {
        Message {
            id: id.to_string(),
            room_id: RoomId("quiet".to_string()),
            author: author.to_string(),
            ts,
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
            quote: None,
            previews: Vec::new(),
            blocks: Vec::new(),
            attachments: Vec::new(),
        }
    }

    /// The fake-data app at `w` x `h` with `quiet` open and a thread of the newest message open and
    /// loaded: a parent with two replies, the last one also shown in the channel.
    fn app_with_thread(w: u16, h: u16) -> App {
        let mut app = App::with_fake_data(Size::new(w, h));
        let room = RoomId("quiet".to_string());
        app.messages.insert(
            room.clone(),
            vec![
                msg("0", 30, "bob", "before the thread"),
                Message {
                    tcount: 2,
                    tlm: Some(660),
                    followers: None,
                    refs: None,
                    quote: None,
                    previews: Vec::new(),
                    blocks: Vec::new(),
                    attachments: Vec::new(),
                    ..msg("1", 60, "alice", "deploy plan: who takes the rollback?")
                },
            ],
        );
        app.open_room(room.clone());
        press(&mut app, "gt");
        assert!(app.thread.is_some(), "the thread opened");
        update(
            &mut app,
            Action::ThreadLoaded {
                room,
                parent_id: "1".to_string(),
                offset: 0,
                parent: None,
                page: ThreadPage {
                    messages: vec![
                        Message {
                            tmid: Some("1".to_string()),
                            ..msg("2", 120, "bob", "I can take it")
                        },
                        Message {
                            tmid: Some("1".to_string()),
                            tshow: true,
                            ..msg("3", 660, "alice", "thanks, done")
                        },
                    ],
                    total: 2,
                },
            },
        );
        app
    }

    #[test]
    fn typing_in_the_thread_is_drawn_on_its_pane() {
        let mut app = app_with_thread(160, 24);
        update(
            &mut app,
            Action::RtTyping {
                room: RoomId("quiet".to_string()),
                thread: Some("1".to_string()),
                name: "bob".to_string(),
                typing: true,
            },
        );
        let screen = render_to_string(&app, 160, 24);
        let row = screen
            .lines()
            .find(|l| l.contains("bob is typing..."))
            .expect("drawn");
        let at = row.chars().count()
            - row
                .split("bob is typing")
                .nth(1)
                .expect("after")
                .chars()
                .count();
        assert!(at > 80, "on the right pane: {row}");
    }

    #[test]
    fn a_link_preview_is_drawn_under_a_thread_reply() {
        let mut app = app_with_thread(160, 24);
        let reply = app
            .thread
            .as_mut()
            .expect("thread")
            .messages
            .iter_mut()
            .find(|m| m.id == "2")
            .expect("reply");
        reply.body = "see https://example.com/post/1".to_string();
        reply.previews = vec![crate::data::LinkPreview {
            url: "https://example.com/post/1".to_string(),
            title: Some("Thread Preview Title".to_string()),
            description: None,
        }];
        let screen = crate::test_util::render_to_string(&app, 160, 24);
        assert!(
            screen.contains("> Thread Preview Title - example.com"),
            "{screen}"
        );
    }

    #[test]
    fn a_mention_in_a_thread_reply_is_highlighted_in_the_thread_pane() {
        let mut app = app_with_thread(160, 24);
        let thread = app.thread.as_mut().expect("thread");
        let reply = thread
            .messages
            .iter_mut()
            .find(|m| m.id == "2")
            .expect("reply");
        reply.body = "I can take it @alice".to_string();
        reply.refs = Some(crate::data::Refs {
            mentions: vec!["alice".to_string()],
            channels: Vec::new(),
        });
        let buffer = render_buffer(&app, 160, 24);
        // The thread pane is the right part of the screen: find the `@` there.
        let found: Vec<_> = (80..160)
            .flat_map(|x| (0..24).map(move |y| (x, y)))
            .filter(|&(x, y)| buffer[(x, y)].symbol() == "@")
            .collect();
        assert_eq!(found.len(), 1, "{found:?}");
        let (x, y) = found[0];
        let want = app.theme.messages_mention.fg;
        for dx in 0..6 {
            assert_eq!(Some(buffer[(x + dx, y)].fg), want, "cell {dx} of @alice");
        }
    }

    #[test]
    fn markdown_in_a_thread_reply_is_drawn_without_its_delimiters() {
        let mut app = app_with_thread(160, 24);
        let thread = app.thread.as_mut().expect("thread");
        let reply = thread
            .messages
            .iter_mut()
            .find(|m| m.id == "2")
            .expect("reply");
        reply.body = "take **QQQQ** and `ZZZZ`".to_string();
        let buffer = render_buffer(&app, 160, 24);
        let pane: Vec<(u16, u16)> = (80..160)
            .flat_map(|x| (0..24).map(move |y| (x, y)))
            .collect();
        let cells_of = |c: &str| -> Vec<(u16, u16)> {
            pane.iter()
                .copied()
                .filter(|&(x, y)| buffer[(x, y)].symbol() == c)
                .collect()
        };
        assert!(cells_of("*").is_empty() && cells_of("`").is_empty());
        let bold = cells_of("Q");
        assert_eq!(bold.len(), 4, "{bold:?}");
        assert!(
            bold.iter()
                .all(|&(x, y)| buffer[(x, y)].modifier.contains(Modifier::BOLD))
        );
        assert_eq!(cells_of("Z").len(), 4);
    }

    #[test]
    fn the_thread_pane_mention_stays_styled_on_the_cursor_row() {
        let mut app = app_with_thread(160, 24);
        app.focus = Focus::Thread;
        let thread = app.thread.as_mut().expect("thread");
        let last = thread.messages.len() - 1;
        thread.messages[last].body = "ok @bob".to_string();
        press(&mut app, "G");
        let buffer = render_buffer(&app, 160, 24);
        let found: Vec<_> = (80..160)
            .flat_map(|x| (0..24).map(move |y| (x, y)))
            .filter(|&(x, y)| buffer[(x, y)].symbol() == "@")
            .collect();
        assert_eq!(found.len(), 1, "{found:?}");
        let (x, y) = found[0];
        assert_eq!(Some(buffer[(x, y)].fg), app.theme.messages_mention.fg);
    }

    #[test]
    fn the_thread_sits_beside_the_messages_at_160_columns() {
        let app = app_with_thread(160, 24);
        let out = render_to_string(&app, 160, 24);
        assert!(out.contains("Thread"), "{out}");
        assert!(out.contains("I can take it"), "{out}");
        assert!(
            out.contains("before the thread"),
            "the message pane is still drawn: {out}"
        );
        insta::assert_snapshot!(out);
    }

    #[test]
    fn each_pane_has_its_own_input_bar_beside_the_messages() {
        let mut app = app_with_thread(160, 24);
        app.focus = Focus::Thread;
        press(&mut app, "ia thread reply<C-b>");
        let out = render_to_string(&app, 160, 24);
        assert!(out.contains("Reply in thread, also to channel"), "{out}");
        assert!(out.contains("a thread reply"), "{out}");
        assert!(out.contains("Input"), "the room bar stays: {out}");
        insta::assert_snapshot!(out);
    }

    #[test]
    fn markdown_in_the_thread_reply_bar_is_drawn_styled_without_its_delimiters() {
        let mut app = app_with_thread(160, 24);
        app.focus = Focus::Thread;
        press(&mut app, "isee **QQQQ** and `ZZZZ` now");
        let buffer = render_buffer(&app, 160, 24);
        let bar = app.areas().thread_input.expect("the thread bar");
        let row: Vec<_> = (bar.x + 1..bar.right() - 1)
            .map(|x| &buffer[(x, bar.y + 1)])
            .collect();
        let shown: String = row.iter().map(|c| c.symbol()).collect();
        assert!(shown.starts_with("see QQQQ and ZZZZ now"), "{shown:?}");
        let q: Vec<_> = row.iter().filter(|c| c.symbol() == "Q").collect();
        assert_eq!(q.len(), 4);
        assert!(q.iter().all(|c| c.modifier.contains(Modifier::BOLD)));
        let z: Vec<_> = row.iter().filter(|c| c.symbol() == "Z").collect();
        assert!(
            z.iter()
                .all(|c| c.fg == app.theme.messages_code.fg.unwrap())
        );
        assert_eq!(app.input.text(), "see **QQQQ** and `ZZZZ` now");
    }

    #[test]
    fn blocks_in_a_thread_reply_are_drawn_in_the_thread_pane() {
        let mut app = app_with_thread(160, 24);
        let thread = app.thread.as_mut().expect("thread");
        let reply = thread
            .messages
            .iter_mut()
            .find(|m| m.id == "2")
            .expect("reply");
        reply.body = "> QQQQ\n- ZZZZ".to_string();
        // The border is `\u{2502}` too, so the gutter is a glyph nothing else draws.
        app.theme.markers.quote = "\u{00a7}".to_string();
        let buffer = render_buffer(&app, 160, 24);
        let pane: Vec<(u16, u16)> = (80..160)
            .flat_map(|x| (0..24).map(move |y| (x, y)))
            .collect();
        let count = |c: &str| {
            pane.iter()
                .filter(|&&(x, y)| buffer[(x, y)].symbol() == c)
                .count()
        };
        assert_eq!(count("\u{00a7}"), 1, "one gutter");
        assert_eq!(count("\u{2022}"), 1, "one bullet");
        assert_eq!(count("Q"), 4);
        // The gutter, a space and the text; the `>` that was typed is not drawn.
        let (x, y) = *pane
            .iter()
            .find(|&&(x, y)| buffer[(x, y)].symbol() == "Q")
            .expect("the quoted text");
        assert_eq!(buffer[(x - 1, y)].symbol(), " ");
        assert_eq!(buffer[(x - 2, y)].symbol(), "\u{00a7}");
    }

    #[test]
    fn a_table_in_a_thread_reply_is_drawn_in_the_thread_pane() {
        let mut app = app_with_thread(160, 24);
        let thread = app.thread.as_mut().expect("thread");
        let reply = thread
            .messages
            .iter_mut()
            .find(|m| m.id == "2")
            .expect("reply");
        reply.body = "| QQQQ | WWWW |\n|---|---|\n| ZZZZ | VVVV |".to_string();
        let buffer = render_buffer(&app, 160, 24);
        let pane: Vec<(u16, u16)> = (80..160)
            .flat_map(|x| (0..24).map(move |y| (x, y)))
            .collect();
        let count = |c: &str| {
            pane.iter()
                .filter(|&&(x, y)| buffer[(x, y)].symbol() == c)
                .count()
        };
        assert_eq!(count("|"), 0, "the table syntax is not drawn");
        assert_eq!((count("Q"), count("Z")), (4, 4));
        let bold = |c: &str| {
            pane.iter()
                .filter(|&&(x, y)| buffer[(x, y)].symbol() == c)
                .all(|&(x, y)| buffer[(x, y)].modifier.contains(Modifier::BOLD))
        };
        assert!(bold("Q"), "the header is bold");
        assert!(!bold("Z"), "a row is not");
    }

    #[test]
    fn the_room_draft_and_the_thread_draft_show_at_once() {
        let mut app = app_with_thread(160, 24);
        app.focus = Focus::Messages;
        press(&mut app, "iroom draft<Esc>");
        app.focus = Focus::Thread;
        press(&mut app, "ithread draft<Esc>");
        let out = render_to_string(&app, 160, 24);
        assert!(out.contains("room draft"), "{out}");
        assert!(out.contains("thread draft"), "{out}");
    }

    #[test]
    fn one_shared_bar_names_the_thread_when_it_takes_the_pane_at_80_columns() {
        let mut app = app_with_thread(80, 24);
        app.focus = Focus::Thread;
        press(&mut app, "ihi");
        let out = render_to_string(&app, 80, 24);
        assert!(out.contains("Reply in thread"), "{out}");
        assert!(!out.contains("Input"), "{out}");
    }

    #[test]
    fn a_failed_reply_is_drawn_in_the_pane_with_the_failed_marker() {
        let mut app = app_with_thread(160, 24);
        app.focus = Focus::Thread;
        press(&mut app, "inot delivered<CR>");
        let id = app
            .thread
            .as_ref()
            .and_then(|p| p.messages.last())
            .map(|m| m.id.clone())
            .expect("the pending reply");
        update(
            &mut app,
            Action::SendFailed {
                room: RoomId("quiet".to_string()),
                id,
                error: crate::api::ApiError::Rejected,
            },
        );
        let out = render_to_string(&app, 160, 24);
        assert!(out.contains("not delivered"), "{out}");
        assert!(out.contains(&app.theme.markers.failed), "{out}");
        insta::assert_snapshot!(out);
    }

    /// The 160-column app with the parent's follower list and the own id set.
    fn followed_thread_app(followers: Vec<&str>) -> App {
        let mut app = app_with_thread(160, 24);
        app.own_user_id = Some("me".to_string());
        let list: Vec<String> = followers.into_iter().map(str::to_string).collect();
        for m in app
            .messages
            .get_mut(&RoomId("quiet".to_string()))
            .into_iter()
            .flatten()
            .chain(app.thread.iter_mut().flat_map(|p| p.messages.iter_mut()))
            .filter(|m| m.tcount > 0)
        {
            m.followers = Some(list.clone());
        }
        app
    }

    #[test]
    fn a_followed_thread_says_following_in_the_header_and_not_again_in_the_marker_row() {
        let app = followed_thread_app(vec!["me"]);
        let out = render_to_string(&app, 160, 24);
        assert!(out.contains("Thread, following"), "{out}");
        // The message pane's marker row says it; the thread pane's own does not repeat the title.
        let pane: Vec<&str> = out
            .lines()
            .map(|l| l.split('│').next_back().unwrap_or(""))
            .collect();
        let marker = pane
            .iter()
            .find(|l| l.contains("replies, last"))
            .expect("marker row");
        assert!(!marker.contains("following"), "{marker}");
        assert!(out.matches("following").count() == 2, "{out}");
        insta::assert_snapshot!(out);
    }

    #[test]
    fn the_pane_has_a_divider_only_where_the_day_changes() {
        let mut app = app_with_thread(160, 24);
        if let Some(pane) = app.thread.as_mut() {
            // The last reply comes the next day.
            if let Some(last) = pane.messages.last_mut() {
                last.ts += 86_400;
            }
        }
        let out = render_to_string(&app, 160, 24);
        let column: Vec<&str> = out
            .lines()
            .map(|l| l.rsplit('┃').nth(1).unwrap_or(""))
            .filter(|l| l.contains('─'))
            .collect();
        assert_eq!(
            column.len(),
            2,
            "one per day, none between messages: {column:?}"
        );
        assert!(column[0].contains("1970-01-01"), "{column:?}");
        assert!(column[1].contains("1970-01-02"), "{column:?}");
        // The header shows the hour only.
        assert!(!out.contains("1970-01-01 00:"), "{out}");
    }

    #[test]
    fn the_pane_groups_replies_by_one_author_and_off_turns_it_off() {
        let mut app = app_with_thread(160, 24);
        if let Some(pane) = app.thread.as_mut() {
            // Both replies by bob, a minute apart: the second continues the first.
            pane.messages[2].author = "bob".to_string();
            pane.messages[2].ts = 180;
        }
        let headers = |app: &App| {
            render_to_string(app, 160, 24)
                .lines()
                .map(|l| l.rsplit('┃').nth(1).unwrap_or("").to_string())
                .filter(|l| l.contains("bob"))
                .count()
        };
        assert_eq!(headers(&app), 1);
        app.settings.message_grouping_seconds = 0;
        assert_eq!(headers(&app), 2);
    }

    #[test]
    fn an_unfollowed_thread_has_no_follow_text() {
        let app = followed_thread_app(vec!["other"]);
        let out = render_to_string(&app, 160, 24);
        assert!(!out.contains("following"), "{out}");
        insta::assert_snapshot!(out);
    }

    #[test]
    fn the_thread_takes_the_message_pane_at_80_columns() {
        let app = app_with_thread(80, 24);
        let out = render_to_string(&app, 80, 24);
        assert!(out.contains("Thread"), "{out}");
        assert!(out.contains("I can take it"), "{out}");
        assert!(
            !out.contains("before the thread"),
            "the message pane is replaced: {out}"
        );
        insta::assert_snapshot!(out);
    }

    #[test]
    fn closing_brings_the_message_pane_back_unchanged() {
        let mut app = app_with_thread(80, 24);
        let open = render_to_string(&app, 80, 24);
        assert!(!open.contains("before the thread"));
        let before = {
            let mut closed = app_with_thread(80, 24);
            closed.thread = None;
            closed.focus = Focus::Messages;
            render_to_string(&closed, 80, 24)
        };
        press(&mut app, "<Esc>");
        assert!(app.thread.is_none());
        assert_eq!(render_to_string(&app, 80, 24), before);
        assert!(before.contains("before the thread"));
    }

    #[test]
    fn a_loading_and_a_failed_thread_say_so_without_message_text() {
        let mut app = app_with_thread(160, 24);
        app.thread.as_mut().unwrap().load = crate::app::thread::ThreadLoad::Loading;
        assert!(render_to_string(&app, 160, 24).contains("Loading"));
        app.thread.as_mut().unwrap().load =
            crate::app::thread::ThreadLoad::Failed(crate::api::ApiError::Rejected);
        let out = render_to_string(&app, 160, 24);
        assert!(out.contains("Could not load thread"), "{out}");
    }

    #[test]
    fn the_focused_pane_border_differs_from_the_unfocused_one() {
        let mut app = app_with_thread(160, 24);
        assert_eq!(app.focus, Focus::Thread);
        let focused = render_to_string(&app, 160, 24);
        app.focus = Focus::Messages;
        let unfocused = render_to_string(&app, 160, 24);
        assert_ne!(focused, unfocused, "thick borders mark the focused pane");
    }

    #[test]
    fn the_cursor_of_the_pane_is_highlighted_and_the_pane_border_is_themed() {
        let mut app = app_with_thread(160, 24);
        let buffer = render_buffer(&app, 160, 24);
        // The pane's cursor is on its first message (the parent): one row is reversed in the pane.
        let thread = app.areas().thread.expect("open");
        let reversed_rows = (thread.y..thread.bottom())
            .filter(|&y| {
                buffer[(thread.x + 3, y)]
                    .modifier
                    .contains(Modifier::REVERSED)
            })
            .count();
        assert!(reversed_rows >= 1, "the cursor row is highlighted");
        // A theme.toml colour on thread_pane.border reaches the border cells.
        app.theme.thread_pane_border =
            ratatui::style::Style::default().fg(ratatui::style::Color::Magenta);
        let buffer = render_buffer(&app, 160, 24);
        assert_eq!(
            buffer[(thread.x, thread.y)].fg,
            ratatui::style::Color::Magenta
        );
    }

    #[test]
    fn no_size_panics_with_a_thread_open() {
        for w in [0u16, 1, 10, 39, 40, 41, 80, 99, 100, 101, 160, 300] {
            for h in [0u16, 1, 7, 8, 9, 24, 60] {
                let mut app = app_with_thread(80, 24);
                app.size = Size::new(w, h);
                for focus in [Focus::Thread, Focus::Messages, Focus::Input, Focus::Sidebar] {
                    app.focus = focus;
                    let _ = render_to_string(&app, w, h);
                }
                // Motions and a resize in every size do not panic either.
                app.focus = Focus::Thread;
                for keys in ["j", "k", "G", "gg", "<C-d>", "<C-u>"] {
                    press(&mut app, keys);
                }
            }
        }
    }

    #[test]
    fn the_emoji_box_from_a_colon_in_the_threads_bar_sits_above_that_bar() {
        let mut app = app_with_thread(160, 24);
        app.focus = Focus::Thread;
        press(&mut app, "i");
        press(&mut app, ":");
        assert!(
            app.thread_bar_is_live(),
            "the thread's own bar is the live one"
        );
        assert!(app.emoji_box.is_some(), "the box opened");
        let out = render_to_string(&app, 160, 24);
        let lines: Vec<&str> = out.lines().collect();
        let title = lines
            .iter()
            .position(|l| l.contains(" Emoji "))
            .expect("title row");
        // The box is in the thread column (to the right), not over the room's bar on the left.
        let col = lines[title].find(" Emoji ").unwrap();
        assert!(col > 60, "the box starts in the thread column: {out}");
        insta::assert_snapshot!(out);
    }

    #[test]
    fn the_thread_pane_shows_the_dot_of_each_author() {
        use crate::data::Status;
        let mut app = app_with_thread(160, 24);
        app.presence = crate::app::presence::Presence::with(
            &[("alice", Status::Online), ("bob", Status::Busy)],
            false,
        );
        let screen = render_to_string(&app, 160, 24);
        // The parent in the room pane and again in the thread pane.
        assert!(screen.matches("alice \u{25cf}").count() >= 2, "{screen}");
        assert!(screen.contains("bob \u{25cf}"), "{screen}");
    }
}
