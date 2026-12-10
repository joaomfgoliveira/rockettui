//! Input pane: the multiline draft with its view window, an empty-state hint and the hardware
//! cursor rules (D-14, D-18).

use crate::app::input_buf::InputBuffer;
use crate::app::{App, Focus, InputTarget, Mode};
use crate::ui::emoji::{expand, keep_image_ids};
use crate::ui::pane_block;
use ratatui::Frame;
use ratatui::layout::{Position, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

/// Where the hardware cursor goes: on the draft in Insert mode and in Normal mode while the
/// input bar is focused (so the D-18 motions are visible), nowhere otherwise. Command mode keeps
/// its cursor on the command line (`status::cmdline_cursor`).
pub fn cursor_position(app: &App, area: Rect) -> Option<Position> {
    cursor_in(app, area, &app.input)
}

fn cursor_in(app: &App, area: Rect, buffer: &InputBuffer) -> Option<Position> {
    let editing =
        app.mode == Mode::Insert || (app.mode == Mode::Normal && app.focus == Focus::Input);
    let inner = pane_block("", false, &app.theme).inner(area);
    if !editing || inner.width == 0 || inner.height == 0 {
        return None;
    }
    let view = app.emoji_view();
    let (x, y) = buffer.cursor_visual(inner.width, &view);
    let top = u16::try_from(buffer.view_top(inner.width, inner.height, &view)).unwrap_or(u16::MAX);
    Some(Position::new(
        inner.x + x.min(inner.width - 1),
        inner.y + y.saturating_sub(top).min(inner.height - 1),
    ))
}

/// The room's input bar. While the thread has a bar of its own and the live text is the thread's,
/// this one shows the room's draft and is not the one being edited.
pub fn render(frame: &mut Frame, area: Rect, app: &App) {
    let live = !app.thread_bar_is_live();
    let title = if live && app.editing.is_some() {
        " Editing: Enter saves, Esc cancels ".to_string()
    } else if live && app.input_target != InputTarget::Room {
        // One shared bar (the thread takes the messages' place): say where the text goes.
        reply_title(&app.input_target)
    } else {
        " Input ".to_string()
    };
    let buffer = app.room_bar_buffer();
    let title = with_quote(title, buffer);
    bar(frame, area, app, buffer, &title, live);
}

/// The thread's own input bar, under the thread pane.
pub fn render_thread(frame: &mut Frame, area: Rect, app: &App) {
    let live = app.thread_bar_is_live();
    let target = if live {
        app.input_target.clone()
    } else {
        InputTarget::Room
    };
    let title = if live && app.editing.is_some() {
        " Editing: Enter saves, Esc cancels ".to_string()
    } else if live {
        reply_title(&target)
    } else {
        " Reply ".to_string()
    };
    let buffer = app.thread_bar_buffer();
    let title = with_quote(title, buffer);
    bar(frame, area, app, buffer, &title, live);
}

/// Most columns of the quoted author's name a bar title shows.
const TITLE_AUTHOR_WIDTH: usize = 20;

/// `title` with `, quoting @author` before its closing space when the draft shown has a quote. The
/// name is untrusted text: sanitized, one line, cut to `TITLE_AUTHOR_WIDTH` columns with `…`.
fn with_quote(title: String, buffer: Option<&InputBuffer>) -> String {
    let Some(quote) = buffer.and_then(InputBuffer::quote) else {
        return title;
    };
    let author = crate::ui::sanitize::sanitize_line(&quote.author);
    let mut name = String::new();
    let mut width = 0;
    for c in author.chars() {
        let w = unicode_width::UnicodeWidthChar::width(c).unwrap_or(0);
        if width + w > TITLE_AUTHOR_WIDTH {
            name.push('\u{2026}');
            break;
        }
        name.push(c);
        width += w;
    }
    format!("{}, quoting @{name} ", title.trim_end())
}

/// The title of a bar whose text is a thread reply, with the also-in-channel state.
fn reply_title(target: &InputTarget) -> String {
    match target {
        InputTarget::Thread {
            also_in_channel: true,
            ..
        } => " Reply in thread, also to channel ".to_string(),
        _ => " Reply in thread ".to_string(),
    }
}

/// One drawn draft row as spans: the draft style, with each style and mention of `marks` (byte
/// ranges of `row`, from `markdown::strip`) laid over it as in a message.
fn marked_spans(
    row: String,
    marks: &[(std::ops::Range<usize>, crate::ui::markdown::Mark)],
    theme: &crate::config::Theme,
) -> Vec<Span<'static>> {
    let base = theme.input_text;
    if marks.is_empty() {
        return vec![Span::styled(row, base)];
    }
    let mut cuts: Vec<usize> = marks
        .iter()
        .flat_map(|(r, _)| [r.start, r.end])
        .chain([0, row.len()])
        .collect();
    cuts.sort_unstable();
    cuts.dedup();
    cuts.windows(2)
        .map(|w| {
            let style = crate::ui::markdown::piece_style(marks, w[0], w[1], base, theme);
            Span::styled(row[w[0]..w[1]].to_string(), style)
        })
        .collect()
}

/// Draw one bar. `live` is true when the bar shows the text being edited: only that one takes the
/// focus border and the hardware cursor.
fn bar(
    frame: &mut Frame,
    area: Rect,
    app: &App,
    buffer: Option<&InputBuffer>,
    title: &str,
    live: bool,
) {
    let focused = live && app.focus == Focus::Input;
    let block = pane_block(title, focused, &app.theme);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if inner.width == 0 || inner.height == 0 {
        return;
    }
    match buffer.filter(|b| !b.is_empty()) {
        Some(buffer) => {
            let view = app.emoji_view();
            let top = buffer.view_top(inner.width, inner.height, &view);
            // `drawn_rows` cleans the text it draws (T-01-01) and swaps each custom emoji for the
            // cells of its image or stand-in, which `expand` turns into what is painted, as for
            // a message. The cursor math reads the same units, so it stays where the text ends.
            let mut inside = false;
            // The mentions of the rows above the first drawn one still decide whether a token is
            // open at its top, so every row goes through `strip` and only then is cut to the view.
            let mut open = crate::ui::markdown::Open::default();
            let rows: Vec<Line> = buffer
                .drawn_rows(inner.width, &view, app.own_username.as_deref())
                .into_iter()
                .map(|row| crate::ui::markdown::strip(&row, &mut open))
                .skip(top)
                .take(usize::from(inner.height))
                .map(|(row, marks)| {
                    let spans = marked_spans(row, &marks, &app.theme);
                    let spans = expand(spans, app.theme.messages_custom_emoji, &mut inside);
                    Line::from(spans).style(app.theme.input_text)
                })
                .collect();
            frame.render_widget(Paragraph::new(rows), inner);
            keep_image_ids(frame.buffer_mut(), inner);
        }
        None if live && app.mode == Mode::Insert => {}
        None => {
            let hint = Line::styled("press i to write", app.theme.input_hint);
            frame.render_widget(Paragraph::new(hint), inner);
        }
    }
    if live && let Some(pos) = cursor_in(app, area, &app.input) {
        frame.set_cursor_position(pos);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Mode;
    use crate::test_util::{
        app_80x24, app_with_config, config_from_theme, press, render_buffer, render_to_string,
    };
    use crate::ui;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use ratatui::style::Color;

    fn input_area(app: &App) -> Rect {
        app.areas().input
    }

    #[test]
    fn hardware_cursor_rules() {
        let mut app = app_80x24();
        // Normal mode, sidebar or messages focus: no cursor.
        assert_eq!(cursor_position(&app, input_area(&app)), None);
        press(&mut app, "<C-w>l");
        assert_eq!(cursor_position(&app, input_area(&app)), None);
        // Normal mode with the input bar focused: the D-18 cursor.
        press(&mut app, "<C-w>j");
        let area = input_area(&app);
        assert_eq!(
            cursor_position(&app, area),
            Some(Position::new(area.x + 1, area.y + 1))
        );
        // Insert mode: the cursor follows the draft.
        press(&mut app, "iab");
        let area = input_area(&app);
        assert_eq!(
            cursor_position(&app, area),
            Some(Position::new(area.x + 1 + 2, area.y + 1))
        );
        let mut terminal = Terminal::new(TestBackend::new(80, 24)).expect("backend");
        terminal.draw(|f| ui::view(f, &app)).expect("draw");
        let shown = terminal.get_cursor_position().expect("cursor");
        assert_eq!(Some(shown), cursor_position(&app, area));
        // A multi-line draft moves the cursor down inside the growing bar.
        press(&mut app, "<C-j>x");
        let area = input_area(&app);
        assert_eq!(app.input_rows(), 2);
        assert_eq!(
            cursor_position(&app, area),
            Some(Position::new(area.x + 1 + 1, area.y + 1 + 1))
        );
        // Command mode: the cursor lives on the command line instead.
        press(&mut app, "<Esc>:");
        assert_eq!(app.mode, Mode::Command);
        assert_eq!(cursor_position(&app, input_area(&app)), None);
    }

    #[test]
    fn themed_hint() {
        let config = config_from_theme("[input.hint]\nfg = 5\n");
        let app = app_with_config(config, 80, 24);
        let screen = render_to_string(&app, 80, 24);
        let (y, row) = screen
            .lines()
            .enumerate()
            .find(|(_, row)| row.contains("press i to write"))
            .expect("hint row");
        let x = row[..row.find("press i to write").expect("hint")]
            .chars()
            .count();
        let buffer = render_buffer(&app, 80, 24);
        for dx in 0.."press i to write".len() {
            let cell = &buffer[(
                u16::try_from(x + dx).expect("x"),
                u16::try_from(y).expect("y"),
            )];
            assert_eq!(cell.fg, Color::Indexed(5), "cell {dx}");
        }
        // Positive control: the default hint is dim with no color.
        let app = app_80x24();
        let buffer = render_buffer(&app, 80, 24);
        let cell = &buffer[(u16::try_from(x).expect("x"), u16::try_from(y).expect("y"))];
        assert_eq!(cell.fg, Color::Reset);
    }

    #[test]
    fn themed_draft_text() {
        let config = config_from_theme("[input.text]\nfg = 2\n");
        let mut app = app_with_config(config, 80, 24);
        press(&mut app, "<C-w>jiab");
        let buffer = render_buffer(&app, 80, 24);
        let area = input_area(&app);
        for x in area.x + 1..area.x + 3 {
            assert_eq!(buffer[(x, area.y + 1)].fg, Color::Indexed(2), "cell {x}");
        }
    }

    // ---- mentions in the draft ----

    /// The foreground of the draft cells at the first row of the bar, from its left edge.
    fn draft_fgs(app: &App, width: u16) -> Vec<(String, Color, Color)> {
        let buffer = render_buffer(app, width, 24);
        let area = input_area(app);
        (area.x + 1..area.right() - 1)
            .map(|x| {
                let cell = &buffer[(x, area.y + 1)];
                (cell.symbol().to_string(), cell.fg, cell.bg)
            })
            .collect()
    }

    #[test]
    fn a_mention_in_the_draft_is_highlighted_and_the_text_is_unchanged() {
        let mut app = app_80x24();
        app.own_username = Some("me".to_string());
        // A space after the last name ends it, as the mention box would otherwise still be open.
        press(&mut app, "<C-w>jihi @bob and @me see #dev<Space>");
        let t = app.theme.clone();
        let cells = draft_fgs(&app, 80);
        let at = |needle: &str| {
            let text: String = cells.iter().map(|c| c.0.as_str()).collect();
            text.find(needle).expect(needle)
        };
        let user = at("@bob");
        assert_eq!(cells[user].1, t.messages_mention.fg.unwrap());
        assert_eq!(cells[user + 3].1, t.messages_mention.fg.unwrap());
        assert_ne!(
            cells[user + 4].1,
            t.messages_mention.fg.unwrap(),
            "the space after"
        );
        let own = at("@me");
        assert_eq!(cells[own].1, t.messages_mention_self.fg.unwrap());
        assert_ne!(
            cells[own].1, cells[user].1,
            "own differs from another user's"
        );
        let chan = at("#dev");
        assert_eq!(cells[chan].1, t.messages_channel.fg.unwrap());
        // The plain words keep the draft style, and the buffer holds exactly what was typed.
        assert_eq!(cells[0].1, Color::Reset);
        assert_eq!(app.input.text(), "hi @bob and @me see #dev ");
    }

    #[test]
    fn markdown_in_the_draft_is_drawn_styled_and_follows_the_cursor() {
        let mut app = app_80x24();
        press(&mut app, "<C-w>jisay *QQQQ* now");
        // The cursor is after `now`: the delimiters are hidden and the word is bold.
        let cells = draft_fgs(&app, 80);
        let shown: String = cells.iter().map(|c| c.0.as_str()).collect();
        assert!(shown.starts_with("say QQQQ now"), "{shown:?}");
        assert_eq!(app.input.text(), "say *QQQQ* now");
        let buffer = render_buffer(&app, 80, 24);
        let bar = app.areas().input;
        let bold: Vec<u16> = (bar.x..bar.x + bar.width)
            .filter(|&x| {
                let c = &buffer[(x, bar.y + 1)];
                c.symbol() == "Q" && c.modifier.contains(ratatui::style::Modifier::BOLD)
            })
            .collect();
        assert_eq!(bold.len(), 4, "{bold:?}");
        // Moving the cursor into the word shows the delimiters, still styled.
        press(&mut app, "<Left><Left><Left><Left><Left>");
        let cells = draft_fgs(&app, 80);
        let shown: String = cells.iter().map(|c| c.0.as_str()).collect();
        assert!(shown.starts_with("say *QQQQ* now"), "{shown:?}");
    }

    #[test]
    fn an_email_address_and_a_code_span_in_the_draft_stay_plain() {
        let mut app = app_80x24();
        press(&mut app, "<C-w>jimail a@b.com `@bob`");
        let t = app.theme.clone();
        for (symbol, fg, bg) in draft_fgs(&app, 80) {
            assert_ne!(Some(fg), t.messages_mention.fg, "{symbol:?}");
            assert_eq!(bg, Color::Reset, "{symbol:?}");
        }
    }

    #[test]
    fn a_mention_wrapped_in_the_draft_is_highlighted_on_both_rows() {
        let mut app = app_80x24();
        let name = "x".repeat(90);
        press(&mut app, &format!("<C-w>jihi @{name}<Space>"));
        let t = app.theme.clone();
        let buffer = render_buffer(&app, 80, 24);
        let area = input_area(&app);
        let mention = t.messages_mention.fg.unwrap();
        // The bar has the room of its content, so the cut token is on at least two rows.
        let rows_with_mention = (area.y + 1..area.bottom() - 1)
            .filter(|&y| (area.x + 1..area.right() - 1).any(|x| buffer[(x, y)].fg == mention))
            .count();
        assert!(rows_with_mention >= 2, "{rows_with_mention}");
        assert_eq!(app.input.text(), format!("hi @{name} "));
    }

    // ---- custom emojis in the draft (draft-emoji) ----

    use crate::app::emoji::{CustomEmojis, Graphics, ImageState};

    fn emoji_app(size: (u16, u16), graphics: Graphics, image: bool, draft: &str) -> App {
        let mut app = App::new(ratatui::layout::Size::new(size.0, size.1));
        app.graphics = graphics;
        app.custom_emojis = CustomEmojis::Loaded(vec![crate::data::CustomEmoji {
            name: "rtshipit".to_string(),
            aliases: vec!["rtship".to_string()],
            ext: "png".to_string(),
            ..Default::default()
        }]);
        if image {
            app.images.set_state(
                "rtshipit",
                ImageState::Ready {
                    etag: String::new(),
                    image: crate::emoji_image::Rgba {
                        width: 1,
                        height: 1,
                        pixels: vec![0, 0, 0, 255].into(),
                        ..Default::default()
                    },
                    id: 9,
                    uploaded: true,
                },
            );
        }
        press(&mut app, "<C-w>ji");
        app.input.insert_str(draft);
        app
    }

    /// The rows of the input bar, as drawn.
    fn bar_rows(app: &App, size: (u16, u16)) -> String {
        let area = input_area(app);
        render_to_string(app, size.0, size.1)
            .lines()
            .skip(usize::from(area.y))
            .take(usize::from(area.height))
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn a_custom_emoji_in_the_draft_is_drawn_as_its_image() {
        let app = emoji_app((80, 24), Graphics::Supported, true, "ship it :rtshipit:");
        let buffer = render_buffer(&app, 80, 24);
        let area = input_area(&app);
        let cells: Vec<(u16, Color)> = (area.x..area.right())
            .map(|x| (x, &buffer[(x, area.y + 1)]))
            .filter(|(_, c)| c.symbol().starts_with(crate::kitty::PLACEHOLDER))
            .map(|(x, c)| (x, c.fg))
            .collect();
        // Two cells, side by side after "ship it " inside the border, carrying image id 9.
        assert_eq!(cells.len(), 2, "{}", bar_rows(&app, (80, 24)));
        assert_eq!(cells[0].0 + 1, cells[1].0);
        assert_eq!(cells[0].0, area.x + 1 + 8);
        assert_eq!(cells[0].1, Color::Rgb(0, 0, 9));
        // The hardware cursor is two columns past the text before it, where the drawing ends.
        assert_eq!(
            cursor_position(&app, area),
            Some(Position::new(area.x + 1 + 10, area.y + 1))
        );
        insta::assert_snapshot!(bar_rows(&app, (80, 24)));
    }

    #[test]
    fn an_alias_is_drawn_like_the_name() {
        let by_alias = emoji_app((80, 24), Graphics::Supported, true, "a :rtship:");
        let by_name = emoji_app((80, 24), Graphics::Supported, true, "a :rtshipit:");
        assert_eq!(bar_rows(&by_alias, (80, 24)), bar_rows(&by_name, (80, 24)));
    }

    #[test]
    fn a_custom_emoji_without_its_image_is_two_stand_in_cells() {
        let app = emoji_app((80, 24), Graphics::Supported, false, "ship it :rtshipit:");
        let rows = bar_rows(&app, (80, 24));
        assert!(!rows.contains("rtshipit"), "{rows}");
        insta::assert_snapshot!(rows);
    }

    #[test]
    fn a_terminal_without_images_draws_the_draft_as_written() {
        let app = emoji_app((80, 24), Graphics::Unsupported, false, "ship it :rtshipit:");
        let rows = bar_rows(&app, (80, 24));
        assert!(rows.contains("ship it :rtshipit:"), "{rows}");
        insta::assert_snapshot!(rows);
    }

    #[test]
    fn a_narrow_bar_wraps_by_the_drawn_width_and_keeps_an_emoji_whole() {
        let size = (50, 20);
        let app = emoji_app(
            size,
            Graphics::Supported,
            true,
            "abc,:rtshipit::rtshipit: and a longer line of text :rtshipit:",
        );
        let buffer = render_buffer(&app, size.0, size.1);
        let area = input_area(&app);
        // Every row fits inside the border and every emoji has both of its cells on the same row.
        for y in area.y + 1..area.bottom() - 1 {
            let n = (area.x..area.right())
                .filter(|&x| {
                    buffer[(x, y)]
                        .symbol()
                        .starts_with(crate::kitty::PLACEHOLDER)
                })
                .count();
            assert_eq!(n % 2, 0, "row {y}: {}", bar_rows(&app, size));
        }
        insta::assert_snapshot!(bar_rows(&app, size));
    }

    // --- message-quote: the bar title names the author being quoted ---

    fn quoted_app(author: &str, tcount: u32) -> App {
        let mut app = app_80x24();
        let room = app.rooms[0].id.clone();
        app.open_room(room.clone());
        let message = crate::data::Message {
            room_id: room.clone(),
            author: author.to_string(),
            tcount,
            ts: i64::MAX / 4,
            ..crate::test_util::sample_message("m-q")
        };
        app.messages.insert(room.clone(), vec![message]);
        app.msg_views.remove(&room);
        app.focus = Focus::Messages;
        app
    }

    #[test]
    fn the_room_bar_title_names_the_quoted_author() {
        let mut app = quoted_app("bob", 0);
        assert!(!render_to_string(&app, 80, 24).contains("quoting"));
        press(&mut app, "gq");
        let shown = render_to_string(&app, 80, 24);
        assert!(shown.contains(" Input, quoting @bob "), "{shown}");
        press(&mut app, "<C-q>");
        assert!(!render_to_string(&app, 80, 24).contains("quoting"));
    }

    #[test]
    fn a_thread_reply_title_keeps_also_to_channel_beside_the_quote() {
        let mut app = quoted_app("bob", 1);
        press(&mut app, "gt");
        press(&mut app, "gq");
        let shown = render_to_string(&app, 80, 24);
        assert!(shown.contains("Reply in thread, quoting @bob"), "{shown}");
        press(&mut app, "<C-b>");
        let shown = render_to_string(&app, 80, 24);
        assert!(
            shown.contains("Reply in thread, also to channel, quoting @bob"),
            "{shown}"
        );
    }

    #[test]
    fn an_author_name_in_the_title_is_clean_and_bounded() {
        let mut app = quoted_app("evil\u{1b}[31m-name-that-is-far-too-long-for-a-title", 0);
        press(&mut app, "gq");
        let shown = render_to_string(&app, 80, 24);
        assert!(!shown.contains('\u{1b}'), "{shown:?}");
        assert!(shown.contains('\u{2026}'), "the long name is cut: {shown}");
        assert!(!shown.contains("too-long-for-a-title"), "{shown}");
    }

    #[test]
    fn the_room_draft_keeps_its_quote_title_while_the_thread_draft_is_live() {
        let mut app = quoted_app("bob", 1);
        press(&mut app, "gqroom<Esc>");
        press(&mut app, "gt");
        press(&mut app, "i");
        let shown = render_to_string(&app, 80, 24);
        assert!(shown.contains("Reply in thread"), "{shown}");
        assert!(
            !shown.contains("quoting"),
            "the thread draft has no quote: {shown}"
        );
    }

    // ---- image chips in the draft (clipboard-image-paste) ----

    fn chip_image() -> crate::clipboard::ClipboardImage {
        crate::clipboard::ClipboardImage {
            kind: crate::clipboard::ImageKind::Png,
            bytes: std::sync::Arc::from(vec![1u8; 4]),
        }
    }

    fn chip_app(size: (u16, u16)) -> App {
        let mut app = App::with_fake_data(ratatui::layout::Size::new(size.0, size.1));
        press(&mut app, "<C-w>jilook ");
        app.input.insert_image(chip_image()).unwrap();
        app.input.insert_str(" and ");
        app.input.insert_image(chip_image()).unwrap();
        app
    }

    #[test]
    fn chips_are_drawn_as_labels_80x24() {
        let app = chip_app((80, 24));
        let rows = bar_rows(&app, (80, 24));
        assert!(rows.contains("look [Image #1] and [Image #2]"), "{rows}");
        insta::assert_snapshot!(rows);
    }

    #[test]
    fn chips_at_the_smallest_size() {
        let app = chip_app((40, 8));
        insta::assert_snapshot!(bar_rows(&app, (40, 8)));
    }

    #[test]
    fn a_chip_is_drawn_in_the_group_style_and_the_text_around_it_is_not() {
        let app = chip_app((80, 24));
        let want = app.theme.messages_mention_group.fg.unwrap();
        let cells = draft_fgs(&app, 80);
        let shown: String = cells.iter().map(|c| c.0.as_str()).collect();
        let chip = shown.find("[Image #1]").expect("chip");
        for (i, cell) in cells.iter().enumerate().skip(chip).take(10) {
            assert_eq!(cell.1, want, "cell {i}");
        }
        assert_ne!(cells[0].1, want);
    }

    #[test]
    fn a_chip_wider_than_the_bar_does_not_panic() {
        let mut app = chip_app((12, 8));
        app.input.insert_str(&"x".repeat(30));
        let _ = render_to_string(&app, 12, 8);
    }
}
