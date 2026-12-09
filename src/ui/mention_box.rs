//! The mention box: the list that `@` and `#` open in Insert mode, drawn as a bordered panel that
//! ends at the top edge of the live input bar so the draft stays visible.
//!
//! The content comes from `app::mention::view` (entries, selection, search); this only lays it
//! out. Each entry is drawn in the style of its kind, taken from the theme elements that already
//! style mentions in text (`messages.mention`, `messages.mention_group`, `messages.channel`), so
//! no theme element is added and a user's `theme.toml` recolours the box as it recolours the text.
//! The selected entry is the same style reversed, which stands out in any theme. A real name is
//! the same style dimmed. Every name was made safe before it got here and goes through the
//! sanitizer again. The hardware cursor sits after the typed search.

use crate::app::App;
use crate::app::mention::{self, Entry, EntryKind};
use crate::ui::layout::Areas;
use crate::ui::mention::Kind;
use crate::ui::picker::above_live_bar;
use crate::ui::sanitize::sanitize_line;
use crate::ui::wrap::fit_author;
use ratatui::Frame;
use ratatui::layout::{Position, Rect};
use ratatui::style::Modifier;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph};
use unicode_width::UnicodeWidthStr;

/// Rows of text the panel has, borders excluded: the search line and up to eight entries.
const MAX_INNER_HEIGHT: u16 = 9;

/// What the panel says when nothing matches the search.
const NO_MATCH: &str = "no match";

/// The hint on the bottom border, shown only when the border has room for it.
const HINT: &str = " arrows move  Enter insert  Esc close ";

/// The marker of the selected entry; the others get as many blanks.
const MARK: &str = "> ";

fn panel(app: &App, areas: &Areas) -> (Rect, Rect) {
    above_live_bar(app, areas, MAX_INNER_HEIGHT)
}

fn kind_of(entry: &Entry) -> Kind {
    match entry.kind {
        EntryKind::Person => Kind::User,
        EntryKind::Group => Kind::Group,
        EntryKind::Room => Kind::Channel,
    }
}

/// Where the hardware cursor goes: on the search line, after what was typed.
pub fn cursor_position(app: &App, areas: &Areas) -> Option<Position> {
    let view = mention::view(app)?;
    let (_, inner) = panel(app, areas);
    if inner.width == 0 || inner.height == 0 {
        return None;
    }
    let typed = sanitize_line(&view.query).width();
    let x = inner.x + u16::try_from(1 + typed).unwrap_or(u16::MAX);
    Some(Position::new(x.min(inner.x + inner.width - 1), inner.y))
}

/// Draw the box when it is open.
pub fn render(frame: &mut Frame, areas: &Areas, app: &App) {
    let Some(view) = mention::view(app) else {
        return;
    };
    let theme = &app.theme;
    let (area, inner) = panel(app, areas);
    frame.render_widget(Clear, area);
    let title = match view.sigil {
        mention::Sigil::At => " Mention ",
        mention::Sigil::Hash => " Room ",
    };
    let mut block = Block::default()
        .borders(Borders::ALL)
        .border_style(theme.picker_border)
        .title(Span::styled(title, theme.picker_title));
    if usize::from(area.width) >= title.width() + HINT.width() + 4 {
        block =
            block.title_bottom(Line::from(Span::styled(HINT, theme.picker_hint)).right_aligned());
    }
    frame.render_widget(block, area);
    if inner.width == 0 || inner.height == 0 {
        return;
    }
    let width = usize::from(inner.width);

    // The search line: the sigil and what was typed, cut to the width.
    let query = sanitize_line(&view.query).into_owned();
    let typed = fit_author(&query, width.saturating_sub(1)).into_owned();
    let mut lines: Vec<Line<'static>> = vec![Line::from(vec![
        Span::styled(view.sigil.char().to_string(), theme.picker_item),
        Span::styled(typed, theme.picker_input),
    ])];

    let rows = usize::from(inner.height).saturating_sub(1);
    if view.entries.is_empty() {
        if rows > 0 {
            lines.push(Line::from(Span::styled(
                format!("{}{NO_MATCH}", " ".repeat(MARK.width())),
                theme.picker_hint,
            )));
        }
    } else {
        // The window of entries that keeps the selection in view.
        let start = if view.selected < rows {
            0
        } else {
            view.selected + 1 - rows
        };
        // The real names line up in one column, after the widest name of all the entries (not just
        // the visible ones, so the column does not move while the list scrolls).
        let widest = view
            .entries
            .iter()
            .map(|e| sanitize_line(&e.name).width())
            .max()
            .unwrap_or(0);
        // The dot cell sits between the names and the real names. It is reserved for every entry
        // of the box of people, and left out when the dots are off, for a box of rooms, or when
        // the box cannot hold the widest name and the cell (so no entry is cut shorter for it).
        let dotted = app.settings.author_presence
            && view.sigil == mention::Sigil::At
            && width.saturating_sub(MARK.width()) >= widest + 1 + theme.presence_width();
        for (at, entry) in view.entries.iter().enumerate().skip(start).take(rows) {
            lines.push(entry_line(
                entry,
                at == view.selected,
                width,
                widest,
                dotted,
                app,
            ));
        }
    }
    frame.render_widget(Paragraph::new(lines), inner);
    if let Some(position) = cursor_position(app, areas) {
        frame.set_cursor_position(position);
    }
}

/// One entry: the marker, the name in the style of its kind padded to `name_col` columns, then,
/// when `dotted`, one space and the presence cell, and the real name dimmed after it, cut to the
/// width. The selected entry is reversed, but its dot keeps the style of its status.
///
/// A person's cell holds the dot of their status when it is known; `@here`, `@all` and a person
/// with no known status get blanks of the same width, so the real names line up.
fn entry_line(
    entry: &Entry,
    selected: bool,
    width: usize,
    name_col: usize,
    dotted: bool,
    app: &App,
) -> Line<'static> {
    let style = kind_of(entry).style(&app.theme);
    let (name_style, real_style) = if selected {
        (
            style.add_modifier(Modifier::REVERSED | Modifier::BOLD),
            style.add_modifier(Modifier::REVERSED),
        )
    } else {
        (style, style.add_modifier(Modifier::DIM))
    };
    let mark = if selected {
        MARK.to_string()
    } else {
        " ".repeat(MARK.width())
    };
    let room = width.saturating_sub(mark.width());
    let name = fit_author(&sanitize_line(&entry.name), room).into_owned();
    let mut spans = vec![
        Span::styled(mark, if selected { name_style } else { style }),
        Span::styled(name.clone(), name_style),
    ];
    if dotted {
        let blank = if selected {
            style.add_modifier(Modifier::REVERSED)
        } else {
            style
        };
        let status = match entry.kind {
            EntryKind::Person => app.presence.get(&entry.name),
            _ => None,
        };
        spans.push(Span::styled(
            " ".repeat(name_col.saturating_sub(name.width()) + 1),
            blank,
        ));
        spans.extend(app.theme.presence_cell(status, blank));
        let left = room.saturating_sub(name_col + 1 + app.theme.presence_width());
        if let Some(real) = entry.real.as_deref()
            && left > 0
        {
            let real = fit_author(&sanitize_line(real), left).into_owned();
            spans.push(Span::styled(real, real_style));
        }
    } else if let Some(real) = entry.real.as_deref() {
        // Pad to the column of the widest name, then two blanks.
        let pad = name_col.min(room).saturating_sub(name.width()) + 2;
        let left = room.saturating_sub(name.width() + pad);
        if left > 0 {
            let real = fit_author(&sanitize_line(real), left).into_owned();
            spans.push(Span::styled(
                format!("{}{real}", " ".repeat(pad)),
                real_style,
            ));
        }
    }
    Line::from(spans)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::mention::RoomMembers;
    use crate::app::{Focus, Mode};
    use crate::data::Member;
    use crate::test_util::{app_80x24, press, render_buffer, render_to_string};
    use ratatui::style::Color;

    /// An app in Insert mode on its first room, whose members are `members`, and the user `me`.
    fn app_with(members: &[(&str, Option<&str>)]) -> App {
        let mut app = app_80x24();
        let room = app.rooms[0].id.clone();
        app.current_room = Some(room.clone());
        app.own_username = Some("me".to_string());
        let list = members
            .iter()
            .map(|(username, name)| Member {
                username: (*username).to_string(),
                name: name.map(str::to_string),
            })
            .collect();
        app.members.insert(
            room,
            RoomMembers {
                list: Some(list),
                fetched_at: 0,
                in_flight: false,
                failed_at: None,
            },
        );
        app.focus = Focus::Input;
        app.mode = Mode::Insert;
        app.effects.clear();
        app
    }

    fn people() -> App {
        app_with(&[
            ("bob", Some("Roberto Dias")),
            ("bobby", None),
            ("carol", Some("Carolina")),
            ("me", None),
        ])
    }

    fn type_text(app: &mut App, text: &str) {
        for c in text.chars() {
            press(app, &c.to_string());
        }
    }

    #[test]
    fn people_are_listed_under_a_search_line() {
        let mut app = people();
        type_text(&mut app, "@bo");
        insta::assert_snapshot!(render_to_string(&app, 80, 24));
    }

    #[test]
    fn rooms_are_listed_in_their_own_box() {
        let mut app = people();
        type_text(&mut app, "#");
        insta::assert_snapshot!(render_to_string(&app, 80, 24));
    }

    #[test]
    fn a_search_that_matches_nothing_says_so() {
        let mut app = people();
        type_text(&mut app, "@zzz");
        let screen = render_to_string(&app, 80, 24);
        assert!(screen.contains("no match"), "{screen}");
        insta::assert_snapshot!(screen);
    }

    #[test]
    fn the_box_fits_a_narrow_screen_and_the_smallest_size() {
        for (w, h) in [(40, 14), (40, 8)] {
            let mut app = people();
            app.size = ratatui::layout::Size::new(w, h);
            type_text(&mut app, "@b");
            let screen = render_to_string(&app, w, h);
            assert!(screen.contains(" Mention "), "{w}x{h}\n{screen}");
            assert!(screen.contains("@b"), "{w}x{h}\n{screen}");
            insta::assert_snapshot!(format!("{w}x{h}"), screen);
        }
    }

    /// The foreground and modifiers of the first cell of `text` inside the box (below its title
    /// row), so a name that also appears in the messages above is not the one found.
    fn cell_of(app: &App, text: &str) -> (Color, Modifier) {
        let buffer = render_buffer(app, 80, 24);
        let lines: Vec<String> = (0..buffer.area.height)
            .map(|y| {
                (0..buffer.area.width)
                    .map(|x| buffer[(x, y)].symbol().to_string())
                    .collect::<String>()
            })
            .collect();
        let title = lines
            .iter()
            .position(|l| l.contains(" Mention ") || l.contains(" Room "))
            .expect("the box is on the screen");
        for (y, line) in lines.iter().enumerate().skip(title + 1) {
            if let Some(at) = line.find(text) {
                let x = line[..at].chars().count();
                let cell = &buffer[(x as u16, y as u16)];
                return (cell.fg, cell.modifier);
            }
        }
        panic!("{text:?} is not in the box");
    }

    #[test]
    fn each_kind_is_drawn_in_the_style_of_its_kind() {
        let mut app = people();
        press(&mut app, "@");
        let t = app.theme.clone();
        // The second entry onwards are not selected: here is the selected first row.
        let (person, _) = cell_of(&app, "carol");
        let (group, _) = cell_of(&app, "all");
        assert_eq!(person, t.messages_mention.fg.unwrap());
        assert_eq!(group, t.messages_mention_group.fg.unwrap());
        assert_ne!(person, group, "two kinds, two colours");
        let mut app = people();
        press(&mut app, "#");
        let (room, _) = cell_of(&app, "general");
        assert_eq!(room, t.messages_channel.fg.unwrap());
        assert_ne!(room, person);
    }

    #[test]
    fn a_theme_override_recolours_the_box() {
        let config = crate::test_util::config_from_theme("[messages.mention]\nfg = 3\n");
        let mut app = crate::test_util::app_with_config(config, 80, 24);
        let room = app.rooms[0].id.clone();
        app.current_room = Some(room.clone());
        app.members.insert(
            room,
            RoomMembers {
                list: Some(vec![Member {
                    username: "carol".to_string(),
                    name: None,
                }]),
                ..RoomMembers::default()
            },
        );
        app.focus = Focus::Input;
        app.mode = Mode::Insert;
        press(&mut app, "@");
        let (person, _) = cell_of(&app, "carol");
        assert_eq!(Some(person), app.theme.messages_mention.fg);
        assert_eq!(person, Color::Indexed(3));
    }

    #[test]
    fn the_selected_entry_is_marked_and_reversed_and_the_real_name_is_dim() {
        let mut app = people();
        type_text(&mut app, "@bo");
        let screen = render_to_string(&app, 80, 24);
        assert!(screen.contains("> bob"), "{screen}");
        let (_, selected) = cell_of(&app, "bob");
        assert!(selected.contains(Modifier::REVERSED));
        let (_, other) = cell_of(&app, "bobby");
        assert!(!other.contains(Modifier::REVERSED));
        // Move down: the marker follows.
        press(&mut app, "<Down>");
        let screen = render_to_string(&app, 80, 24);
        assert!(screen.contains("> bobby"), "{screen}");
        // A real name is dimmer than its username.
        let (_, real) = cell_of(&app, "Roberto");
        assert!(real.contains(Modifier::DIM), "{real:?}");
    }

    #[test]
    fn the_box_ends_at_the_top_of_the_input_bar_and_keeps_one_height() {
        let mut app = people();
        press(&mut app, "@");
        let areas = crate::ui::layout::areas_with_thread(
            ratatui::layout::Rect::new(0, 0, 80, 24),
            app.settings.sidebar_width,
            app.input_rows(),
            app.thread_input_rows(),
            app.column_open(),
        );
        let (area, _) = panel(&app, &areas);
        assert_eq!(area.y + area.height, areas.input.y);
        assert_eq!((area.x, area.width), (areas.input.x, areas.input.width));
        // The same height with one match as with many.
        type_text(&mut app, "carol");
        let (again, _) = panel(&app, &areas);
        assert_eq!(again, area);
    }

    #[test]
    fn a_hostile_name_is_never_drawn_raw() {
        let mut app = app_with(&[
            ("ok", Some("Fine \u{1b}[31mName\u{7}")),
            ("bad\u{1b}[2J", None),
        ]);
        press(&mut app, "@");
        let screen = render_to_string(&app, 80, 24);
        assert!(!screen.contains('\u{1b}') && !screen.contains('\u{7}'));
        assert!(!screen.contains("bad"), "an invalid name is not offered");
        assert!(screen.contains("ok"));
    }

    #[test]
    fn the_cursor_sits_after_the_typed_search() {
        let mut app = people();
        type_text(&mut app, "@bo");
        let areas = crate::ui::layout::areas_with_thread(
            ratatui::layout::Rect::new(0, 0, 80, 24),
            app.settings.sidebar_width,
            app.input_rows(),
            app.thread_input_rows(),
            app.column_open(),
        );
        let (_, inner) = panel(&app, &areas);
        let at = cursor_position(&app, &areas).unwrap();
        assert_eq!((at.x, at.y), (inner.x + 3, inner.y));
    }

    #[test]
    fn the_real_names_line_up_after_the_widest_name() {
        let mut app = app_with(&[
            ("username1", Some("User Name 1")),
            ("userna2", Some("User sada 2")),
            ("al", Some("Alice")),
            ("plain", None),
        ]);
        press(&mut app, "@");
        let screen = render_to_string(&app, 80, 24);
        let column = |real: &str| {
            let line = screen.lines().find(|l| l.contains(real)).expect(real);
            line[..line.find(real).unwrap()].chars().count()
        };
        // One blank and the dot cell (two columns) after the widest name (`username1`, 9 columns,
        // after the two-column marker).
        let at = column("User Name 1");
        assert_eq!(column("User sada 2"), at);
        assert_eq!(column("Alice"), at);
        assert!(screen.contains("username1   User Name 1"), "{screen}");
        assert!(screen.contains("userna2     User sada 2"), "{screen}");
        // The column follows the entries the search leaves: `all` is now the widest name, three
        // columns, so `al` is padded by one, then the blank and the dot cell.
        type_text(&mut app, "al");
        let screen = render_to_string(&app, 80, 24);
        assert!(screen.contains("al    Alice"), "{screen}");
    }

    // ---- the presence dots (mention-presence) ----

    use crate::app::presence::Presence;
    use crate::data::Status;

    /// An app whose room has the members alice, bob, carol (with real names) and dave (none), and
    /// the statuses online, busy, away and none.
    fn with_statuses() -> App {
        let mut app = app_with(&[
            ("alice", Some("Alice Anderson")),
            ("bob", Some("Roberto Dias")),
            ("carol", Some("Carol Costa")),
            ("dave", None),
            ("me", None),
        ]);
        app.presence = Presence::with(
            &[
                ("alice", Status::Online),
                ("bob", Status::Busy),
                ("carol", Status::Away),
            ],
            false,
        );
        app
    }

    /// The text of the box: its rows, without the sidebar, from the title down.
    fn box_rows(app: &App) -> Vec<String> {
        let screen = render_to_string(app, 80, 24);
        let rows: Vec<&str> = screen.lines().collect();
        let title = rows
            .iter()
            .position(|l| l.contains(" Mention ") || l.contains(" Room "))
            .expect("the box is on the screen");
        rows[title + 1..]
            .iter()
            .map(|l| l.chars().skip(29).collect::<String>())
            .collect()
    }

    fn row_of<'a>(rows: &'a [String], text: &str) -> &'a str {
        rows.iter()
            .find(|l| l.contains(text))
            .unwrap_or_else(|| panic!("{text:?} not in {rows:#?}"))
    }

    #[test]
    fn a_known_status_draws_its_dot_after_the_name_and_before_the_real_name() {
        let mut app = with_statuses();
        app.presence = Presence::with(
            &[
                ("alice", Status::Online),
                ("bob", Status::Offline),
                ("carol", Status::Away),
            ],
            false,
        );
        type_text(&mut app, "@");
        let rows = box_rows(&app);
        assert!(row_of(&rows, "Alice").contains("alice \u{25cf} Alice Anderson"));
        assert!(row_of(&rows, "Roberto").contains("bob   \u{25cb} Roberto Dias"));
        assert!(row_of(&rows, "Carol C").contains("carol \u{25cf} Carol Costa"));
    }

    #[test]
    fn the_dot_takes_the_style_of_its_status() {
        let mut app = with_statuses();
        type_text(&mut app, "@bo");
        let (fg, _) = cell_of(&app, "\u{25cf}");
        assert_eq!(Some(fg), app.theme.presence_style(Status::Busy).fg);
    }

    #[test]
    fn here_all_and_unknown_people_have_no_dot_and_keep_the_real_names_aligned() {
        let mut app = with_statuses();
        type_text(&mut app, "@");
        let rows = box_rows(&app);
        for name in ["here", "all", "dave"] {
            let row = rows
                .iter()
                .find(|l| l.trim_start_matches(['>', ' ']).starts_with(name))
                .unwrap_or_else(|| panic!("{name} in {rows:#?}"));
            assert!(
                !row.contains('\u{25cf}') && !row.contains('\u{25cb}'),
                "{row:?}"
            );
        }
        let at = |text: &str| row_of(&rows, text).find(text).expect("text");
        assert_eq!(at("Alice Anderson"), at("Roberto Dias"));
        assert_eq!(at("Alice Anderson"), at("Carol Costa"));
    }

    #[test]
    fn the_box_of_rooms_has_no_dots_and_no_column() {
        let mut app = with_statuses();
        let before = {
            let mut plain = with_statuses();
            plain.presence = Presence::default();
            type_text(&mut plain, "#");
            box_rows(&plain)
        };
        type_text(&mut app, "#");
        let rows = box_rows(&app);
        assert_eq!(rows, before);
        assert!(rows.iter().all(|r| !r.contains('\u{25cf}')), "{rows:#?}");
    }

    #[test]
    fn turning_author_presence_off_gives_exactly_the_old_box() {
        let mut app = with_statuses();
        app.settings.author_presence = false;
        type_text(&mut app, "@");
        let rows = box_rows(&app);
        assert!(rows.iter().all(|r| !r.contains('\u{25cf}')), "{rows:#?}");
        assert!(row_of(&rows, "Alice").contains("alice  Alice Anderson"));
        let mut plain = with_statuses();
        plain.presence = Presence::default();
        plain.settings.author_presence = false;
        type_text(&mut plain, "@");
        assert_eq!(rows, box_rows(&plain));
    }

    #[test]
    fn a_wide_marker_widens_the_cell_and_the_names_still_line_up() {
        let mut app = with_statuses();
        app.theme.markers.presence = "[on]".to_string();
        type_text(&mut app, "@");
        let rows = box_rows(&app);
        assert!(row_of(&rows, "Alice").contains("alice [on] Alice Anderson"));
        let at = |text: &str| row_of(&rows, text).find(text).expect("text");
        assert_eq!(at("Alice Anderson"), at("Roberto Dias"));
    }

    #[test]
    fn a_box_too_narrow_for_the_widest_name_and_the_cell_draws_no_dots() {
        let long = "a".repeat(36);
        let mut app = app_with(&[
            (long.as_str(), Some("Long Real")),
            ("bob", None),
            ("me", None),
        ]);
        app.presence = Presence::with(
            &[(long.as_str(), Status::Online), ("bob", Status::Busy)],
            false,
        );
        app.size = ratatui::layout::Size::new(40, 14);
        type_text(&mut app, "@");
        let screen = render_to_string(&app, 40, 14);
        let title = screen
            .lines()
            .position(|l| l.contains(" Mention "))
            .expect("box");
        for row in screen.lines().skip(title + 1) {
            assert!(
                !row.contains('\u{25cf}') && !row.contains('\u{25cb}'),
                "{row:?}"
            );
        }
        assert!(screen.contains("bob"), "{screen}");
    }

    #[test]
    fn the_selected_entry_is_reversed_but_its_dot_keeps_the_status_style() {
        let mut app = with_statuses();
        type_text(&mut app, "@ali");
        let rows = box_rows(&app);
        assert!(rows[1].starts_with("> alice"), "{rows:#?}");
        let (fg, modifier) = cell_of(&app, "\u{25cf}");
        assert_eq!(Some(fg), app.theme.presence_style(Status::Online).fg);
        assert!(!modifier.contains(Modifier::REVERSED), "{modifier:?}");
        let (_, name) = cell_of(&app, "alice");
        assert!(name.contains(Modifier::REVERSED));
    }

    #[test]
    fn a_status_change_while_the_box_is_open_moves_nothing() {
        use crate::action::Action;
        let mut app = with_statuses();
        type_text(&mut app, "@");
        press(&mut app, "<Down>");
        let before = box_rows(&app);
        crate::app::update::update(
            &mut app,
            Action::PresenceChanged {
                username: "alice".to_string(),
                status: Status::Offline,
            },
        );
        let after = box_rows(&app);
        assert_eq!(before.len(), after.len());
        let blank = |rows: &[String]| -> Vec<String> {
            rows.iter()
                .map(|r| r.replace(['\u{25cf}', '\u{25cb}'], " "))
                .collect()
        };
        assert_eq!(blank(&before), blank(&after));
        assert!(row_of(&after, "Alice").contains("alice \u{25cb}"));
        assert!(row_of(&before, "Alice").contains("alice \u{25cf}"));
    }

    #[test]
    fn the_people_box_with_dots() {
        let mut app = with_statuses();
        type_text(&mut app, "@");
        insta::assert_snapshot!(render_to_string(&app, 80, 24));
    }

    #[test]
    fn the_real_name_column_does_not_move_while_the_list_scrolls() {
        let mut members: Vec<(String, Option<String>)> = (0..12)
            .map(|i| (format!("u{i:02}"), Some(format!("Real {i:02}"))))
            .collect();
        members.push((
            "a_much_longer_username".to_string(),
            Some("Last One".to_string()),
        ));
        members.push(("me".to_string(), None));
        let refs: Vec<(&str, Option<&str>)> = members
            .iter()
            .map(|(u, n)| (u.as_str(), n.as_deref()))
            .collect();
        let mut app = app_with(&refs);
        app.presence = Presence::with(&[("u00", Status::Online)], true);
        type_text(&mut app, "@");
        let column = |app: &App| {
            let rows = box_rows(app);
            let row = rows
                .iter()
                .find(|r| r.contains("Real "))
                .expect("a real name");
            row.find("Real ").expect("real name")
        };
        let top = column(&app);
        for _ in 0..12 {
            press(&mut app, "<Down>");
        }
        assert_eq!(column(&app), top);
    }
}
