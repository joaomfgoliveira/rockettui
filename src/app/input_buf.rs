//! Multiline input buffer for the input bar (D-14) with the Normal-mode motions of D-18.
//!
//! The buffer holds plain text. The layout and the motions walk *units* instead of graphemes: a
//! unit is a grapheme, or a custom emoji (`:name:`) that the bar draws as a two-column image
//! (`draft-emoji`). What is a unit depends on the `EmojiView` (the list, the images, the terminal),
//! so every function that lays out or moves takes one; `EmojiView::none()` gives plain graphemes.
//!
//! The delimiters of inline markdown (`ui::markdown`) are units of zero columns while they are
//! hidden, which they are except in the construct the cursor is in (`message-markdown`). The
//! cursor is never next to a hidden delimiter, so a motion never steps over one unseen, and the
//! wrapping, the cursor column and the scroll all follow from the widths with no other code path.
use crate::app::emoji::{EmojiView, Graphics, Look};
use crate::attach::{Attachment, FileRef};
use crate::clipboard::ClipboardImage;
use crate::ui::emoji::{Found, custom_cells, lookup_found, shortcode_spans};
use crate::ui::sanitize::{CHIP_FIRST, CHIP_LAST, sanitize, sanitize_line};
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

/// Upper bound on the draft size in bytes (T-01-19).
pub const MAX_INPUT_BYTES: usize = 64 * 1024;
/// Most text rows the input bar shows before it scrolls (A3).
pub const MAX_INPUT_ROWS: u16 = 5;
/// Columns a drawn custom emoji takes, as in a message.
const EMOJI_WIDTH: usize = 2;
/// Most image chips a draft holds at once.
pub const MAX_CHIPS: usize = 5;

/// The character that stands for image chip `n` in the text of a draft.
fn chip_char(n: u32) -> Option<char> {
    (1..=CHIP_LAST - CHIP_FIRST)
        .contains(&n)
        .then(|| char::from_u32(CHIP_FIRST + n))
        .flatten()
}

/// The number of the chip a character stands for.
pub fn chip_number(c: char) -> Option<u32> {
    let code = c as u32;
    (code > CHIP_FIRST && code <= CHIP_LAST).then(|| code - CHIP_FIRST)
}

/// What an image chip shows in the bar.
pub fn chip_label(n: u32) -> String {
    format!("[Image #{n}]")
}

/// The most characters of a file's name a chip shows.
const CHIP_NAME_CHARS: usize = 40;

/// What a file chip shows in the bar: the name (cut when long) and the size.
fn file_label(file: &FileRef) -> String {
    let name = file.name();
    let shown = if name.chars().count() > CHIP_NAME_CHARS {
        let cut: String = name.chars().take(CHIP_NAME_CHARS - 1).collect();
        format!("{cut}\u{2026}")
    } else {
        name.to_string()
    };
    format!(
        "[File: {shown} {}]",
        crate::attach::format_size(file.size())
    )
}

/// The draft broken into what is sent: the caption (the text with the chips taken out) and the
/// attachments in the order of their chips.
pub struct DraftParts {
    pub text: String,
    pub attachments: Vec<Attachment>,
}

/// Why a chip could not be put in the draft.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChipRefused {
    /// The draft already holds `MAX_CHIPS` chips (or has used every number).
    TooMany,
    /// The draft is at its size cap.
    Full,
}

/// The draft of the input bar: at least one line, no line ever holds a line break, `col` is a byte
/// index on a grapheme boundary and `top` is the stored first visible visual row.
#[derive(Clone)]
pub struct InputBuffer {
    lines: Vec<String>,
    row: usize,
    col: usize,
    top: usize,
    /// The message this draft quotes, if any. It lives with the draft, so every switch that moves
    /// the text (another room, a thread, closing a pane) moves the quote with it.
    quote: Option<PendingQuote>,
    /// What the chips in the text hold, by chip number. Held in memory only, and dropped with
    /// the chip they belong to.
    attachments: Vec<(u32, Attachment)>,
    /// The number the next chip gets; only goes up, so a deleted chip's number is not reused.
    next_image: u32,
}

/// The message a draft is going to quote: where it is, who wrote it and what it said, so the
/// permalink can be built when the draft is sent and the optimistic row can show the quote. Quoted
/// text is message content: in memory only, and its `Debug` prints lengths.
#[derive(Clone, PartialEq)]
pub struct PendingQuote {
    pub room: crate::data::RoomId,
    pub message_id: String,
    pub author: String,
    pub text: String,
}

impl std::fmt::Debug for PendingQuote {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "PendingQuote {{ author_len: {}, text_len: {} }}",
            self.author.len(),
            self.text.len()
        )
    }
}

impl Default for InputBuffer {
    fn default() -> Self {
        Self::new()
    }
}

/// Redacting `Debug` (T-01-21): the draft is typed text, so only its size is printed.
impl std::fmt::Debug for InputBuffer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "InputBuffer {{ lines: {}, bytes: {} }}",
            self.lines.len(),
            self.byte_len()
        )
    }
}

fn is_line_break(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

fn single_char(g: &str) -> Option<char> {
    let mut chars = g.chars();
    let first = chars.next()?;
    chars.next().is_none().then_some(first)
}

fn display_width(s: &str) -> usize {
    UnicodeWidthStr::width(s)
}

/// One step of the layout: a byte range of a line, the columns it is drawn in, and for a drawn
/// custom emoji the cells it is drawn as. A hidden markdown delimiter has no columns and is not
/// drawn.
#[derive(Clone, Debug)]
struct Unit {
    start: usize,
    end: usize,
    width: usize,
    cells: Option<String>,
    /// The number of the image chip this unit is, drawn as its label.
    chip: Option<u32>,
    hidden: bool,
}

/// The units of `line`: its graphemes, with each custom emoji that is drawn as an image (a
/// shortcode that counts, of a custom emoji whose look is not its text) as one unit. `in_code` is
/// the backtick state at the start of the line. A grapheme inside one of the `hidden` byte ranges
/// (markdown delimiters) is a unit of no width.
fn units_of(
    line: &str,
    in_code: bool,
    view: &EmojiView,
    hidden: &[std::ops::Range<usize>],
) -> Vec<Unit> {
    let spans = if line.contains(':')
        && view.graphics == Graphics::Supported
        && !view.custom.list().is_empty()
    {
        shortcode_spans(line, &mut { in_code }, |name| {
            match lookup_found(name, view.aliases, view.custom) {
                Some(Found::Custom(own)) => match view.look(&own) {
                    Look::Text => None,
                    look => Some(custom_cells(&own, look)),
                },
                _ => None,
            }
        })
    } else {
        Vec::new()
    };
    let mut spans = spans.into_iter().peekable();
    let mut out = Vec::new();
    // `hidden` is sorted and does not overlap, and the graphemes come in order: one walk over it.
    let mut next_hidden = 0;
    let mut graphemes = line.grapheme_indices(true);
    while let Some((i, g)) = graphemes.next() {
        // A span that began inside an earlier unit is not on a grapheme edge: ignore it.
        while spans.next_if(|(r, _)| r.start < i).is_some() {}
        if let Some((range, cells)) = spans.next_if(|(r, _)| r.start == i) {
            let mut end = i + g.len();
            while end < range.end {
                match graphemes.next() {
                    Some((j, g2)) => end = j + g2.len(),
                    None => break,
                }
            }
            out.push(Unit {
                start: i,
                end,
                width: EMOJI_WIDTH,
                cells: Some(cells),
                chip: None,
                hidden: false,
            });
        } else {
            let end = i + g.len();
            while next_hidden < hidden.len() && hidden[next_hidden].end <= i {
                next_hidden += 1;
            }
            let is_hidden = hidden
                .get(next_hidden)
                .is_some_and(|h| h.start <= i && end <= h.end);
            let chip = single_char(g).and_then(chip_number);
            out.push(Unit {
                start: i,
                end,
                width: match chip {
                    Some(n) => display_width(&chip_label(n)),
                    None if is_hidden => 0,
                    None => display_width(g),
                },
                cells: None,
                chip,
                hidden: is_hidden && chip.is_none(),
            });
        }
    }
    out
}

/// The unit edge before `col` (0 when there is none).
fn prev_boundary(units: &[Unit], col: usize) -> usize {
    units
        .iter()
        .rev()
        .find(|u| u.start < col)
        .map_or(0, |u| u.start)
}

/// The unit edge after `col` (`len` when there is none).
fn next_boundary(units: &[Unit], col: usize, len: usize) -> usize {
    units.iter().find(|u| u.end > col).map_or(len, |u| u.end)
}

/// The largest unit edge at or before `col`.
fn floor_boundary(units: &[Unit], col: usize) -> usize {
    units
        .iter()
        .flat_map(|u| [u.start, u.end])
        .filter(|&edge| edge <= col)
        .max()
        .unwrap_or(0)
}

/// The columns drawn before `col`, which is on a unit edge.
fn width_before(units: &[Unit], col: usize) -> usize {
    units
        .iter()
        .take_while(|u| u.end <= col)
        .map(|u| u.width)
        .sum()
}

/// The unit edge whose display column is nearest to `target`; a tie goes left.
fn col_at_display(units: &[Unit], target: usize) -> usize {
    let mut width = 0;
    let mut best_col = 0;
    let mut best_diff = target;
    for u in units {
        width += u.width;
        let diff = width.abs_diff(target);
        if diff < best_diff {
            best_diff = diff;
            best_col = u.end;
        }
    }
    best_col
}

/// One visual row of a wrapped logical line: a byte range and its display width.
struct Span {
    start: usize,
    end: usize,
    width: usize,
}

/// Hard-wrap a line of `len` bytes by display width at unit edges. Always at least one span; a
/// unit wider than `width` gets a row of its own.
fn wrap_spans(units: &[Unit], len: usize, width: usize) -> Vec<Span> {
    let width = width.max(1);
    let mut spans = Vec::new();
    let mut start = 0;
    let mut row_width = 0;
    for u in units {
        if row_width > 0 && row_width + u.width > width {
            spans.push(Span {
                start,
                end: u.start,
                width: row_width,
            });
            start = u.start;
            row_width = 0;
        }
        row_width += u.width;
    }
    spans.push(Span {
        start,
        end: len,
        width: row_width,
    });
    spans
}

impl InputBuffer {
    /// An empty single-line buffer.
    pub fn new() -> Self {
        InputBuffer {
            lines: vec![String::new()],
            row: 0,
            col: 0,
            top: 0,
            quote: None,
            attachments: Vec::new(),
            next_image: 1,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.lines.len() == 1 && self.lines[0].is_empty()
    }

    /// True when the draft holds nothing worth keeping: no text and no quote. A draft with only a
    /// quote is kept when the user switches away.
    pub fn is_blank(&self) -> bool {
        self.is_empty() && self.quote.is_none()
    }

    /// The pending quote of this draft.
    pub fn quote(&self) -> Option<&PendingQuote> {
        self.quote.as_ref()
    }

    /// Make `quote` the pending quote, replacing an earlier one.
    pub fn set_quote(&mut self, quote: PendingQuote) {
        self.quote = Some(quote);
    }

    /// Take the pending quote off the draft, leaving the text.
    pub fn take_quote(&mut self) -> Option<PendingQuote> {
        self.quote.take()
    }

    /// What the chips of the draft hold, with their chip numbers, for the tests and the quit
    /// check.
    pub fn attachments(&self) -> &[(u32, Attachment)] {
        &self.attachments
    }

    /// Put `image` in the draft as a chip at the cursor and return its number. The numbers start
    /// at 1 and are not reused after a chip is deleted.
    pub fn insert_image(&mut self, image: ClipboardImage) -> Result<u32, ChipRefused> {
        self.insert_attachment(Attachment::Image(image))
    }

    /// Put `file` in the draft as a chip at the cursor and return its number.
    pub fn insert_file(&mut self, file: FileRef) -> Result<u32, ChipRefused> {
        self.insert_attachment(Attachment::File(file))
    }

    /// How many more chips the draft takes.
    pub fn chip_room(&mut self) -> usize {
        self.prune_attachments();
        MAX_CHIPS.saturating_sub(self.attachments.len())
    }

    fn insert_attachment(&mut self, attachment: Attachment) -> Result<u32, ChipRefused> {
        self.prune_attachments();
        let n = self.next_image;
        let Some(c) = chip_char(n).filter(|_| self.attachments.len() < MAX_CHIPS) else {
            return Err(ChipRefused::TooMany);
        };
        if self.byte_len() + c.len_utf8() > MAX_INPUT_BYTES {
            return Err(ChipRefused::Full);
        }
        self.lines[self.row].insert(self.col, c);
        self.col += c.len_utf8();
        self.attachments.push((n, attachment));
        self.next_image += 1;
        Ok(n)
    }

    /// Drop what the chips hold when the chip is no longer in the text.
    fn prune_attachments(&mut self) {
        if self.attachments.is_empty() {
            return;
        }
        let lines = &self.lines;
        self.attachments.retain(|(n, _)| {
            chip_char(*n).is_some_and(|c| lines.iter().any(|line| line.contains(c)))
        });
    }

    /// The whole draft broken into the caption and the attachments, leaving an empty buffer. The
    /// chips are taken out of the caption, and a caption that had chips is trimmed, since what
    /// was around them was spacing.
    pub fn take_parts(&mut self) -> DraftParts {
        self.prune_attachments();
        let text = self.text();
        let mut attachments = Vec::new();
        let mut caption = String::with_capacity(text.len());
        for c in text.chars() {
            match chip_number(c) {
                Some(n) => {
                    if let Some((_, held)) = self.attachments.iter().find(|(i, _)| *i == n) {
                        attachments.push(held.clone());
                    }
                }
                None => caption.push(c),
            }
        }
        if !attachments.is_empty() {
            caption = caption.trim().to_string();
        }
        *self = InputBuffer::new();
        DraftParts {
            text: caption,
            attachments,
        }
    }

    /// The draft with lines joined by LF.
    pub fn text(&self) -> String {
        self.lines.join("\n")
    }

    /// The draft from its start up to the cursor, lines joined by LF.
    pub fn text_before_cursor(&self) -> String {
        let mut out = self.lines[..self.row].join("\n");
        if self.row > 0 {
            out.push('\n');
        }
        out.push_str(&self.lines[self.row][..self.col]);
        out
    }

    pub fn line_count(&self) -> usize {
        self.lines.len()
    }

    pub fn row(&self) -> usize {
        self.row
    }

    pub fn col(&self) -> usize {
        self.col
    }

    /// Size of `text()` in bytes.
    fn byte_len(&self) -> usize {
        self.lines.iter().map(String::len).sum::<usize>() + self.lines.len() - 1
    }

    /// What inline markdown finds in line `row` (nothing in a fenced block, fences included, which
    /// `in_fence` says), and the delimiter ranges of it that are hidden: all of them, except those
    /// of the construct the cursor is in when `row` is the cursor's line.
    fn markdown_of(
        &self,
        row: usize,
        in_fence: bool,
    ) -> (crate::ui::markdown::Parsed, Vec<std::ops::Range<usize>>) {
        if in_fence {
            return (crate::ui::markdown::Parsed::default(), Vec::new());
        }
        let parsed = crate::ui::markdown::scan_line(&self.lines[row]);
        let hidden = if row == self.row {
            parsed.hidden_away_from(self.col)
        } else {
            parsed.hidden.clone()
        };
        (parsed, hidden)
    }

    /// The part of each line in a fenced block, by the rule a message uses (`ui::blocks`): a fence
    /// that is never closed is no fence.
    fn fence_roles(&self) -> Vec<crate::ui::blocks::Role> {
        let lines: Vec<&str> = self.lines.iter().map(String::as_str).collect();
        crate::ui::blocks::fence_roles(&lines)
    }

    /// The units of line `row`. A fenced block can open on an earlier line, so the backtick state
    /// comes from the lines above.
    fn line_units(&self, row: usize, view: &EmojiView) -> Vec<Unit> {
        let line = &self.lines[row];
        let in_fence = self.fence_roles()[row] != crate::ui::blocks::Role::None;
        let (_, hidden) = self.markdown_of(row, in_fence);
        let ticks: usize = if line.contains(':') {
            self.lines[..row]
                .iter()
                .map(|l| l.matches('`').count())
                .sum()
        } else {
            0
        };
        let mut units = units_of(line, ticks % 2 == 1, view, &hidden);
        self.size_chips(&mut units);
        units
    }

    /// The label a chip shows: its own for a file, `[Image #N]` otherwise.
    fn label_of(&self, n: u32) -> String {
        match self.attachments.iter().find(|(i, _)| *i == n) {
            Some((_, Attachment::File(file))) => file_label(file),
            _ => chip_label(n),
        }
    }

    /// Give the chips among `units` the width of their label.
    fn size_chips(&self, units: &mut [Unit]) {
        for unit in units.iter_mut() {
            if let Some(n) = unit.chip {
                unit.width = display_width(&self.label_of(n));
            }
        }
    }

    /// The units of every line.
    fn all_units(&self, view: &EmojiView) -> Vec<Vec<Unit>> {
        self.all_layout(view).into_iter().map(|(u, _)| u).collect()
    }

    /// The units of every line with what markdown found in it.
    fn all_layout(&self, view: &EmojiView) -> Vec<(Vec<Unit>, crate::ui::markdown::Parsed)> {
        let roles = self.fence_roles();
        let mut in_code = false;
        (0..self.lines.len())
            .map(|r| {
                let line = &self.lines[r];
                let (parsed, hidden) =
                    self.markdown_of(r, roles[r] != crate::ui::blocks::Role::None);
                let mut units = units_of(line, in_code, view, &hidden);
                self.size_chips(&mut units);
                in_code ^= line.matches('`').count() % 2 == 1;
                (units, parsed)
            })
            .collect()
    }

    /// Round the column down to a unit edge.
    fn snap(&mut self, view: &EmojiView) {
        let units = self.line_units(self.row, view);
        self.col = floor_boundary(&units, self.col.min(self.lines[self.row].len()));
    }

    /// Insert one typed character. Line breaks are refused (lines are made by `newline` and
    /// `insert_str`), a character the sanitizer drops is ignored, a TAB becomes spaces.
    pub fn insert_char(&mut self, c: char) -> bool {
        if is_line_break(c) {
            return false;
        }
        let mut utf8 = [0u8; 4];
        let clean = sanitize(c.encode_utf8(&mut utf8));
        if clean.is_empty() || self.byte_len() + clean.len() > MAX_INPUT_BYTES {
            return false;
        }
        self.lines[self.row].insert_str(self.col, &clean);
        self.col += clean.len();
        true
    }

    /// Insert pasted text as one edit: sanitized, line endings normalized to LF and cut at the
    /// size cap on a char boundary. Returns true when the text was truncated.
    pub fn insert_str(&mut self, s: &str) -> bool {
        let clean = sanitize(s);
        let room = MAX_INPUT_BYTES.saturating_sub(self.byte_len());
        let mut end = clean.len().min(room);
        while !clean.is_char_boundary(end) {
            end -= 1;
        }
        let truncated = end < clean.len();
        let piece = &clean[..end];
        if piece.is_empty() {
            return truncated;
        }
        let mut parts = piece.split('\n');
        let first = parts.next().unwrap_or("");
        let tail = self.lines[self.row].split_off(self.col);
        self.lines[self.row].push_str(first);
        self.col = self.lines[self.row].len();
        let rest: Vec<String> = parts.map(str::to_string).collect();
        if !rest.is_empty() {
            let last_len = rest.last().map_or(0, String::len);
            let at = self.row + 1;
            self.row += rest.len();
            self.col = last_len;
            self.lines.splice(at..at, rest);
        }
        self.lines[self.row].push_str(&tail);
        // Where the text went in is a grapheme edge; a custom emoji is not a unit to an insert.
        self.snap(&EmojiView::none());
        truncated
    }

    pub fn newline(&mut self) {
        if self.byte_len() >= MAX_INPUT_BYTES {
            return;
        }
        let tail = self.lines[self.row].split_off(self.col);
        self.row += 1;
        self.lines.insert(self.row, tail);
        self.col = 0;
    }

    /// Delete the unit before the cursor (a grapheme, or a whole drawn emoji); at column 0 join
    /// with the previous line.
    pub fn backspace(&mut self, view: &EmojiView) {
        if self.col > 0 {
            let start = prev_boundary(&self.line_units(self.row, view), self.col);
            self.lines[self.row].replace_range(start..self.col, "");
            self.col = start;
        } else if self.row > 0 {
            let current = self.lines.remove(self.row);
            self.row -= 1;
            self.col = self.lines[self.row].len();
            self.lines[self.row].push_str(&current);
        }
    }

    /// Delete whitespace then a word before the cursor; at column 0 join with the previous line.
    pub fn delete_word_back(&mut self, view: &EmojiView) {
        if self.col == 0 {
            self.backspace(view);
            return;
        }
        let line = &self.lines[self.row];
        let mut start = self.col;
        let mut in_word = false;
        for (i, ch) in line[..self.col].char_indices().rev() {
            if ch.is_whitespace() {
                if in_word {
                    break;
                }
            } else {
                in_word = true;
            }
            start = i;
        }
        let start = floor_boundary(&self.line_units(self.row, view), start);
        self.lines[self.row].replace_range(start..self.col, "");
        self.col = start;
    }

    /// Delete the unit after the cursor; at the line end join with the next line.
    pub fn delete_forward(&mut self, view: &EmojiView) {
        let len = self.lines[self.row].len();
        if self.col < len {
            let end = next_boundary(&self.line_units(self.row, view), self.col, len);
            self.lines[self.row].replace_range(self.col..end, "");
        } else if self.row + 1 < self.lines.len() {
            let next = self.lines.remove(self.row + 1);
            self.lines[self.row].push_str(&next);
        }
    }

    /// Delete the rest of the word after the cursor (skipping whitespace first); at the line end
    /// join with the next line.
    pub fn delete_word_forward(&mut self, view: &EmojiView) {
        if self.col >= self.lines[self.row].len() {
            self.delete_forward(view);
            return;
        }
        let end = self.word_end(view);
        self.lines[self.row].replace_range(self.col..end, "");
    }

    /// The byte offset where the next word motion to the right stops: past the whitespace after
    /// the cursor, then past the word, on a unit edge.
    fn word_end(&self, view: &EmojiView) -> usize {
        let line = &self.lines[self.row];
        let mut end = line.len();
        let mut in_word = false;
        for (i, ch) in line[self.col..].char_indices() {
            if ch.is_whitespace() {
                if in_word {
                    end = self.col + i;
                    break;
                }
            } else {
                in_word = true;
            }
        }
        floor_boundary(&self.line_units(self.row, view), end).max(self.col)
    }

    /// Move to the start of the previous word, crossing to the previous line at column 0.
    pub fn word_left(&mut self, view: &EmojiView) {
        if self.col == 0 {
            self.left(view);
            return;
        }
        let mut start = self.col;
        let mut in_word = false;
        for (i, ch) in self.lines[self.row][..self.col].char_indices().rev() {
            if ch.is_whitespace() {
                if in_word {
                    break;
                }
            } else {
                in_word = true;
            }
            start = i;
        }
        self.col = floor_boundary(&self.line_units(self.row, view), start);
    }

    /// Move to the end of the next word, crossing to the next line at the line end.
    pub fn word_right(&mut self, view: &EmojiView) {
        if self.col >= self.lines[self.row].len() {
            self.right(view);
            return;
        }
        self.col = self.word_end(view);
    }

    pub fn delete_to_line_start(&mut self) {
        self.lines[self.row].replace_range(..self.col, "");
        self.col = 0;
    }

    /// One unit left, crossing to the end of the previous line at column 0.
    pub fn left(&mut self, view: &EmojiView) {
        if self.col > 0 {
            self.col = prev_boundary(&self.line_units(self.row, view), self.col);
        } else if self.row > 0 {
            self.row -= 1;
            self.col = self.lines[self.row].len();
        }
    }

    /// One unit right, crossing to the start of the next line at the line end.
    pub fn right(&mut self, view: &EmojiView) {
        let len = self.lines[self.row].len();
        if self.col < len {
            self.col = next_boundary(&self.line_units(self.row, view), self.col, len);
        } else if self.row + 1 < self.lines.len() {
            self.row += 1;
            self.col = 0;
        }
    }

    pub fn up(&mut self, view: &EmojiView) {
        self.move_line(-1, view);
    }

    pub fn down(&mut self, view: &EmojiView) {
        self.move_line(1, view);
    }

    pub fn home(&mut self) {
        self.col = 0;
    }

    pub fn end(&mut self) {
        self.col = self.lines[self.row].len();
    }

    /// The whole draft; leaves an empty single-line buffer.
    pub fn take(&mut self) -> String {
        let text = self.text();
        *self = InputBuffer::new();
        text
    }

    /// Step `n` units left without leaving the line (Normal-mode `h`).
    pub fn left_in_line(&mut self, n: usize, view: &EmojiView) {
        let units = self.line_units(self.row, view);
        for _ in 0..n {
            if self.col == 0 {
                break;
            }
            self.col = prev_boundary(&units, self.col);
        }
    }

    /// Step `n` units right without leaving the line (Normal-mode `l`).
    pub fn right_in_line(&mut self, n: usize, view: &EmojiView) {
        let len = self.lines[self.row].len();
        let units = self.line_units(self.row, view);
        for _ in 0..n {
            if self.col >= len {
                break;
            }
            self.col = next_boundary(&units, self.col, len);
        }
    }

    /// Move `delta` logical lines, clamped to the first and last line, keeping the display column.
    pub fn move_line(&mut self, delta: i64, view: &EmojiView) {
        let last = self.lines.len() - 1;
        let steps = usize::try_from(delta.unsigned_abs()).unwrap_or(usize::MAX);
        let target = if delta < 0 {
            self.row.saturating_sub(steps)
        } else {
            self.row.saturating_add(steps).min(last)
        };
        if target == self.row {
            return;
        }
        let want = width_before(&self.line_units(self.row, view), self.col);
        self.row = target;
        // The old column says nothing about the new line, so no construct of it is shown while the
        // column is found; the cursor then shows the one it lands in.
        self.col = usize::MAX;
        self.col = col_at_display(&self.line_units(self.row, view), want);
    }

    /// Jump to line `idx` (clamped to the last line), column 0.
    pub fn goto_line(&mut self, idx: usize) {
        self.row = idx.min(self.lines.len() - 1);
        self.col = 0;
    }

    /// The draft hard-wrapped to `width` columns, one string per visual row, as written.
    pub fn visual_rows(&self, width: u16, view: &EmojiView) -> Vec<String> {
        self.rows(width, view, None)
    }

    /// The same rows as `visual_rows`, with each drawn custom emoji as the cells it is drawn as
    /// (`ui::emoji::expand` turns them into what is painted) and the rest cleaned for drawing.
    ///
    /// Each mention and channel reference of the draft (matched by shape, as the draft has no
    /// server lists; `own` is the user's own username) is wrapped in the zero-width markers of
    /// `ui::mention`, which `mention::strip` takes out of the rows again. Only drawing is affected:
    /// the text of the buffer, and so what is sent, is never changed.
    pub fn drawn_rows(&self, width: u16, view: &EmojiView, own: Option<&str>) -> Vec<String> {
        self.rows(width, view, Some(own))
    }

    fn rows(&self, width: u16, view: &EmojiView, drawn: Option<Option<&str>>) -> Vec<String> {
        let width = usize::from(width).max(1);
        let mut rows = Vec::new();
        let mut in_code = false;
        for (r, (line, (units, parsed))) in self.lines.iter().zip(self.all_layout(view)).enumerate()
        {
            let tokens = drawn.map_or_else(Vec::new, |own| {
                crate::ui::mention::tokens_in(line, None, own, &mut in_code)
            });
            // The markers of the styles and mentions of the line, put in as the units go by: an
            // end marker may land at the start of the next row, which `markdown::strip` allows.
            let inserts = crate::ui::markdown::inserts(&parsed, &tokens);
            let mut next = 0;
            let spans = wrap_spans(&units, line.len(), width);
            let full = spans.last().is_some_and(|s| s.width >= width);
            for (i, s) in spans.iter().enumerate() {
                if drawn.is_none() {
                    rows.push(line[s.start..s.end].to_string());
                    continue;
                }
                let mut row = String::new();
                for u in units
                    .iter()
                    .filter(|u| u.start >= s.start && u.end <= s.end)
                {
                    while next < inserts.len() && inserts[next].0 <= u.start {
                        row.push(inserts[next].2);
                        next += 1;
                    }
                    if u.hidden {
                        continue;
                    }
                    match (&u.cells, u.chip) {
                        (Some(cells), _) => row.push_str(cells),
                        // The label between the markers of the group mention, so it is drawn in
                        // that style and `markdown::strip` takes the markers out again.
                        (None, Some(n)) => {
                            row.push(crate::ui::mention::start_marker(
                                crate::ui::mention::Kind::Group,
                            ));
                            row.push_str(&self.label_of(n));
                            row.push(crate::ui::mention::END);
                        }
                        (None, None) => row.push_str(&sanitize_line(&line[u.start..u.end])),
                    }
                }
                if i + 1 == spans.len() {
                    row.extend(inserts[next..].iter().map(|&(_, _, c)| c));
                }
                rows.push(row);
            }
            if r == self.row && self.col == line.len() && full {
                rows.push(String::new());
            }
        }
        rows
    }

    /// Number of visual rows `visual_rows(width)` yields.
    pub fn visual_row_count(&self, width: u16, view: &EmojiView) -> usize {
        let width = usize::from(width).max(1);
        let mut count = 0;
        for (r, (line, units)) in self.lines.iter().zip(self.all_units(view)).enumerate() {
            let spans = wrap_spans(&units, line.len(), width);
            count += spans.len();
            let full = spans.last().is_some_and(|s| s.width >= width);
            if r == self.row && self.col == line.len() && full {
                count += 1;
            }
        }
        count
    }

    /// The cursor as (x, y) inside the visual rows of `visual_rows(width)`.
    pub fn cursor_visual(&self, width: u16, view: &EmojiView) -> (u16, u16) {
        let width = usize::from(width).max(1);
        let all = self.all_units(view);
        let above: usize = (0..self.row)
            .map(|r| wrap_spans(&all[r], self.lines[r].len(), width).len())
            .sum();
        let line = &self.lines[self.row];
        let units = &all[self.row];
        let spans = wrap_spans(units, line.len(), width);
        let (x, dy) = if self.col >= line.len() {
            let last = &spans[spans.len() - 1];
            if last.width >= width {
                (0, spans.len())
            } else {
                (last.width, spans.len() - 1)
            }
        } else {
            // A column inside a drawn emoji (its image arrived under the cursor) is drawn at its start.
            let col = floor_boundary(units, self.col);
            let i = spans
                .iter()
                .position(|s| col < s.end)
                .unwrap_or(spans.len() - 1);
            let x = units
                .iter()
                .filter(|u| u.start >= spans[i].start && u.end <= col)
                .map(|u| u.width)
                .sum();
            (x, i)
        };
        (
            u16::try_from(x).unwrap_or(u16::MAX),
            u16::try_from(above + dy).unwrap_or(u16::MAX),
        )
    }

    /// First visible visual row: the stored top moved just far enough to show the cursor, then
    /// clamped. Pure, so the renderer and the reducer agree.
    pub fn view_top(&self, width: u16, height: u16, view: &EmojiView) -> usize {
        let rows = self.visual_row_count(width, view);
        let cursor_y = usize::from(self.cursor_visual(width, view).1);
        let height = usize::from(height);
        let mut top = self.top;
        if cursor_y < top {
            top = cursor_y;
        } else if height > 0 && cursor_y >= top + height {
            top = cursor_y + 1 - height;
        }
        top.min(rows.saturating_sub(height))
    }

    /// Store the effective view top, so scrolling stays put between keys, and put the cursor on a
    /// unit edge (a custom emoji's image may have arrived under it).
    pub fn settle(&mut self, width: u16, height: u16, view: &EmojiView) {
        self.prune_attachments();
        self.snap(view);
        self.top = self.view_top(width, height, view);
    }

    /// Ctrl-d / Ctrl-u: scroll the view and the cursor by half the visible rows, `n` times. Does
    /// nothing while the whole draft fits in the bar.
    pub fn half_page(
        &mut self,
        width: u16,
        height: u16,
        n: usize,
        forward: bool,
        view: &EmojiView,
    ) {
        let rows = self.visual_row_count(width, view);
        let h = usize::from(height);
        if rows <= h {
            return;
        }
        let delta = (h / 2).max(1).saturating_mul(n);
        let top = self.view_top(width, height, view);
        self.top = if forward {
            top.saturating_add(delta)
        } else {
            top.saturating_sub(delta)
        }
        .min(rows - h);
        let lines = i64::try_from(delta).unwrap_or(i64::MAX);
        self.move_line(if forward { lines } else { -lines }, view);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::App;
    use ratatui::layout::Size;

    fn nv() -> EmojiView<'static> {
        EmojiView::none()
    }

    fn buf(s: &str) -> InputBuffer {
        let mut b = InputBuffer::new();
        b.insert_str(s);
        b
    }

    fn lines_n(n: usize) -> String {
        (0..n)
            .map(|i| format!("l{i}"))
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn insert_and_text() {
        let mut b = InputBuffer::new();
        assert!(b.insert_char('h'));
        assert!(b.insert_char('i'));
        assert_eq!(b.text(), "hi");
        b.newline();
        b.insert_char('x');
        assert_eq!(b.text(), "hi\nx");
        assert_eq!(b.row(), 1);
        assert_eq!(b.line_count(), 2);
    }

    #[test]
    fn backspace_by_grapheme() {
        for cluster in ["\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}", "e\u{301}"] {
            let mut b = buf(&format!("a{cluster}"));
            b.backspace(&nv());
            assert_eq!(b.text(), "a", "{cluster:?}");
        }
        let mut b = buf("ab\ncd");
        b.goto_line(1);
        b.backspace(&nv());
        assert_eq!(b.text(), "abcd");
        assert_eq!((b.row(), b.col()), (0, 2));
        let mut empty = InputBuffer::new();
        empty.backspace(&nv());
        assert!(empty.is_empty());
    }

    #[test]
    fn delete_word_back() {
        let mut b = buf("hello world  ");
        b.delete_word_back(&nv());
        assert_eq!(b.text(), "hello ");
        let mut j = buf("ab\ncd");
        j.goto_line(1);
        j.delete_word_back(&nv());
        assert_eq!(j.text(), "abcd");
    }

    #[test]
    fn delete_to_line_start() {
        let mut b = buf("hello");
        b.left_in_line(2, &nv());
        b.delete_to_line_start();
        assert_eq!(b.text(), "lo");
        assert_eq!(b.col(), 0);
        b.delete_to_line_start();
        assert_eq!(b.text(), "lo");
    }

    #[test]
    fn delete_forward_and_word_motions() {
        let mut b = buf("ab cd\nef");
        b.home();
        b.goto_line(0);
        b.home();
        b.delete_forward(&nv());
        assert_eq!(b.text(), "b cd\nef");
        b.word_right(&nv());
        assert_eq!(b.col(), 1);
        b.word_right(&nv());
        assert_eq!(b.col(), 4);
        b.word_right(&nv());
        assert_eq!((b.row(), b.col()), (1, 0));
        b.word_left(&nv());
        assert_eq!((b.row(), b.col()), (0, 4));
        b.word_left(&nv());
        assert_eq!(b.col(), 2);
        b.delete_word_forward(&nv());
        assert_eq!(b.text(), "b \nef");
        b.delete_word_forward(&nv());
        assert_eq!(b.text(), "b ef");
    }

    #[test]
    fn left_right_cross_lines() {
        let mut b = buf("ab\ncd");
        b.goto_line(1);
        b.left(&nv());
        assert_eq!((b.row(), b.col()), (0, 2));
        b.right(&nv());
        assert_eq!((b.row(), b.col()), (1, 0));
        let mut g = buf("e\u{301}x");
        g.home();
        g.right(&nv());
        assert_eq!(g.col(), 3);
        g.left(&nv());
        assert_eq!(g.col(), 0);
    }

    #[test]
    fn up_down_keep_display_column() {
        let mut b = buf("\u{65e5}\u{672c}\u{8a9e}\nabcdef");
        b.home();
        b.right_in_line(4, &nv());
        b.up(&nv());
        // Display column 4 is the boundary after two CJK characters (6 bytes).
        assert_eq!((b.row(), b.col()), (0, 6));
        b.down(&nv());
        assert_eq!((b.row(), b.col()), (1, 4));
        // Display column 3 sits between boundaries 2 and 4: the nearest, leftmost wins.
        b.left_in_line(1, &nv());
        b.up(&nv());
        assert_eq!((b.row(), b.col()), (0, 3));
    }

    #[test]
    fn home_end_and_take() {
        let mut b = buf("abc\ndef");
        b.home();
        assert_eq!(b.col(), 0);
        b.end();
        assert_eq!(b.col(), 3);
        assert_eq!(b.take(), "abc\ndef");
        assert!(b.is_empty());
        assert_eq!((b.row(), b.col(), b.line_count()), (0, 0, 1));
        assert_eq!(b.view_top(10, 5, &nv()), 0);
    }

    #[test]
    fn insert_str_normalizes() {
        let b = buf("a\r\nb\rc\u{1b}[2Jd\u{202e}e\tf");
        let text = b.text();
        assert!(!text.contains('\u{1b}'));
        assert!(!text.contains('\u{202e}'));
        assert!(!text.contains('\r'));
        assert_eq!(b.line_count(), 3);
        assert!(text.contains(&format!("e{}f", " ".repeat(4))), "{text:?}");
    }

    #[test]
    fn cap_enforced() {
        let mut b = InputBuffer::new();
        assert!(b.insert_str(&"a".repeat(70_000)));
        assert_eq!(b.text().len(), MAX_INPUT_BYTES);
        assert!(!b.insert_char('b'));
        assert_eq!(b.text().len(), MAX_INPUT_BYTES);
        let mut wide = InputBuffer::new();
        assert!(wide.insert_str(&"\u{e9}".repeat(40_000)));
        assert_eq!(wide.text().len(), MAX_INPUT_BYTES);
        let mut small = InputBuffer::new();
        assert!(!small.insert_str("fits"));
    }

    #[test]
    fn visual_rows_hard_wrap() {
        assert_eq!(
            buf("abcdefghijkl").visual_rows(5, &nv()),
            vec!["abcde", "fghij", "kl"]
        );
        assert_eq!(
            buf("\u{65e5}\u{672c}\u{8a9e}").visual_rows(5, &nv()),
            vec!["\u{65e5}\u{672c}", "\u{8a9e}"]
        );
        assert_eq!(buf("a\n\nb").visual_rows(5, &nv()), vec!["a", "", "b"]);
    }

    #[test]
    fn cursor_visual_exact_width() {
        let mut b = buf("abcd");
        assert_eq!(b.cursor_visual(5, &nv()), (4, 0));
        b.insert_char('e');
        assert_eq!(b.cursor_visual(5, &nv()), (0, 1));
        assert_eq!(b.visual_rows(5, &nv()), vec!["abcde", ""]);
        b.home();
        assert_eq!(b.cursor_visual(5, &nv()), (0, 0));
        assert_eq!(buf("ab\ncd").cursor_visual(5, &nv()), (2, 1));
    }

    #[test]
    fn input_rows_clamp() {
        let mut app = App::new(Size::new(80, 24));
        assert_eq!(app.input_rows(), 1);
        app.input.insert_str(&lines_n(5));
        assert_eq!(app.input_rows(), 5);
        app.input.insert_str("\nl5\nl6");
        assert_eq!(app.input.line_count(), 7);
        assert_eq!(app.input_rows(), 5);
    }

    #[test]
    fn debug_redacts() {
        let b = buf("SENTINEL-DRAFT-55aa");
        assert!(!format!("{b:?}").contains("SENTINEL-DRAFT-55aa"));
    }

    #[test]
    fn insert_char_filters() {
        for c in ['\u{1b}', '\u{9b}', '\u{202e}', '\u{200b}', '\0'] {
            let mut b = InputBuffer::new();
            assert!(!b.insert_char(c), "{:x}", c as u32);
            assert!(b.is_empty(), "{:x}", c as u32);
        }
        let mut t = InputBuffer::new();
        assert!(t.insert_char('\t'));
        assert_eq!(t.text(), " ".repeat(crate::ui::sanitize::TAB_WIDTH));
        let mut w = InputBuffer::new();
        assert!(w.insert_char('\u{e9}'));
        assert!(w.insert_char('\u{65e5}'));
        assert_eq!(w.text(), "\u{e9}\u{65e5}");
    }

    #[test]
    fn insert_char_never_breaks_line() {
        let mut b = buf("ab");
        b.left_in_line(1, &nv());
        for c in ['\n', '\r', '\u{2028}', '\u{2029}'] {
            assert!(!b.insert_char(c), "{:x}", c as u32);
            assert_eq!(b.text(), "ab");
            assert_eq!(b.line_count(), 1);
            assert_eq!(b.col(), 1);
        }
        b.insert_char('x');
        b.newline();
        b.insert_str("x\ny");
        b.insert_char('\r');
        b.insert_char('z');
        let text = b.text();
        assert!(!text.contains('\r'));
        assert_eq!(text.split('\n').count(), b.line_count());
    }

    #[test]
    fn left_right_in_line_stop_at_line_ends() {
        let mut b = buf("abc\ndef");
        b.left_in_line(2, &nv());
        assert_eq!((b.row(), b.col()), (1, 1));
        b.left_in_line(99, &nv());
        assert_eq!((b.row(), b.col()), (1, 0));
        b.right_in_line(99, &nv());
        assert_eq!((b.row(), b.col()), (1, 3));
        b.right_in_line(1, &nv());
        assert_eq!((b.row(), b.col()), (1, 3));
    }

    #[test]
    fn move_line_and_goto_line() {
        let mut b = buf("abc\nabc\nabc\nabc");
        b.goto_line(0);
        b.right_in_line(2, &nv());
        b.move_line(2, &nv());
        assert_eq!((b.row(), b.col()), (2, 2));
        b.move_line(99, &nv());
        assert_eq!(b.row(), 3);
        b.move_line(-99, &nv());
        assert_eq!(b.row(), 0);
        b.goto_line(1);
        assert_eq!((b.row(), b.col()), (1, 0));
        b.goto_line(99);
        assert_eq!((b.row(), b.col()), (3, 0));
    }

    #[test]
    fn view_top_keeps_cursor_visible() {
        let mut b = buf(&lines_n(12));
        assert_eq!(b.row(), 11);
        assert_eq!(b.view_top(10, 5, &nv()), 7);
        b.goto_line(0);
        assert_eq!(b.view_top(10, 5, &nv()), 0);
    }

    #[test]
    fn half_page_only_when_scrolling() {
        let mut short = buf("a\nb\nc");
        short.half_page(10, 5, 1, true, &nv());
        assert_eq!(short.row(), 2);
        assert_eq!(short.view_top(10, 5, &nv()), 0);
        short.goto_line(0);
        short.half_page(10, 5, 1, true, &nv());
        assert_eq!(short.row(), 0);

        let mut b = buf(&lines_n(12));
        b.goto_line(0);
        b.half_page(10, 5, 1, true, &nv());
        assert_eq!((b.row(), b.view_top(10, 5, &nv())), (2, 2));
        b.half_page(10, 5, 1, false, &nv());
        assert_eq!((b.row(), b.view_top(10, 5, &nv())), (0, 0));
        b.half_page(10, 5, 3, true, &nv());
        assert_eq!((b.row(), b.view_top(10, 5, &nv())), (6, 6));
    }

    #[test]
    fn text_before_cursor_spans_lines_up_to_the_cursor() {
        let mut b = buf("ab\ncd");
        assert_eq!(b.text_before_cursor(), "ab\ncd");
        b.left(&nv());
        assert_eq!(b.text_before_cursor(), "ab\nc");
        b.up(&nv());
        b.home();
        assert_eq!(b.text_before_cursor(), "");
    }

    // ---- custom emojis drawn as units (draft-emoji) ----

    use crate::app::emoji::{CustomEmojis, Graphics, NO_IMAGES};
    use crate::data::CustomEmoji;

    fn list() -> CustomEmojis {
        CustomEmojis::Loaded(vec![CustomEmoji {
            name: "rtshipit".to_string(),
            aliases: vec!["rtship".to_string()],
            ext: "png".to_string(),
            etag: "e".to_string(),
        }])
    }

    fn view(list: &CustomEmojis, graphics: Graphics) -> EmojiView<'_> {
        EmojiView {
            custom: list,
            aliases: &crate::ui::emoji::NO_ALIASES,
            images: &NO_IMAGES,
            graphics,
            now_ms: 0,
        }
    }

    /// The byte ranges that `line` draws as an emoji, the line opening outside code.
    fn drawn(line: &str, view: &EmojiView) -> Vec<(usize, usize)> {
        units_of(line, false, view, &[])
            .iter()
            .filter(|u| u.cells.is_some())
            .map(|u| (u.start, u.end))
            .collect()
    }

    #[test]
    fn a_custom_name_or_alias_is_one_unit_two_columns_wide() {
        let l = list();
        let v = view(&l, Graphics::Supported);
        assert_eq!(drawn("ship :rtshipit:", &v), [(5, 15)]);
        assert_eq!(drawn(":rtship:", &v), [(0, 8)]);
        assert_eq!(drawn("(:rtshipit:)", &v), [(1, 11)]);
        let units = units_of(":rtshipit:", false, &v, &[]);
        assert_eq!(units.len(), 1);
        assert_eq!(units[0].width, 2);
    }

    #[test]
    fn what_is_not_a_custom_emoji_stays_graphemes() {
        let l = list();
        let v = view(&l, Graphics::Supported);
        assert!(drawn(":rt_not_an_emoji:", &v).is_empty());
        assert!(drawn(":tada:", &v).is_empty());
        assert!(drawn("a:rtshipit:", &v).is_empty());
        assert!(drawn(":rtshipit", &v).is_empty());
        assert!(drawn("`:rtshipit:`", &v).is_empty());
        // Without images the terminal draws the text, so the units are its graphemes.
        let off = view(&l, Graphics::Unsupported);
        assert!(drawn(":rtshipit:", &off).is_empty());
        assert_eq!(units_of(":rtshipit:", false, &off, &[]).len(), 10);
        assert!(drawn(":rtshipit:", &nv()).is_empty());
    }

    #[test]
    fn a_fenced_block_covers_the_lines_between_its_fences() {
        let l = list();
        let v = view(&l, Graphics::Supported);
        let b = buf("```\n:rtshipit:\n```\n:rtshipit:");
        let all = b.all_units(&v);
        let emoji = |row: usize| all[row].iter().filter(|u| u.cells.is_some()).count();
        assert_eq!((emoji(0), emoji(1), emoji(2), emoji(3)), (0, 0, 0, 1));
        assert_eq!(b.line_units(1, &v).len(), 10);
        assert_eq!(b.line_units(3, &v).len(), 1);
    }

    #[test]
    fn wrap_counts_two_columns_per_emoji_and_never_splits_one() {
        let l = list();
        let v = view(&l, Graphics::Supported);
        // The emoji would start in the last column of the row: it goes to the next one whole.
        let b = buf("abcd,:rtshipit:");
        assert_eq!(b.visual_rows(6, &v), vec!["abcd,", ":rtshipit:"]);
        assert_eq!(b.visual_row_count(6, &v), 2);
        let c = buf("ab,:rtshipit::rtshipit::rtshipit:");
        assert_eq!(
            c.visual_rows(6, &v),
            vec!["ab,:rtshipit:", ":rtshipit::rtshipit:"]
        );
        // As text the same draft wraps by its characters.
        assert_eq!(b.visual_rows(6, &nv()), vec!["abcd,:", "rtship", "it:"]);
    }

    #[test]
    fn the_drawn_rows_hold_cells_and_are_as_many_as_the_rows() {
        let l = list();
        let v = view(&l, Graphics::Supported);
        let b = buf("ab :rtshipit:\nx");
        let rows = b.drawn_rows(20, &v, None);
        assert_eq!(rows.len(), b.visual_rows(20, &v).len());
        assert_eq!(
            rows[0],
            format!(
                "ab {}",
                crate::ui::emoji::custom_cells("rtshipit", Look::Standin)
            )
        );
        assert_eq!(rows[1], "x");
        assert_eq!(b.drawn_rows(20, &nv(), None), b.visual_rows(20, &nv()));
    }

    #[test]
    fn the_cursor_column_follows_the_drawn_width() {
        let l = list();
        let v = view(&l, Graphics::Supported);
        let b = buf("a :rtshipit:");
        assert_eq!(b.cursor_visual(20, &v), (4, 0));
        assert_eq!(b.cursor_visual(20, &nv()), (12, 0));
        // An emoji that fills the row puts the cursor on the next one.
        assert_eq!(buf("ab :rtshipit:").cursor_visual(5, &v), (0, 1));
        // A column inside an emoji (its image arrived under the cursor) is drawn at its start.
        let mut inside = buf("a :rtshipit:");
        inside.home();
        inside.right_in_line(5, &nv());
        assert_eq!(inside.cursor_visual(20, &v), (2, 0));
        inside.settle(20, 5, &v);
        assert_eq!(inside.col(), 2);
    }

    #[test]
    fn the_cursor_passes_over_an_emoji_whole() {
        let l = list();
        let v = view(&l, Graphics::Supported);
        let mut b = buf("a :rtshipit: b");
        b.left(&v);
        b.left(&v);
        assert_eq!(b.col(), 12);
        b.left(&v);
        assert_eq!(b.col(), 2);
        b.right(&v);
        assert_eq!(b.col(), 12);
        b.home();
        b.right_in_line(3, &v);
        assert_eq!(b.col(), 12);
        b.left_in_line(1, &v);
        assert_eq!(b.col(), 2);
        // As text the cursor goes one character at a time.
        let mut t = buf("a :rtshipit: b");
        t.left(&nv());
        t.left(&nv());
        t.left(&nv());
        assert_eq!(t.col(), 11);
    }

    #[test]
    fn one_backspace_deletes_the_whole_shortcode() {
        let l = list();
        let v = view(&l, Graphics::Supported);
        let mut b = buf("ship :rtshipit:");
        b.backspace(&v);
        assert_eq!(b.text(), "ship ");
        let mut t = buf("ship :rtshipit:");
        t.backspace(&nv());
        assert_eq!(t.text(), "ship :rtshipit");
        // The word before the cursor goes whole too, and never half an emoji.
        let mut w = buf("hi :rtshipit:");
        w.delete_word_back(&v);
        assert_eq!(w.text(), "hi ");
    }

    #[test]
    fn up_and_down_land_on_a_unit_edge() {
        let l = list();
        let v = view(&l, Graphics::Supported);
        // Display column 2 is inside the emoji of the first line (columns 1 to 3): the tie goes left.
        let mut b = buf("(:rtshipit:)\nabcd");
        b.home();
        b.right_in_line(2, &v);
        assert_eq!((b.row(), b.col()), (1, 2));
        b.up(&v);
        assert_eq!((b.row(), b.col()), (0, 1));
        b.right(&v);
        b.down(&v);
        assert_eq!((b.row(), b.col()), (1, 3));
    }

    #[test]
    fn typing_the_closing_colon_makes_the_unit_and_a_deletion_undoes_it() {
        let l = list();
        let v = view(&l, Graphics::Supported);
        let mut b = buf(":rtshipit");
        assert!(drawn(&b.text(), &v).is_empty());
        b.insert_char(':');
        assert_eq!(drawn(&b.text(), &v), [(0, 10)]);
        assert_eq!(b.col(), 10);
        b.backspace(&v);
        assert_eq!(b.text(), "");
    }

    // Inline markdown in the draft.

    /// The clean text and the ranges of the first drawn row of `b` at `width`.
    fn shown(
        b: &InputBuffer,
        width: u16,
    ) -> (
        String,
        Vec<(std::ops::Range<usize>, crate::ui::markdown::Mark)>,
    ) {
        let rows = b.drawn_rows(width, &nv(), None);
        crate::ui::markdown::strip(&rows[0], &mut crate::ui::markdown::Open::default())
    }

    fn bold(r: std::ops::Range<usize>) -> (std::ops::Range<usize>, crate::ui::markdown::Mark) {
        (
            r,
            crate::ui::markdown::Mark::Style(crate::ui::markdown::Style::Bold),
        )
    }

    /// `b` with the cursor on `col` of its first line.
    fn at(text: &str, col: usize) -> InputBuffer {
        let mut b = buf(text);
        b.row = 0;
        b.col = col;
        b
    }

    #[test]
    fn a_span_away_from_the_cursor_is_styled_without_its_delimiters() {
        let (clean, marks) = shown(&at("say *hi* there", 14), 40);
        assert_eq!(clean, "say hi there");
        assert_eq!(marks, vec![bold(4..6)]);
    }

    #[test]
    fn a_span_with_the_cursor_in_it_shows_its_delimiters_and_stays_styled() {
        // "say *hi* there": the span is bytes 4..8; the cursor shows it from byte 4 to byte 8.
        for col in 4..=8 {
            let (clean, marks) = shown(&at("say *hi* there", col), 40);
            assert_eq!(clean, "say *hi* there", "col {col}");
            assert_eq!(marks, vec![bold(5..7)], "col {col}");
        }
        for col in [0, 3, 9, 14] {
            assert_eq!(
                shown(&at("say *hi* there", col), 40).0,
                "say hi there",
                "col {col}"
            );
        }
    }

    #[test]
    fn the_cursor_column_follows_what_is_drawn() {
        // Away from the span the delimiters take no columns; in it they do.
        assert_eq!(at("say *hi* there", 14).cursor_visual(40, &nv()), (12, 0));
        assert_eq!(at("say *hi* there", 6).cursor_visual(40, &nv()), (6, 0));
        assert_eq!(at("say *hi* there", 8).cursor_visual(40, &nv()), (8, 0));
        assert_eq!(at("say *hi* there", 9).cursor_visual(40, &nv()), (7, 0));
    }

    #[test]
    fn the_row_count_and_the_wrapping_use_the_drawn_width() {
        // Eight columns drawn (`aaaa bbb`) from twelve bytes: one row in a bar of nine columns.
        let b = at("**aaaa** bbb", 12);
        assert_eq!(b.visual_row_count(9, &nv()), 1);
        assert_eq!(b.drawn_rows(9, &nv(), None).len(), 1);
        // With the cursor in the span its delimiters are drawn, and the line wraps.
        let b = at("**aaaa** bbb", 4);
        assert_eq!(b.visual_row_count(9, &nv()), 2);
        assert_eq!(b.drawn_rows(9, &nv(), None).len(), 2);
    }

    #[test]
    fn a_motion_never_steps_over_a_hidden_delimiter() {
        let mut b = at("a *bc* d", 0);
        let mut cols = vec![b.col()];
        for _ in 0..8 {
            b.right(&nv());
            cols.push(b.col());
        }
        // Every byte of the line is a stop: the cursor is on the delimiters, shown, not past them.
        assert_eq!(cols, vec![0, 1, 2, 3, 4, 5, 6, 7, 8]);
        for _ in 0..8 {
            b.left(&nv());
        }
        assert_eq!(b.col(), 0);
    }

    #[test]
    fn backspace_after_a_closing_delimiter_deletes_it_and_the_span_is_gone() {
        let mut b = at("say *hi* there", 8);
        assert_eq!(shown(&b, 40).0, "say *hi* there");
        b.backspace(&nv());
        assert_eq!(b.text(), "say *hi there");
        let (clean, marks) = shown(&b, 40);
        assert_eq!(clean, "say *hi there");
        assert!(marks.is_empty());
    }

    #[test]
    fn typing_the_closing_delimiter_leaves_the_span_shown_under_the_cursor() {
        let mut b = buf("say *hi");
        b.insert_char('*');
        let (clean, marks) = shown(&b, 40);
        assert_eq!(clean, "say *hi*");
        assert_eq!(marks, vec![bold(5..7)]);
        b.insert_char(' ');
        assert_eq!(shown(&b, 40).0, "say hi ");
    }

    #[test]
    fn the_text_and_what_is_sent_are_the_draft_as_typed() {
        let mut b = at("say *hi* there", 14);
        assert_eq!(b.text(), "say *hi* there");
        assert_eq!(b.take(), "say *hi* there");
    }

    #[test]
    fn a_fenced_block_in_the_draft_is_not_styled() {
        let b = buf("```\n*a*\n```\n*b*");
        let rows = b.drawn_rows(20, &nv(), None);
        let mut open = crate::ui::markdown::Open::default();
        let clean: Vec<String> = rows
            .iter()
            .map(|r| crate::ui::markdown::strip(r, &mut open).0)
            .collect();
        assert_eq!(clean, vec!["```", "*a*", "```", "*b*"]);
    }

    #[test]
    fn a_fence_never_closed_in_the_draft_leaves_its_lines_styled() {
        // The cursor is on the first line, so the span on the second has its delimiters hidden.
        let b = at("```\n*a*", 0);
        let rows = b.drawn_rows(20, &nv(), None);
        let mut open = crate::ui::markdown::Open::default();
        let shown: Vec<_> = rows
            .iter()
            .map(|r| crate::ui::markdown::strip(r, &mut open))
            .collect();
        assert_eq!(shown[0].0, "```");
        assert_eq!(shown[1].0, "*a*".replace('*', "").as_str());
        assert_eq!(shown[1].1, vec![bold(0..1)]);
        // Closed, the same lines are as typed.
        let closed = at("```\n*a*\n```", 0);
        let rows = closed.drawn_rows(20, &nv(), None);
        let mut open = crate::ui::markdown::Open::default();
        assert_eq!(crate::ui::markdown::strip(&rows[1], &mut open).0, "*a*");
        // Typing a list item shows it as typed.
        assert_eq!(shown_text("- item"), "- item");
        assert_eq!(shown_text("> quote"), "> quote");
        assert_eq!(shown_text("## heading"), "## heading");
    }

    #[test]
    fn a_table_in_the_draft_is_shown_as_typed() {
        // Typing a header, a delimiter row and a row: each line as typed, nothing drawn as a table.
        for line in ["| a | b |", "|:--|--:|", "| 1 | 2 |"] {
            assert_eq!(shown_text(line), line);
        }
        let b = at("| a | b |\n|:-:|--:|\n| 1 | 2 |", 0);
        let rows = b.drawn_rows(40, &nv(), None);
        let mut open = crate::ui::markdown::Open::default();
        let clean: Vec<String> = rows
            .iter()
            .map(|r| crate::ui::markdown::strip(r, &mut open).0)
            .collect();
        assert_eq!(clean, vec!["| a | b |", "|:-:|--:|", "| 1 | 2 |"]);
        // Only inline markdown is styled: the bold cell loses its stars away from the cursor.
        let styled = at("| *a* | b |", 12);
        assert_eq!(shown(&styled, 40).0, "| a | b |");
        // A table inside a fenced block of the draft is not styled at all.
        let fenced = at("```\n| *a* |\n|---|\n```", 0);
        let rows = fenced.drawn_rows(40, &nv(), None);
        let mut open = crate::ui::markdown::Open::default();
        assert_eq!(crate::ui::markdown::strip(&rows[1], &mut open).0, "| *a* |");
    }

    /// The first drawn row of a draft holding `text`, with its markers taken out.
    fn shown_text(text: &str) -> String {
        shown(&at(text, text.len()), 40).0
    }

    #[test]
    fn a_style_on_one_line_does_not_reach_the_next() {
        let b = buf("*a\nb*");
        assert!(
            b.drawn_rows(20, &nv(), None)
                .iter()
                .all(|r| r.chars().all(|c| !c.is_control()))
        );
        assert_eq!(
            b.drawn_rows(20, &nv(), None),
            vec!["*a".to_string(), "b*".to_string()]
        );
    }

    #[test]
    fn a_mention_and_a_style_share_the_draft() {
        let b = at("*hi @bob* x", 11);
        let rows = b.drawn_rows(40, &nv(), None);
        let (clean, marks) =
            crate::ui::markdown::strip(&rows[0], &mut crate::ui::markdown::Open::default());
        assert_eq!(clean, "hi @bob x");
        assert!(marks.contains(&bold(0..7)));
        assert!(marks.contains(&(
            3..7,
            crate::ui::markdown::Mark::Mention(crate::ui::mention::Kind::User)
        )));
    }

    #[test]
    fn up_and_down_keep_the_display_column_across_hidden_delimiters() {
        // The first line draws as `ab cd` (five columns) from `*ab* cd`.
        let mut b = buf("*ab* cd\nxxxxx");
        assert_eq!((b.row(), b.col()), (1, 5));
        b.up(&nv());
        assert_eq!(b.row(), 0);
        // Display column 5 is the end of the drawn text: byte 7, the end of the line.
        assert_eq!(b.col(), 7);
        b.down(&nv());
        assert_eq!((b.row(), b.col()), (1, 5));
    }

    #[test]
    fn home_end_and_deleting_a_word_work_on_the_text_as_typed() {
        let mut b = at("say *hi*", 8);
        b.home();
        assert_eq!(shown(&b, 40).0, "say hi");
        b.end();
        b.delete_word_back(&nv());
        assert_eq!(b.text(), "say ");
        assert!(shown(&b, 40).1.is_empty());
    }

    #[test]
    fn many_spans_in_one_line_all_hide_their_delimiters_away_from_the_cursor() {
        // The hidden ranges are walked once, in order, alongside the graphemes.
        let text = "*a* _b_ ~c~ `d` *e* _f_ ~g~ `h` x";
        let (clean, marks) = shown(&at(text, text.len()), 80);
        assert_eq!(clean, "a b c d e f g h x");
        assert_eq!(marks.len(), 8);
        // Only the span the cursor is in shows its delimiters.
        let (clean, _) = shown(&at(text, 13), 80);
        assert_eq!(clean, "a b c ~d~ e f g h x".replace("~d~", "`d`"));
    }

    fn image(tag: u8) -> ClipboardImage {
        ClipboardImage {
            kind: crate::clipboard::ImageKind::Png,
            bytes: std::sync::Arc::from(vec![tag; 4]),
        }
    }

    #[test]
    fn chips_are_numbered_from_one_and_sit_at_the_cursor() {
        let mut b = buf("ab");
        b.left(&nv());
        assert_eq!(b.insert_image(image(1)), Ok(1));
        assert_eq!(b.insert_image(image(2)), Ok(2));
        let chips: Vec<u32> = b.text().chars().filter_map(chip_number).collect();
        assert_eq!(chips, [1, 2]);
        assert!(b.text().starts_with('a') && b.text().ends_with('b'));
        assert_eq!(b.attachments().len(), 2);
    }

    #[test]
    fn a_chip_is_drawn_as_its_label_and_is_that_wide() {
        let mut b = buf("hi ");
        b.insert_image(image(1)).unwrap();
        let rows = b.drawn_rows(40, &nv(), None);
        let clean = crate::ui::markdown::strip(&rows[0], &mut Default::default()).0;
        assert_eq!(clean, "hi [Image #1]");
        assert_eq!(b.cursor_visual(40, &nv()).0, 3 + 10);
    }

    #[test]
    fn one_delete_takes_the_whole_chip_and_its_image() {
        let mut b = buf("a");
        b.insert_image(image(1)).unwrap();
        b.backspace(&nv());
        assert_eq!(b.text(), "a");
        b.settle(40, 3, &nv());
        assert!(b.attachments().is_empty());
        let mut b = buf("a");
        b.insert_image(image(1)).unwrap();
        b.left(&nv());
        b.delete_forward(&nv());
        assert_eq!(b.text(), "a");
        let mut b = buf("a ");
        b.insert_image(image(1)).unwrap();
        b.delete_word_back(&nv());
        assert_eq!(b.text(), "a ");
    }

    #[test]
    fn the_cursor_steps_over_a_chip_whole() {
        let mut b = buf("a");
        b.insert_image(image(1)).unwrap();
        b.insert_str("b");
        b.left(&nv());
        b.left(&nv());
        assert_eq!(b.col(), 1, "before the chip");
        b.right(&nv());
        assert_eq!(b.col(), 1 + 4, "after the chip");
    }

    #[test]
    fn a_deleted_number_is_not_reused() {
        let mut b = InputBuffer::new();
        b.insert_image(image(1)).unwrap();
        b.backspace(&nv());
        assert_eq!(b.insert_image(image(2)), Ok(2));
    }

    #[test]
    fn at_most_five_chips() {
        let mut b = InputBuffer::new();
        for i in 0..MAX_CHIPS {
            assert!(b.insert_image(image(i as u8)).is_ok());
        }
        assert_eq!(b.insert_image(image(9)), Err(ChipRefused::TooMany));
        b.backspace(&nv());
        assert!(
            b.insert_image(image(9)).is_ok(),
            "a deleted chip makes room"
        );
    }

    #[test]
    fn typed_and_pasted_lookalikes_are_plain_text() {
        let mut b = InputBuffer::new();
        b.insert_str("[Image #1]");
        b.insert_str("\u{f0001}");
        b.insert_char('\u{f0002}');
        assert_eq!(b.text(), "[Image #1]");
        let parts = b.take_parts();
        assert_eq!(parts.text, "[Image #1]");
        assert!(parts.attachments.is_empty());
    }

    #[test]
    fn take_parts_gives_the_caption_and_the_images_in_chip_order() {
        let mut b = buf("look ");
        b.insert_image(image(1)).unwrap();
        b.insert_str(" and ");
        b.insert_image(image(2)).unwrap();
        let parts = b.take_parts();
        assert_eq!(parts.text, "look  and");
        assert_eq!(parts.attachments.len(), 2);
        assert_eq!(parts.attachments[0], Attachment::Image(image(1)));
        assert_eq!(parts.attachments[1], Attachment::Image(image(2)));
        assert!(b.is_empty() && b.attachments().is_empty());
        assert_eq!(b.insert_image(image(3)), Ok(1), "numbering restarts");
    }

    // ---- file chips (file-attach) ----

    fn file(dir_tag: &str, name: &str, bytes: &[u8]) -> FileRef {
        let dir = std::env::temp_dir().join(format!(
            "rockettui-test-chip-{dir_tag}-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        std::fs::write(&path, bytes).unwrap();
        crate::attach::resolve(path.to_str().unwrap(), None).unwrap()
    }

    fn rows_clean(b: &InputBuffer, width: u16) -> String {
        let rows = b.drawn_rows(width, &nv(), None);
        crate::ui::markdown::strip(&rows[0], &mut Default::default()).0
    }

    #[test]
    fn a_file_chip_shows_its_name_and_size_and_is_that_wide() {
        let mut b = buf("see ");
        b.insert_file(file("label", "report.pdf", &[7; 2150]))
            .unwrap();
        assert_eq!(rows_clean(&b, 60), "see [File: report.pdf 2.1 KiB]");
        assert_eq!(b.cursor_visual(60, &nv()).0, 4 + 26);
    }

    #[test]
    fn a_long_file_name_is_cut_in_the_chip() {
        let mut b = InputBuffer::new();
        let name = format!("{}.txt", "n".repeat(100));
        b.insert_file(file("long", &name, b"x")).unwrap();
        let clean = rows_clean(&b, 80);
        assert!(
            clean.starts_with("[File: ") && clean.contains('\u{2026}'),
            "{clean}"
        );
        assert!(UnicodeWidthStr::width(clean.as_str()) < 60, "{clean}");
    }

    #[test]
    fn file_and_image_chips_share_the_numbers_and_come_out_in_order() {
        let mut b = buf("x ");
        assert_eq!(b.insert_file(file("order", "a.txt", b"a")), Ok(1));
        assert_eq!(b.insert_image(image(2)), Ok(2));
        assert_eq!(b.insert_file(file("order", "b.txt", b"b")), Ok(3));
        let parts = b.take_parts();
        assert_eq!(parts.text, "x");
        let kinds: Vec<&str> = parts
            .attachments
            .iter()
            .map(|a| match a {
                Attachment::File(f) => f.name(),
                Attachment::Image(_) => "image",
            })
            .collect();
        assert_eq!(kinds, ["a.txt", "image", "b.txt"]);
    }

    #[test]
    fn one_delete_takes_a_whole_file_chip_and_the_cursor_steps_over_it() {
        let mut b = buf("a");
        b.insert_file(file("delete", "a.txt", b"a")).unwrap();
        b.left(&nv());
        assert_eq!(
            b.cursor_visual(60, &nv()).0,
            1,
            "stepped back over the chip"
        );
        b.right(&nv());
        b.backspace(&nv());
        assert_eq!(b.text(), "a");
        b.settle(60, 3, &nv());
        assert!(b.attachments().is_empty());
    }

    #[test]
    fn chips_of_both_kinds_count_against_the_limit_and_a_delete_makes_room() {
        let mut b = InputBuffer::new();
        assert_eq!(b.chip_room(), MAX_CHIPS);
        for i in 0..MAX_CHIPS {
            let f = file("limit", &format!("f{i}.txt"), b"x");
            b.insert_file(f).unwrap();
        }
        assert_eq!(b.chip_room(), 0);
        assert_eq!(b.insert_image(image(9)), Err(ChipRefused::TooMany));
        assert_eq!(
            b.insert_file(file("limit", "z.txt", b"x")),
            Err(ChipRefused::TooMany)
        );
        b.backspace(&nv());
        assert_eq!(b.chip_room(), 1);
    }

    #[test]
    fn a_typed_file_lookalike_is_plain_text_and_debug_hides_the_path() {
        let mut b = InputBuffer::new();
        b.insert_str("[File: a.txt 1 B]");
        assert!(b.take_parts().attachments.is_empty());
        let held = Attachment::File(file("SECRETDIR", "SECRETNAME.txt", b"x"));
        let shown = format!("{held:?}");
        assert!(!shown.contains("SECRET"), "{shown}");
    }

    #[test]
    fn text_without_chips_is_not_trimmed() {
        let mut b = buf("  keep  ");
        assert_eq!(b.take_parts().text, "  keep  ");
    }

    #[test]
    fn a_draft_with_only_a_chip_is_not_blank() {
        let mut b = InputBuffer::new();
        b.insert_image(image(1)).unwrap();
        assert!(!b.is_blank());
    }

    #[test]
    fn debug_prints_no_image_bytes() {
        let mut b = InputBuffer::new();
        b.insert_image(image(7)).unwrap();
        assert!(!format!("{b:?}").contains('7'));
    }
}
