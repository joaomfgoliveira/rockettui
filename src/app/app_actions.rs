//! Pressing a button of an app's message blocks (`app_action`, `ga`): the buttons of the message
//! under the cursor, in a picker (the options of a poll), and the chosen one sent to the app that
//! owns it as a UI Kit `blockAction` (`message-app-actions`).
//!
//! The picker is state on `App` like the link picker: it names the message by room and id and holds
//! only the selected row, so the list is rebuilt from the held message on every draw and when a
//! button is chosen. What is shown is therefore what is sent, even if a live update rewrites the
//! blocks under it, and `close_if_stale` closes it when the message has nothing left to press. While
//! it is open the reducer hands it every key.
//!
//! Option text, ids and values come from the server and are untrusted: they are never put in a
//! status text or in `Debug` output. The result of a press is not read: the app rewrites the message
//! and the realtime update draws it.
//!
//! Pure: no I/O and no `Frame`. Sending is `Effect::BlockAction`.

use crate::api::ApiError;
use crate::app::links::message_under_cursor;
use crate::app::{App, StatusMsg};
use crate::data::{AppBlock, Message, MessageKind, Press, RoomId};
use crate::effect::Effect;
use crate::input::key::Chord;
use crossterm::event::{KeyCode, KeyModifiers};

/// The message the picker was opened on, by room and id, and the selected row. `Debug` prints
/// nothing of it.
#[derive(Clone, PartialEq)]
pub struct AppActionPicker {
    pub room: RoomId,
    pub id: String,
    pub selected: usize,
    /// The row and the press a first Enter on a menu option asked to confirm: a second Enter on the
    /// same row with the same press sends it. Anything else leaves it unconfirmed.
    pub confirming: Option<(usize, Press)>,
}

impl std::fmt::Debug for AppActionPicker {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "AppActionPicker {{ selected: {} }}", self.selected)
    }
}

/// What the picker shows: the text of each row, in order, the selected row (always in range) and
/// whether it is waiting for the second Enter. `Debug` prints only the number of rows.
#[derive(Clone, PartialEq, Eq)]
pub struct View {
    pub items: Vec<String>,
    pub selected: usize,
    pub confirming: bool,
}

impl std::fmt::Debug for View {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "View {{ items: {}, selected: {}, confirming: {} }}",
            self.items.len(),
            self.selected,
            self.confirming
        )
    }
}

/// One row of the picker: its text, what choosing it sends, and whether it asks to be confirmed
/// first (an option of a menu does, a button does not).
struct Item<'a> {
    text: String,
    press: &'a Press,
    confirm: bool,
}

/// The rows of `message` that can be pressed, in the order it draws them: a button by the text of
/// its section (its own label for a section with no text), each option of a menu by its own text.
/// None for a system message or a deleted line.
fn pressable(message: &Message) -> Vec<Item<'_>> {
    if message.kind != MessageKind::Normal {
        return Vec::new();
    }
    let mut items = Vec::new();
    for block in &message.blocks {
        let AppBlock::Text {
            text,
            action: Some(action),
            ..
        } = block
        else {
            continue;
        };
        if let Some(press) = action.press.as_ref() {
            let shown = if text.trim().is_empty() {
                &action.label
            } else {
                text
            };
            items.push(Item {
                text: shown.clone(),
                press,
                confirm: false,
            });
        }
        items.extend(action.menu.iter().map(|option| Item {
            text: option.text.clone(),
            press: &option.press,
            confirm: true,
        }));
    }
    items
}

/// True when the message under the cursor has a button that can be pressed.
pub fn has_pressable_under_cursor(app: &App) -> bool {
    message_under_cursor(app).is_some_and(|(_, message)| !pressable(message).is_empty())
}

fn info(app: &mut App, text: &str) {
    app.status_msg = Some(StatusMsg::Info(text.to_string()));
}

/// `app_action`: open the picker on the message under the cursor, or say there is nothing to press.
pub fn open(app: &mut App) {
    let Some((room, message)) = message_under_cursor(app) else {
        return;
    };
    let id = message.id.clone();
    if pressable(message).is_empty() {
        info(app, "nothing to press in this message");
        return;
    }
    app.matcher.reset();
    app.app_action_picker = Some(AppActionPicker {
        room,
        id,
        selected: 0,
        confirming: None,
    });
}

/// What the picker shows now, or `None` when it is closed or its message has nothing left to press.
pub fn view(app: &App) -> Option<View> {
    let picker = app.app_action_picker.as_ref()?;
    let message = app
        .messages
        .get(&picker.room)?
        .iter()
        .find(|m| m.id == picker.id)?;
    let rows = pressable(message);
    if rows.is_empty() {
        return None;
    }
    let selected = picker.selected.min(rows.len() - 1);
    let confirming = picker
        .confirming
        .as_ref()
        .is_some_and(|(row, press)| *row == selected && *press == *rows[selected].press);
    let items = rows.into_iter().map(|item| item.text).collect();
    Some(View {
        items,
        selected,
        confirming,
    })
}

/// Close the picker when its message is gone or has no button left.
pub fn close_if_stale(app: &mut App) {
    if app.app_action_picker.is_some() && view(app).is_none() {
        app.app_action_picker = None;
    }
}

/// A key while the picker is open: `j`/`k`, the arrows and `<C-n>`/`<C-p>` move, Enter sends,
/// Esc, `q` and `<C-c>` close.
pub fn key(app: &mut App, chord: Chord) {
    let ctrl = |c: char| chord.code == KeyCode::Char(c) && chord.mods == KeyModifiers::CONTROL;
    let plain = |c: char| chord.code == KeyCode::Char(c) && chord.mods.is_empty();
    if ctrl('c') || plain('q') || (chord.code == KeyCode::Esc && chord.mods.is_empty()) {
        app.app_action_picker = None;
    } else if plain('j') || ctrl('n') || ctrl('j') || chord.code == KeyCode::Down {
        move_selection(app, true);
    } else if plain('k') || ctrl('p') || ctrl('k') || chord.code == KeyCode::Up {
        move_selection(app, false);
    } else if chord.code == KeyCode::Enter {
        choose(app);
    }
}

fn move_selection(app: &mut App, forward: bool) {
    let Some(view) = view(app) else {
        return;
    };
    let next = if forward {
        (view.selected + 1).min(view.items.len() - 1)
    } else {
        view.selected.saturating_sub(1)
    };
    if let Some(picker) = app.app_action_picker.as_mut() {
        picker.selected = next;
        picker.confirming = None;
    }
}

/// Enter: send the selected row's press and close the picker, except on a menu option, which first
/// asks for a second Enter (and keeps the picker open). One request per choice.
fn choose(app: &mut App) {
    let Some(picker) = app.app_action_picker.clone() else {
        return;
    };
    let Some(shown) = view(app) else {
        app.app_action_picker = None;
        return;
    };
    let Some(message) = app
        .messages
        .get(&picker.room)
        .and_then(|held| held.iter().find(|m| m.id == picker.id))
    else {
        return;
    };
    let Some(item) = pressable(message).into_iter().nth(shown.selected) else {
        return;
    };
    let press = item.press.clone();
    if item.confirm && !shown.confirming {
        if let Some(open) = app.app_action_picker.as_mut() {
            open.confirming = Some((shown.selected, press));
        }
        info(app, "press Enter again to confirm, Esc to cancel");
        return;
    }
    let (mid, tmid) = (message.id.clone(), message.tmid.clone());
    app.app_action_picker = None;
    app.local_seq += 1;
    let trigger_id = format!("{}t{}", app.id_prefix, app.local_seq);
    app.effects.push(Effect::BlockAction {
        room: picker.room,
        mid,
        tmid,
        press,
        trigger_id,
    });
    info(app, "sending...");
}

/// The answer to a press: a short fixed text. The message changes through the realtime update, not
/// here, so a success changes nothing else.
pub fn on_done(app: &mut App, result: Result<(), ApiError>) {
    app.status_msg = Some(match result {
        Ok(()) => StatusMsg::Info("sent".to_string()),
        Err(error) => StatusMsg::Error(format!("could not send it: {error}")),
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action::Action;
    use crate::app::Focus;
    use crate::app::update::update;
    use crate::data::{BlockAction, SendState};
    use crate::test_util::{app_80x24, press, sample_message};

    fn general() -> RoomId {
        RoomId("general".to_string())
    }

    fn option(text: &str, value: &str) -> AppBlock {
        AppBlock::Text {
            text: text.to_string(),
            dim: false,
            action: Some(BlockAction {
                label: "Vote".to_string(),
                press: Some(Press {
                    app_id: "poll-app".to_string(),
                    block_id: "b-1".to_string(),
                    action_id: "vote".to_string(),
                    value: serde_json::json!(value),
                }),
                menu: Vec::new(),
            }),
        }
    }

    fn app_with(blocks: Vec<AppBlock>, tmid: Option<&str>) -> App {
        let mut app = app_80x24();
        app.open_room(general());
        let message = Message {
            room_id: general(),
            send: SendState::Sent,
            ts: i64::MAX / 4,
            body: "Lunch?".to_string(),
            blocks,
            tmid: tmid.map(str::to_string),
            ..sample_message("m-poll")
        };
        app.messages.insert(general(), vec![message]);
        app.msg_views.remove(&general());
        app.focus = Focus::Messages;
        app
    }

    fn finish_entry() -> AppBlock {
        AppBlock::Text {
            text: "Lunch?".to_string(),
            dim: false,
            action: Some(BlockAction {
                label: "...".to_string(),
                press: None,
                menu: vec![crate::data::MenuOption {
                    text: "Finish the poll".to_string(),
                    press: Press {
                        app_id: "poll-app".to_string(),
                        block_id: "b-0".to_string(),
                        action_id: "finish".to_string(),
                        value: serde_json::json!("finish"),
                    },
                }],
            }),
        }
    }

    fn open_poll() -> App {
        app_with(
            vec![
                finish_entry(),
                AppBlock::Rule,
                option("Pizza", "0"),
                option("Sushi", "1"),
            ],
            None,
        )
    }

    fn poll() -> App {
        app_with(
            vec![
                option("Pizza", "0"),
                AppBlock::Rule,
                option("Sushi", "1"),
                option("Salad", "2"),
            ],
            None,
        )
    }

    fn sent(app: &App) -> Vec<&Effect> {
        app.effects
            .iter()
            .filter(|e| matches!(e, Effect::BlockAction { .. }))
            .collect()
    }

    fn status(app: &App) -> Option<String> {
        match &app.status_msg {
            Some(StatusMsg::Info(t) | StatusMsg::Error(t)) => Some(t.clone()),
            _ => None,
        }
    }

    #[test]
    fn the_picker_lists_the_buttons_in_the_order_the_message_draws_them() {
        let mut app = poll();
        press(&mut app, "ga");
        let view = view(&app).expect("the picker is open");
        assert_eq!(view.items, ["Pizza", "Sushi", "Salad"]);
        assert!(sent(&app).is_empty(), "nothing is sent until Enter");
    }

    #[test]
    fn enter_sends_the_chosen_button_once_and_closes_the_picker() {
        let mut app = poll();
        press(&mut app, "gaj<CR>");
        assert!(app.app_action_picker.is_none());
        let effects = sent(&app);
        assert_eq!(effects.len(), 1);
        let Effect::BlockAction {
            room,
            mid,
            tmid,
            press,
            trigger_id,
        } = effects[0]
        else {
            unreachable!()
        };
        assert_eq!((room, mid.as_str(), tmid), (&general(), "m-poll", &None));
        assert_eq!(press.value, serde_json::json!("1"));
        assert_eq!(press.action_id, "vote");
        assert!(trigger_id.starts_with(&app.id_prefix));
        assert_eq!(status(&app).as_deref(), Some("sending..."));
    }

    #[test]
    fn every_press_has_a_trigger_id_of_its_own() {
        let mut app = poll();
        press(&mut app, "ga<CR>ga<CR>");
        let ids: Vec<&String> = sent(&app)
            .into_iter()
            .map(|e| match e {
                Effect::BlockAction { trigger_id, .. } => trigger_id,
                _ => unreachable!(),
            })
            .collect();
        assert_eq!(ids.len(), 2);
        assert_ne!(ids[0], ids[1]);
    }

    #[test]
    fn escape_sends_nothing() {
        let mut app = poll();
        press(&mut app, "ga<Esc>");
        assert!(app.app_action_picker.is_none());
        assert!(sent(&app).is_empty());
    }

    #[test]
    fn the_motion_keys_stop_at_both_ends() {
        let mut app = poll();
        press(&mut app, "gakk");
        assert_eq!(view(&app).unwrap().selected, 0);
        press(&mut app, "jjjjj");
        assert_eq!(view(&app).unwrap().selected, 2);
        press(&mut app, "<Down><Up><C-p>");
        assert_eq!(view(&app).unwrap().selected, 0);
    }

    #[test]
    fn a_reply_in_a_thread_sends_the_thread_id() {
        let mut app = app_with(vec![option("Pizza", "0")], Some("parent-1"));
        press(&mut app, "ga<CR>");
        match sent(&app)[0] {
            Effect::BlockAction { tmid, .. } => assert_eq!(tmid.as_deref(), Some("parent-1")),
            _ => unreachable!(),
        }
    }

    #[test]
    fn a_message_with_nothing_to_press_says_so_and_opens_nothing() {
        let mut app = app_with(Vec::new(), None);
        press(&mut app, "ga");
        assert!(app.app_action_picker.is_none());
        assert_eq!(
            status(&app).as_deref(),
            Some("nothing to press in this message")
        );
        // A label with no ids (a menu, or a button with a confirmation) is not offered either.
        let mut app = app_with(
            vec![AppBlock::Text {
                text: "Pizza".to_string(),
                dim: false,
                action: Some(BlockAction::label("Vote")),
            }],
            None,
        );
        press(&mut app, "ga");
        assert!(app.app_action_picker.is_none());
    }

    #[test]
    fn a_section_with_no_text_is_listed_by_its_button_label() {
        let mut app = app_with(vec![option("", "0")], None);
        press(&mut app, "ga");
        assert_eq!(view(&app).unwrap().items, ["Vote"]);
    }

    #[test]
    fn a_system_message_or_a_deleted_line_offers_nothing() {
        for kind in [MessageKind::System, MessageKind::Deleted] {
            let mut app = poll();
            app.messages.get_mut(&general()).unwrap()[0].kind = kind;
            press(&mut app, "ga");
            assert!(app.app_action_picker.is_none());
        }
    }

    #[test]
    fn a_live_update_that_removes_the_buttons_closes_the_picker() {
        let mut app = poll();
        press(&mut app, "ga");
        let mut finished = app.messages[&general()][0].clone();
        finished.blocks = vec![AppBlock::Text {
            text: "Pizza".to_string(),
            dim: false,
            action: None,
        }];
        update(&mut app, Action::RtMessage(finished));
        assert!(app.app_action_picker.is_none());
    }

    #[test]
    fn a_live_update_that_rewrites_the_blocks_changes_what_enter_sends() {
        let mut app = poll();
        press(&mut app, "gaj");
        let mut rewritten = app.messages[&general()][0].clone();
        rewritten.blocks = vec![option("Only", "9")];
        update(&mut app, Action::RtMessage(rewritten));
        assert_eq!(view(&app).unwrap().items, ["Only"], "the row is clamped");
        press(&mut app, "<CR>");
        match sent(&app)[0] {
            Effect::BlockAction { press, .. } => {
                assert_eq!(press.value, serde_json::json!("9"));
            }
            _ => unreachable!(),
        }
    }

    #[test]
    fn the_answer_is_a_fixed_text_and_a_failure_names_only_the_error_kind() {
        let mut app = poll();
        update(&mut app, Action::BlockActionDone(Ok(())));
        assert_eq!(status(&app).as_deref(), Some("sent"));
        update(&mut app, Action::BlockActionDone(Err(ApiError::Rejected)));
        assert!(matches!(app.status_msg, Some(StatusMsg::Error(_))));
        assert!(status(&app).unwrap().starts_with("could not send it"));
    }

    #[test]
    fn debug_prints_nothing_of_the_message_or_the_buttons() {
        let mut app = poll();
        press(&mut app, "ga");
        let shown = format!(
            "{:?} {:?}",
            app.app_action_picker.as_ref().unwrap(),
            view(&app).unwrap()
        );
        assert!(
            !shown.contains("Pizza") && !shown.contains("m-poll"),
            "{shown}"
        );
    }

    #[test]
    fn the_finish_entry_comes_first_and_a_first_enter_only_asks() {
        let mut app = open_poll();
        press(&mut app, "ga");
        assert_eq!(
            view(&app).unwrap().items,
            ["Finish the poll", "Pizza", "Sushi"]
        );
        press(&mut app, "<CR>");
        assert!(sent(&app).is_empty(), "nothing is sent by the first Enter");
        assert!(app.app_action_picker.is_some(), "the picker stays open");
        assert!(view(&app).unwrap().confirming);
        assert_eq!(
            status(&app).as_deref(),
            Some("press Enter again to confirm, Esc to cancel")
        );
    }

    #[test]
    fn a_second_enter_sends_the_menu_value_once() {
        let mut app = open_poll();
        press(&mut app, "ga<CR><CR>");
        assert!(app.app_action_picker.is_none());
        let effects = sent(&app);
        assert_eq!(effects.len(), 1);
        match effects[0] {
            Effect::BlockAction { press, mid, .. } => {
                assert_eq!(press.action_id, "finish");
                assert_eq!(press.value, serde_json::json!("finish"));
                assert_eq!(mid, "m-poll");
            }
            _ => unreachable!(),
        }
    }

    #[test]
    fn moving_or_escape_cancels_the_confirmation() {
        let mut app = open_poll();
        press(&mut app, "ga<CR>jk");
        assert!(!view(&app).unwrap().confirming);
        press(&mut app, "<CR>");
        assert!(sent(&app).is_empty(), "the next Enter asks again");
        press(&mut app, "<Esc>");
        assert!(app.app_action_picker.is_none());
        assert!(sent(&app).is_empty());
    }

    #[test]
    fn a_vote_needs_no_confirmation() {
        let mut app = open_poll();
        press(&mut app, "gaj<CR>");
        assert_eq!(sent(&app).len(), 1);
    }

    #[test]
    fn a_live_change_of_the_list_cancels_the_confirmation() {
        let mut app = open_poll();
        press(&mut app, "ga<CR>");
        assert!(view(&app).unwrap().confirming);
        let mut changed = app.messages[&general()][0].clone();
        let AppBlock::Text {
            action: Some(action),
            ..
        } = &mut changed.blocks[0]
        else {
            unreachable!()
        };
        action.menu[0].press.block_id = "b-other".to_string();
        update(&mut app, Action::RtMessage(changed));
        assert!(!view(&app).unwrap().confirming);
        press(&mut app, "<CR>");
        assert!(sent(&app).is_empty(), "it asks again");
    }

    #[test]
    fn a_finished_poll_has_nothing_left_to_press() {
        let mut app = open_poll();
        press(&mut app, "ga");
        let mut finished = app.messages[&general()][0].clone();
        finished.blocks = vec![AppBlock::Text {
            text: "Lunch?".to_string(),
            dim: false,
            action: None,
        }];
        update(&mut app, Action::RtMessage(finished));
        assert!(app.app_action_picker.is_none());
    }
}
