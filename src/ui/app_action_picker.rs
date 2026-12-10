//! The button picker (`app_action`): a small bordered panel centred at the top of the screen, one row
//! per button of the message's app blocks (for a poll, one per option).
//!
//! The content comes from `app::app_actions::view`; this only lays it out. The panel sits where the
//! room switcher does and takes its colours from the `picker_*` elements of theme.toml, so a theme
//! styles every overlay alike. It is as tall as its list (up to the switcher's height) and the window
//! of rows scrolls so the selection stays visible. The text is untrusted and goes through the
//! sanitizer before it is measured.

use crate::app::App;
use crate::app::app_actions;
use crate::ui::layout::Areas;
use crate::ui::link_picker::fit_middle;
use crate::ui::sanitize::sanitize_line;
use crate::ui::switcher::{panel, window_start};
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph};
use unicode_width::UnicodeWidthStr;

/// What follows the text of a menu option that waits for its second Enter.
const CONFIRM: &str = " - Enter again to confirm";

/// Draw the picker when it is open.
pub fn render(frame: &mut Frame, areas: &Areas, app: &App) {
    let Some(view) = app_actions::view(app) else {
        return;
    };
    let theme = &app.theme;
    let (full, _) = panel(areas);
    let wanted = u16::try_from(view.items.len() + 2).unwrap_or(u16::MAX);
    let area = Rect {
        height: wanted.min(full.height),
        ..full
    };
    frame.render_widget(Clear, area);

    let title = " Press ";
    let hint = " j/k move  Enter send  Esc close ";
    let mut block = Block::default()
        .borders(Borders::ALL)
        .border_style(theme.picker_border)
        .title(Span::styled(title, theme.picker_title));
    if usize::from(area.width) >= title.width() + hint.width() + 4 {
        block =
            block.title_bottom(Line::from(Span::styled(hint, theme.picker_hint)).right_aligned());
    }
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if inner.width == 0 || inner.height == 0 {
        return;
    }

    let width = usize::from(inner.width);
    let visible = usize::from(inner.height);
    let start = window_start(view.selected, visible, view.items.len());
    let lines: Vec<Line<'static>> = view
        .items
        .iter()
        .enumerate()
        .skip(start)
        .take(visible)
        .map(|(i, item)| {
            let clean = sanitize_line(item);
            let ask = (i == view.selected && view.confirming).then_some(CONFIRM);
            let room = width.saturating_sub(2 + ask.map_or(0, UnicodeWidthStr::width));
            let mut text = format!(" {}{}", fit_middle(clean.trim(), room), ask.unwrap_or(""));
            let pad = width.saturating_sub(text.width());
            text.push_str(&" ".repeat(pad));
            let style = if i == view.selected {
                theme.picker_item.patch(theme.picker_selected)
            } else {
                theme.picker_item
            };
            Line::from(Span::styled(text, style))
        })
        .collect();
    frame.render_widget(Paragraph::new(lines), inner);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Focus;
    use crate::data::{AppBlock, BlockAction, Message, Press, RoomId, SendState};
    use crate::test_util::{app_80x24, press, render_to_string, sample_message};

    pub(super) fn poll_app() -> App {
        let mut app = app_80x24();
        let general = RoomId("general".to_string());
        app.open_room(general.clone());
        let option = |text: &str, value: &str| AppBlock::Text {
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
        };
        let message = Message {
            room_id: general.clone(),
            send: SendState::Sent,
            ts: i64::MAX / 4,
            body: "Lunch?".to_string(),
            blocks: vec![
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
                },
                option("Pizza", "0"),
                AppBlock::Rule,
                option("Sushi", "1"),
                option("Salad", "2"),
            ],
            ..sample_message("m-poll")
        };
        app.messages.insert(general.clone(), vec![message]);
        app.msg_views.remove(&general);
        app.focus = Focus::Messages;
        app
    }

    #[test]
    fn the_picker_lists_the_options_and_marks_the_selected_one_80x24() {
        let mut app = poll_app();
        press(&mut app, "ga");
        let shown = render_to_string(&app, 80, 24);
        assert!(shown.contains("Pizza") && shown.contains("Sushi") && shown.contains("Salad"));
        insta::assert_snapshot!(shown);
    }

    #[test]
    fn a_menu_option_waiting_for_its_second_enter_says_so_80x24() {
        let mut app = poll_app();
        press(&mut app, "ga<CR>");
        let shown = render_to_string(&app, 80, 24);
        assert!(
            shown.contains("Finish the poll - Enter again to confirm"),
            "{shown}"
        );
        insta::assert_snapshot!(shown);
    }

    #[test]
    fn a_closed_picker_draws_nothing() {
        let app = poll_app();
        assert!(!render_to_string(&app, 80, 24).contains(" Press "));
    }
}
