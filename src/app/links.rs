//! Opening a link (`open_link`, `gx`): the links of the message under the cursor, in a picker, and the
//! chosen one in the user's own program.
//!
//! The picker is state on `App` like the channel picker: it names the message by room and id and holds
//! only the selected row, so the list is rebuilt from the held message on every draw and when a link
//! is chosen. What is shown is therefore what opens, even if a live edit changes the message under
//! it, and `close_if_stale` closes it when the message has no link left. While it is open the reducer
//! hands it every key.
//!
//! The picker always shows, also for one link: the text of a link can say one thing and its url
//! another, so the user sees where it goes before it opens. Only the links `ui::links::of_message`
//! lists, the ones that may be opened, are in it. The url is never put in a status notice or in
//! `Debug` output; it is drawn only in the picker (`ui::links`).
//!
//! Pure: no I/O and no `Frame`. Opening is `Effect::OpenUrl`, which runs the `[open] link` program.

use crate::app::{App, Focus, Mode, StatusMsg, messages, thread};
use crate::data::{Message, MessageKind, RoomId};
use crate::effect::{Effect, LinkUrl, OpenError};
use crate::input::key::Chord;
use crate::ui::links::{self as found, Link};
use crossterm::event::{KeyCode, KeyModifiers};

/// The message the picker was opened on, by room and id, and the selected row. `Debug` prints
/// nothing of it.
#[derive(Clone, PartialEq, Eq)]
pub struct LinkPicker {
    pub room: RoomId,
    pub id: String,
    pub selected: usize,
}

impl std::fmt::Debug for LinkPicker {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "LinkPicker {{ selected: {} }}", self.selected)
    }
}

/// What the picker shows: the links of its message that may be opened, in order, and the selected
/// row (always in range). `Debug` prints only the number of links.
#[derive(Clone, PartialEq, Eq)]
pub struct View {
    pub links: Vec<Link>,
    pub selected: usize,
}

impl std::fmt::Debug for View {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "View {{ links: {}, selected: {} }}",
            self.links.len(),
            self.selected
        )
    }
}

fn info(app: &mut App, text: &str) {
    app.status_msg = Some(StatusMsg::Info(text.to_string()));
}

fn error(app: &mut App, text: &str) {
    app.status_msg = Some(StatusMsg::Error(text.to_string()));
}

/// The message under the cursor when the messages or thread pane is focused in Normal mode, with its room: what
/// `open_link` acts on, and what the context popup checks before it lists the action.
pub fn message_under_cursor(app: &App) -> Option<(RoomId, &Message)> {
    if app.mode != Mode::Normal {
        return None;
    }
    let room = app.current_room.clone()?;
    let message = match app.focus {
        Focus::Messages => app
            .messages
            .get(&room)?
            .get(messages::view(app, &room).cursor)?,
        Focus::Thread => thread::under_pane_cursor(app, &room)?,
        _ => return None,
    };
    Some((room, message))
}

/// The links of `message` that may be opened: none for a system message or a deleted line.
fn openable(message: &Message) -> Vec<Link> {
    if message.kind == MessageKind::Normal {
        found::of_message(&message.body)
    } else {
        Vec::new()
    }
}

/// True when the message under the cursor has a link that may be opened: what the context popup
/// checks before it lists `open_link`.
pub fn has_link_under_cursor(app: &App) -> bool {
    message_under_cursor(app).is_some_and(|(_, message)| !openable(message).is_empty())
}

/// `open_link`: open the picker on the links of the message under the cursor. A message with no link,
/// or with links that all may not be opened, gets a status notice and nothing else changes. Anything
/// but the messages pane in Normal mode is a silent no-op.
pub fn open(app: &mut App) {
    let Some((room, message)) = message_under_cursor(app) else {
        return;
    };
    let id = message.id.clone();
    if openable(message).is_empty() {
        let any = message.kind == MessageKind::Normal && !found::found_in(&message.body).is_empty();
        info(
            app,
            if any {
                "none of the links in this message can be opened"
            } else {
                "no link to open in this message"
            },
        );
        return;
    }
    app.matcher.reset();
    app.link_picker = Some(LinkPicker {
        room,
        id,
        selected: 0,
    });
}

/// The picker's content now, `None` when it is closed or its message is gone or has no link left.
pub fn view(app: &App) -> Option<View> {
    let picker = app.link_picker.as_ref()?;
    let message = thread::held_message(app, &picker.room, &picker.id)?;
    let links = openable(message);
    if links.is_empty() {
        return None;
    }
    let selected = picker.selected.min(links.len() - 1);
    Some(View { links, selected })
}

/// Close the picker when it has nothing left to show. The reducer calls this after every action.
pub fn close_if_stale(app: &mut App) {
    if app.link_picker.is_some() && view(app).is_none() {
        app.link_picker = None;
    }
}

/// A key while the picker is open: it never reaches the keymap. `Esc`, `<C-c>` and `q` close it
/// without choosing, `j`, `<C-j>`, `<C-n>` and `Down` move down, `k`, `<C-k>`, `<C-p>` and `Up` move
/// up, and `Enter` opens the selected link. Nothing else does anything.
pub fn key(app: &mut App, chord: Chord) {
    let ctrl = |c: char| chord.code == KeyCode::Char(c) && chord.mods == KeyModifiers::CONTROL;
    let plain = |c: char| chord.code == KeyCode::Char(c) && chord.mods.is_empty();
    if ctrl('c') || plain('q') || (chord.code == KeyCode::Esc && chord.mods.is_empty()) {
        app.link_picker = None;
    } else if plain('j') || ctrl('n') || ctrl('j') || chord.code == KeyCode::Down {
        move_selection(app, true);
    } else if plain('k') || ctrl('p') || ctrl('k') || chord.code == KeyCode::Up {
        move_selection(app, false);
    } else if chord.code == KeyCode::Enter {
        choose(app);
    }
}

/// One row down (`forward`) or up, stopping at either end.
fn move_selection(app: &mut App, forward: bool) {
    let Some(view) = view(app) else {
        return;
    };
    let next = if forward {
        (view.selected + 1).min(view.links.len() - 1)
    } else {
        view.selected.saturating_sub(1)
    };
    if let Some(picker) = app.link_picker.as_mut() {
        picker.selected = next;
    }
}

/// `Enter`: close the picker and start the `[open] link` program on the selected link, which is
/// looked up in the message as it is now, so what was shown is what opens.
fn choose(app: &mut App) {
    let Some(shown) = view(app) else {
        app.link_picker = None;
        return;
    };
    app.link_picker = None;
    let Some(link) = shown.links.into_iter().nth(shown.selected) else {
        return;
    };
    let command = app.settings.open.link_command();
    app.effects.push(Effect::OpenUrl {
        command,
        url: LinkUrl::new(link.url),
    });
    info(app, "opening link...");
}

/// The program was started, or not. The words are fixed: nothing of the link is in them.
pub fn on_opened(app: &mut App, result: Result<(), OpenError>) {
    match result {
        Ok(()) => info(app, "link opened"),
        Err(OpenError::CannotStart) => error(app, "could not start the program"),
        Err(OpenError::ExitedWithError) => error(app, "the program exited with an error"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action::Action;
    use crate::app::update::update;
    use crate::data::{Message, SendState};
    use crate::test_util::{app_80x24, press, sample_message};

    fn general() -> RoomId {
        RoomId("general".to_string())
    }

    /// An app in `general` whose only message has `body`, with the messages pane focused.
    fn app_with(body: &str) -> App {
        let mut app = app_80x24();
        app.open_room(general());
        let message = Message {
            room_id: general(),
            send: SendState::Sent,
            ts: i64::MAX / 4,
            body: body.to_string(),
            ..sample_message("m-link")
        };
        app.messages.insert(general(), vec![message]);
        app.msg_views.remove(&general());
        app.focus = Focus::Messages;
        app
    }

    fn status(app: &App) -> Option<String> {
        match &app.status_msg {
            Some(StatusMsg::Info(t) | StatusMsg::Error(t)) => Some(t.clone()),
            _ => None,
        }
    }

    fn opened(app: &App) -> Vec<(Vec<String>, String)> {
        app.effects
            .iter()
            .filter_map(|e| match e {
                Effect::OpenUrl { command, url } => {
                    Some((command.clone(), url.as_str().to_string()))
                }
                _ => None,
            })
            .collect()
    }

    #[test]
    fn gx_opens_the_picker_on_a_message_in_the_thread_pane() {
        let mut app = app_with("parent without a link");
        app.messages.get_mut(&general()).unwrap()[0].tcount = 1;
        press(&mut app, "gt");
        assert_eq!(app.focus, Focus::Thread);
        let pane = app.thread.as_mut().expect("thread open");
        pane.messages = vec![Message {
            room_id: general(),
            send: SendState::Sent,
            body: "reply [docs](https://example.com/d)".to_string(),
            ..sample_message("r-1")
        }];
        pane.view = Default::default();
        press(&mut app, "gx");
        assert_eq!(view(&app).expect("picker open").links.len(), 1);
        press(&mut app, "<CR>");
        assert_eq!(opened(&app).len(), 1);
    }

    const THREE: &str = "[one](https://a.example/1) [two](https://b.example/2) https://c.example/3";

    #[test]
    fn one_link_still_shows_the_picker_and_nothing_opens_until_enter() {
        let mut app = app_with("see [docs](https://example.com/d)");
        press(&mut app, "gx");
        let view = view(&app).expect("the picker is open");
        assert_eq!(view.links.len(), 1);
        assert_eq!(view.links[0].text, "docs");
        assert_eq!(view.links[0].url, "https://example.com/d");
        assert!(opened(&app).is_empty(), "nothing opens yet");
        press(&mut app, "<CR>");
        assert!(app.link_picker.is_none());
        assert_eq!(opened(&app).len(), 1);
    }

    #[test]
    fn choosing_the_third_link_opens_it_with_the_link_program() {
        let mut app = app_with(THREE);
        app.settings.open.link = Some(vec!["firefox".to_string(), "--new-tab".to_string()]);
        press(&mut app, "gxjj<CR>");
        assert_eq!(
            opened(&app),
            vec![(
                vec!["firefox".to_string(), "--new-tab".to_string()],
                "https://c.example/3".to_string()
            )]
        );
        assert_eq!(status(&app).as_deref(), Some("opening link..."));
        assert!(app.link_picker.is_none());
    }

    #[test]
    fn the_program_falls_back_to_the_default_then_the_platform_opener() {
        let mut app = app_with("https://a.example/1");
        press(&mut app, "gx<CR>");
        assert_eq!(
            opened(&app)[0].0,
            vec![crate::config::settings::platform_opener().to_string()]
        );
        let mut app = app_with("https://a.example/1");
        app.settings.open.default = Some(vec!["my-opener".to_string()]);
        press(&mut app, "gx<CR>");
        assert_eq!(opened(&app)[0].0, vec!["my-opener".to_string()]);
    }

    #[test]
    fn the_motion_keys_stop_at_both_ends() {
        let mut app = app_with(THREE);
        press(&mut app, "gxkk");
        assert_eq!(view(&app).unwrap().selected, 0);
        press(&mut app, "jjjjj");
        assert_eq!(view(&app).unwrap().selected, 2);
        press(&mut app, "<Down><Up><C-p>");
        assert_eq!(view(&app).unwrap().selected, 0);
        press(&mut app, "<C-n><C-j>");
        assert_eq!(view(&app).unwrap().selected, 2);
    }

    #[test]
    fn escape_q_and_ctrl_c_close_it_without_opening() {
        for keys in ["<Esc>", "q", "<C-c>"] {
            let mut app = app_with(THREE);
            press(&mut app, "gxj");
            press(&mut app, keys);
            assert!(app.link_picker.is_none(), "{keys}");
            assert!(opened(&app).is_empty(), "{keys}");
        }
    }

    #[test]
    fn other_keys_do_nothing_while_the_picker_is_open() {
        let mut app = app_with(THREE);
        press(&mut app, "gx");
        let before = app.link_picker.clone();
        press(&mut app, "ddi:x");
        assert_eq!(app.link_picker, before);
        assert_eq!(app.mode, Mode::Normal);
        assert!(app.confirm.is_none(), "no delete prompt");
        assert!(opened(&app).is_empty());
    }

    #[test]
    fn a_message_without_a_link_says_so_and_changes_nothing() {
        let mut app = app_with("plain words and file.txt");
        press(&mut app, "gx");
        assert!(app.link_picker.is_none());
        assert_eq!(
            status(&app).as_deref(),
            Some("no link to open in this message")
        );
        assert!(opened(&app).is_empty());
    }

    #[test]
    fn links_that_may_not_be_opened_are_not_offered_and_the_notice_says_so() {
        let mut app = app_with("[x](javascript:alert(1)) [y](file:///etc/passwd)");
        press(&mut app, "gx");
        assert!(app.link_picker.is_none());
        assert_eq!(
            status(&app).as_deref(),
            Some("none of the links in this message can be opened")
        );
        // A mix offers only the ones that may open.
        let mut app =
            app_with("[x](javascript:alert(1)) [ok](https://ok.example) [m](mailto:a@example.com)");
        press(&mut app, "gx");
        let urls: Vec<String> = view(&app)
            .unwrap()
            .links
            .into_iter()
            .map(|l| l.url)
            .collect();
        assert_eq!(urls, ["https://ok.example", "mailto:a@example.com"]);
    }

    #[test]
    fn a_system_message_and_a_deleted_line_have_no_links() {
        for kind in [MessageKind::System, MessageKind::Deleted] {
            let mut app = app_with("https://a.example/1");
            app.messages.get_mut(&general()).unwrap()[0].kind = kind;
            press(&mut app, "gx");
            assert!(app.link_picker.is_none(), "{kind:?}");
            assert!(!has_link_under_cursor(&app), "{kind:?}");
        }
    }

    #[test]
    fn another_pane_or_mode_does_nothing() {
        let mut app = app_with(THREE);
        app.focus = Focus::Sidebar;
        press(&mut app, "gx");
        assert!(app.link_picker.is_none());
        assert_eq!(status(&app), None);
        let mut app = app_with(THREE);
        press(&mut app, "i");
        press(&mut app, "gx");
        assert!(app.link_picker.is_none());
        assert_eq!(app.input.text(), "gx", "typed as text in Insert mode");
    }

    #[test]
    fn a_live_edit_changes_what_is_shown_and_what_opens_together() {
        let mut app = app_with(THREE);
        press(&mut app, "gxj");
        assert_eq!(view(&app).unwrap().links[1].url, "https://b.example/2");
        // The message is edited: the middle link is gone and the picker follows.
        app.messages.get_mut(&general()).unwrap()[0].body =
            "[one](https://a.example/1) https://c.example/3".to_string();
        update(&mut app, Action::Clock(0));
        let shown = view(&app).unwrap();
        assert_eq!(shown.links.len(), 2);
        press(&mut app, "<CR>");
        assert_eq!(opened(&app)[0].1, shown.links[shown.selected].url);
        // An edit that removes every link closes the picker.
        let mut app = app_with(THREE);
        press(&mut app, "gx");
        app.messages.get_mut(&general()).unwrap()[0].body = "no links now".to_string();
        update(&mut app, Action::Clock(0));
        assert!(app.link_picker.is_none());
    }

    #[test]
    fn the_message_leaving_the_room_closes_the_picker() {
        let mut app = app_with(THREE);
        press(&mut app, "gx");
        app.messages.get_mut(&general()).unwrap().clear();
        update(&mut app, Action::Clock(0));
        assert!(app.link_picker.is_none());
    }

    #[test]
    fn the_result_of_the_program_is_told_in_fixed_words() {
        let mut app = app_with(THREE);
        on_opened(&mut app, Ok(()));
        assert_eq!(status(&app).as_deref(), Some("link opened"));
        on_opened(&mut app, Err(OpenError::CannotStart));
        assert_eq!(status(&app).as_deref(), Some("could not start the program"));
        on_opened(&mut app, Err(OpenError::ExitedWithError));
        assert_eq!(
            status(&app).as_deref(),
            Some("the program exited with an error")
        );
    }

    #[test]
    fn no_notice_and_no_debug_output_holds_a_link() {
        let mut app = app_with("[SENTINEL-TEXT](https://SENTINEL-URL.example/SENTINEL-PATH)");
        let mut shown = Vec::new();
        press(&mut app, "gx");
        shown.push(format!("{:?}", app.link_picker));
        shown.push(format!("{:?}", view(&app)));
        shown.extend(status(&app));
        press(&mut app, "<CR>");
        shown.extend(status(&app));
        shown.push(format!("{:?}", app.effects));
        shown.push(format!("{:?}", Action::LinkOpened(Ok(()))));
        for result in [
            Ok(()),
            Err(OpenError::CannotStart),
            Err(OpenError::ExitedWithError),
        ] {
            on_opened(&mut app, result);
            shown.extend(status(&app));
        }
        for text in &shown {
            assert!(!text.contains("SENTINEL"), "{text}");
        }
        assert!(shown.iter().any(|t| t.contains("LinkUrl(<")), "{shown:?}");
    }
}
