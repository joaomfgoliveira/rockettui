//! Inline markdown in message text, read the way the Rocket.Chat web client reads it.
//!
//! `scan` finds, in a text, the ranges that are bold, italic, struck through, inline code or a
//! link, and the delimiter bytes that are not drawn (`*`, `_`, `~`, backticks, the `[`, `](url)`
//! of a link, the backslash of an escape). It follows the grammar of `@rocket.chat/message-parser`,
//! not CommonMark:
//!
//! - `*x*` and `**x**` are bold, `_x_` and `__x__` italic, `~x~` and `~~x~~` struck through, and
//!   `` `x` `` is code. `*` never makes italic and `_` never makes bold.
//! - No style spans a line break, and there is no whitespace rule at the edges, so `a*b*c` bolds
//!   `b`. An underscore right after an ASCII letter or digit is plain (`snake_case_name`), and
//!   `_foo_bar` is plain.
//! - Bold, italic and strike nest in each other but never in themselves, and hold code, links,
//!   mentions and emoji. Code holds nothing: its text is literal.
//! - An unclosed pair, an empty pair and a pair with only whitespace between are plain text.
//! - A backslash before `*`, `_`, `~`, `` ` ``, `#` or `.` makes that character literal.
//! - `[text](url)` and `<url|text>` are drawn as the text, `[](url)` as the url. A bare
//!   `scheme://...` url is a link too, except inside bold, italic or strike. Nothing is opened.
//!
//! The text itself is never changed: the result is ranges of the text, in bytes. A line longer than
//! `MAX_LINE` bytes is left plain, so a hostile message cannot make the scan slow.
//!
//! Pure: no IO.

use crate::config::Theme;
use crate::ui::mention::{self, Kind};
use std::borrow::Cow;
use std::ops::Range;

/// A line longer than this is not scanned.
const MAX_LINE: usize = 4096;

/// One inline style.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    Bold,
    Italic,
    Strike,
    Code,
    Link,
}

impl Style {
    /// Every style, in the order they are layered over the body style.
    pub const ALL: [Style; 5] = [
        Style::Bold,
        Style::Italic,
        Style::Strike,
        Style::Code,
        Style::Link,
    ];

    /// The style of this one in `theme`.
    pub fn style(self, theme: &Theme) -> ratatui::style::Style {
        match self {
            Style::Bold => theme.messages_bold,
            Style::Italic => theme.messages_italic,
            Style::Strike => theme.messages_strike,
            Style::Code => theme.messages_code,
            Style::Link => theme.messages_link,
        }
    }

    const fn index(self) -> usize {
        match self {
            Style::Bold => 0,
            Style::Italic => 1,
            Style::Strike => 2,
            Style::Code => 3,
            Style::Link => 4,
        }
    }

    const fn bit(self) -> u8 {
        match self {
            Style::Bold => 1,
            Style::Italic => 2,
            Style::Strike => 4,
            Style::Code => 8,
            Style::Link => 16,
        }
    }
}

/// A set of styles, the ones that apply to one character.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Styles(u8);

impl Styles {
    pub const NONE: Styles = Styles(0);

    /// `base` with every style of the set laid over it, in the order bold, italic, strike, code,
    /// link: modifiers add up, and where two set the same colour the later one wins.
    pub fn over(self, base: ratatui::style::Style, theme: &Theme) -> ratatui::style::Style {
        Style::ALL
            .into_iter()
            .filter(|&s| self.contains(s))
            .fold(base, |style, s| style.patch(s.style(theme)))
    }

    pub fn with(self, style: Style) -> Styles {
        Styles(self.0 | style.bit())
    }

    pub fn contains(self, style: Style) -> bool {
        self.0 & style.bit() != 0
    }

    pub fn without(self, style: Style) -> Styles {
        Styles(self.0 & !style.bit())
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }
}

/// A link found in a text: the bytes that are drawn as its text and the bytes of its target. For
/// `[text](url)` they are the label and the href, for `<url|text>` the title and the href, and for
/// `[](url)` and a bare url both are the url.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkRef {
    pub text: Range<usize>,
    pub target: Range<usize>,
}

/// What `scan` found, as byte ranges of the scanned text.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Parsed {
    /// The text each style covers, in the order of their start. Nested styles overlap: a bold word
    /// inside an italic span is in both.
    pub spans: Vec<(Range<usize>, Style)>,
    /// The delimiter bytes that are not drawn, in order and without overlap.
    pub hidden: Vec<Range<usize>>,
    /// The whole extent of each construct that hides delimiters, from its opening delimiter to the
    /// end of its closing one. The draft shows a construct's delimiters while the cursor is in it.
    pub groups: Vec<Range<usize>>,
    /// The links, in the order of their text.
    pub links: Vec<LinkRef>,
}

impl Parsed {
    /// The text of `range` of `text` as it is drawn: its hidden delimiters taken out.
    pub fn drawn(&self, text: &str, range: &Range<usize>) -> String {
        text.char_indices()
            .filter(|(at, _)| range.contains(at) && !self.is_hidden(*at))
            .map(|(_, c)| c)
            .collect()
    }

    /// True when the text has nothing to style or hide.
    pub fn is_empty(&self) -> bool {
        self.spans.is_empty() && self.hidden.is_empty()
    }

    /// The styles that apply to the character at byte `at`.
    pub fn styles_at(&self, at: usize) -> Styles {
        self.spans
            .iter()
            .filter(|(r, _)| r.start <= at && at < r.end)
            .fold(Styles::NONE, |set, (_, style)| set.with(*style))
    }

    /// The delimiter ranges still hidden when the cursor is at byte `cursor` of the text: those of
    /// every construct the cursor is not in. The cursor is in a construct from just before its
    /// opening delimiter to just after its closing one, so it never has a hidden delimiter next to
    /// it, and a delimiter being typed or deleted is on screen.
    pub fn hidden_away_from(&self, cursor: usize) -> Vec<Range<usize>> {
        let shown: Vec<&Range<usize>> = self
            .groups
            .iter()
            .filter(|g| g.start <= cursor && cursor <= g.end)
            .collect();
        self.hidden
            .iter()
            .filter(|h| !shown.iter().any(|g| g.start <= h.start && h.end <= g.end))
            .cloned()
            .collect()
    }

    /// True when the byte `at` is a delimiter that is not drawn.
    pub fn is_hidden(&self, at: usize) -> bool {
        self.hidden.iter().any(|r| r.start <= at && at < r.end)
    }
}

/// The styles and hidden delimiters of `text`, line by line. Ranges are byte offsets into `text`.
/// The lines of a fenced block, and its fences, are left as written, by the rule of `ui::blocks`.
pub fn scan(text: &str) -> Parsed {
    let mut out = Parsed::default();
    let mut base = 0;
    let lines: Vec<&str> = text.split('\n').collect();
    let roles = crate::ui::blocks::fence_roles(&lines);
    for (line, role) in lines.iter().zip(roles) {
        let worth = if role == crate::ui::blocks::Role::None && line.len() <= MAX_LINE {
            worth_scanning(line)
        } else {
            None
        };
        if let Some(has_url) = worth {
            let scanner = Scanner::new(line, has_url);
            let mut found = Parsed::default();
            scanner.run(0, line.len(), Ctx::default(), &mut found);
            out.spans
                .extend(found.spans.into_iter().map(|(r, s)| (shift(r, base), s)));
            out.hidden
                .extend(found.hidden.into_iter().map(|r| shift(r, base)));
            out.groups
                .extend(found.groups.into_iter().map(|r| shift(r, base)));
            out.links.extend(found.links.into_iter().map(|l| LinkRef {
                text: shift(l.text, base),
                target: shift(l.target, base),
            }));
        }
        base += line.len() + 1;
    }
    out.spans.sort_by_key(|(r, _)| r.start);
    out.hidden.sort_by_key(|r| r.start);
    out.groups.sort_by_key(|r| r.start);
    out.links.sort_by_key(|l| l.text.start);
    out
}

/// The styles and hidden delimiters of one line that is not in a fenced block; ranges are byte
/// offsets into `line`. The draft scans line by line and keeps the fence state itself
/// (`blocks::fence_roles`).
pub fn scan_line(line: &str) -> Parsed {
    let mut out = Parsed::default();
    if let Some(has_url) = worth_scanning(line).filter(|_| line.len() <= MAX_LINE) {
        Scanner::new(line, has_url).run(0, line.len(), Ctx::default(), &mut out);
        out.spans.sort_by_key(|(r, _)| r.start);
        out.hidden.sort_by_key(|r| r.start);
        out.groups.sort_by_key(|r| r.start);
        out.links.sort_by_key(|l| l.text.start);
    }
    out
}

fn shift(r: Range<usize>, by: usize) -> Range<usize> {
    r.start + by..r.end + by
}

/// A cheap test, in one pass over the bytes, that skips the scan of a line without any character
/// it reacts to. `Some(has_url)` says the line is worth scanning and whether it holds `://`.
fn worth_scanning(line: &str) -> Option<bool> {
    let b = line.as_bytes();
    let (mut any, mut url) = (false, false);
    for (i, &c) in b.iter().enumerate() {
        match c {
            b'*' | b'_' | b'~' | b'`' | b'[' | b'<' | b'\\' => any = true,
            b':' if b[i + 1..].starts_with(b"//") => {
                any = true;
                url = true;
                break;
            }
            _ => {}
        }
    }
    any.then_some(url)
}

/// What an item being scanned sits inside: a style cannot nest in itself, and a link label holds
/// no link and no code.
#[derive(Clone, Copy, Default)]
struct Ctx {
    bold: bool,
    italic: bool,
    strike: bool,
    label: bool,
}

impl Ctx {
    fn in_emphasis(self) -> bool {
        self.bold || self.italic || self.strike
    }

    fn inside(self, style: Style) -> Ctx {
        let mut ctx = self;
        match style {
            Style::Bold => ctx.bold = true,
            Style::Italic => ctx.italic = true,
            Style::Strike => ctx.strike = true,
            _ => {}
        }
        ctx
    }
}

struct Scanner<'a> {
    b: &'a [u8],
    /// The line holds `://` somewhere, so a bare url may start in it.
    has_url: bool,
}

impl<'a> Scanner<'a> {
    fn new(line: &'a str, has_url: bool) -> Self {
        Scanner {
            b: line.as_bytes(),
            has_url,
        }
    }

    /// Scan `from..to`: each position starts an item, or is plain text.
    fn run(&self, from: usize, to: usize, ctx: Ctx, out: &mut Parsed) {
        let mut i = from;
        while i < to {
            // Most bytes of a line cannot start anything: skip them without looking further.
            if self.can_start(self.b[i]) {
                i = self.item(i, to, ctx, out).unwrap_or(i + 1);
            } else {
                i += 1;
            }
        }
    }

    /// True for a byte an item can start with.
    fn can_start(&self, c: u8) -> bool {
        matches!(c, b'\\' | b'`' | b'*' | b'_' | b'~' | b'[' | b'<')
            || (self.has_url && c.is_ascii_alphabetic())
    }

    /// The item that starts at `i`, if any: its styles and hidden bytes are pushed to `out` and the
    /// position after it is returned. Nothing that is not plain text and does not parse is pushed.
    fn item(&self, i: usize, to: usize, ctx: Ctx, out: &mut Parsed) -> Option<usize> {
        let b = self.b;
        match b[i] {
            b'\\' if i + 1 < to && is_escapable(b[i + 1]) => {
                out.hidden.push(i..i + 1);
                out.groups.push(i..i + 2);
                Some(i + 2)
            }
            b'`' if !ctx.label => self.code(i, to, out),
            b'*' if !ctx.bold => self.emphasis(i, to, ctx, out, Style::Bold, b'*'),
            b'_' if !ctx.italic && (i == 0 || !b[i - 1].is_ascii_alphanumeric()) => {
                self.emphasis(i, to, ctx, out, Style::Italic, b'_')
            }
            b'~' if !ctx.strike => self.emphasis(i, to, ctx, out, Style::Strike, b'~'),
            b'[' if !ctx.label => self.markdown_link(i, to, ctx, out),
            b'<' if !ctx.label => self.angle_link(i, to, out),
            c if self.has_url && c.is_ascii_alphabetic() && !ctx.in_emphasis() && !ctx.label => {
                self.bare_url(i, to, out)
            }
            _ => None,
        }
    }

    /// `ch x ch` or `ch ch x ch ch`, the double form first.
    fn emphasis(
        &self,
        i: usize,
        to: usize,
        ctx: Ctx,
        out: &mut Parsed,
        style: Style,
        ch: u8,
    ) -> Option<usize> {
        if i + 1 < to
            && self.b[i + 1] == ch
            && let Some(end) = self.emphasis_of(i, 2, to, ctx, out, style, ch)
        {
            return Some(end);
        }
        self.emphasis_of(i, 1, to, ctx, out, style, ch)
    }

    #[allow(clippy::too_many_arguments)]
    fn emphasis_of(
        &self,
        i: usize,
        open: usize,
        to: usize,
        ctx: Ctx,
        out: &mut Parsed,
        style: Style,
        ch: u8,
    ) -> Option<usize> {
        let start = i + open;
        if start >= to || self.b[start] == ch {
            return None;
        }
        let inner = ctx.inside(style);
        // The first closing delimiter that is not inside a nested item.
        let mut j = start;
        let close = loop {
            if j >= to {
                return None;
            }
            if j > start && self.b[j] == ch && (open == 1 || (j + 1 < to && self.b[j + 1] == ch)) {
                break j;
            }
            if self.b[j] == b'\\' && j + 1 < to && is_escapable(self.b[j + 1]) {
                j += 2;
            } else if self.can_start(self.b[j])
                && let Some(end) = self.item(j, to, inner, &mut Parsed::default())
            {
                j = end;
            } else {
                j += 1;
            }
        };
        // `_foo_bar`: a closing underscore with a letter or digit after it is not a closer, and the
        // whole run stays plain.
        if ch == b'_' && close + open < to && self.b[close + open].is_ascii_alphanumeric() {
            return None;
        }
        if self.is_blank(start, close) {
            return None;
        }
        out.hidden.push(i..start);
        out.hidden.push(close..close + open);
        out.groups.push(i..close + open);
        out.spans.push((start..close, style));
        self.run(start, close, inner, out);
        Some(close + open)
    }

    /// `` `x` ``: one pair of backticks around one or more characters, none of them a backtick.
    fn code(&self, i: usize, to: usize, out: &mut Parsed) -> Option<usize> {
        let close = (i + 1..to).find(|&j| self.b[j] == b'`')?;
        if close == i + 1 {
            return None;
        }
        out.hidden.push(i..i + 1);
        out.hidden.push(close..close + 1);
        out.groups.push(i..close + 1);
        out.spans.push((i + 1..close, Style::Code));
        Some(close + 1)
    }

    /// `[text](url)`, and `[](url)` which shows the url.
    fn markdown_link(&self, i: usize, to: usize, ctx: Ctx, out: &mut Parsed) -> Option<usize> {
        let label_end = (i + 1..to).find(|&j| self.b[j] == b']')?;
        if label_end + 1 >= to || self.b[label_end + 1] != b'(' {
            return None;
        }
        let href_start = label_end + 2;
        let href_end = self.closing_paren(href_start, to)?;
        if !valid_href(&self.b[href_start..href_end]) {
            return None;
        }
        out.groups.push(i..href_end + 1);
        if label_end == i + 1 {
            out.hidden.push(i..href_start);
            out.hidden.push(href_end..href_end + 1);
            out.spans.push((href_start..href_end, Style::Link));
            out.links.push(LinkRef {
                text: href_start..href_end,
                target: href_start..href_end,
            });
        } else {
            out.hidden.push(i..i + 1);
            out.hidden.push(label_end..href_end + 1);
            out.spans.push((i + 1..label_end, Style::Link));
            out.links.push(LinkRef {
                text: i + 1..label_end,
                target: href_start..href_end,
            });
            let label = Ctx { label: true, ..ctx };
            self.run(i + 1, label_end, label, out);
        }
        Some(href_end + 1)
    }

    /// The `)` that closes a url starting at `from`, with balanced parentheses and no whitespace.
    fn closing_paren(&self, from: usize, to: usize) -> Option<usize> {
        let mut depth = 0usize;
        for j in from..to {
            match self.b[j] {
                b'(' => depth += 1,
                b')' if depth == 0 => return Some(j),
                b')' => depth -= 1,
                c if c.is_ascii_whitespace() => return None,
                _ => {}
            }
        }
        None
    }

    /// `<url|text>`: the title is plain text.
    fn angle_link(&self, i: usize, to: usize, out: &mut Parsed) -> Option<usize> {
        let close = (i + 1..to).find(|&j| self.b[j] == b'>')?;
        let bar = (i + 1..close).find(|&j| self.b[j] == b'|')?;
        let (href, title) = (&self.b[i + 1..bar], &self.b[bar + 1..close]);
        if title.is_empty() || title.contains(&b'<') || !valid_href(href) {
            return None;
        }
        out.hidden.push(i..bar + 1);
        out.hidden.push(close..close + 1);
        out.groups.push(i..close + 1);
        out.spans.push((bar + 1..close, Style::Link));
        out.links.push(LinkRef {
            text: bar + 1..close,
            target: i + 1..bar,
        });
        Some(close + 1)
    }

    /// `scheme://rest`, starting at a word start; trailing punctuation is not part of it.
    fn bare_url(&self, i: usize, to: usize, out: &mut Parsed) -> Option<usize> {
        if i > 0 && self.b[i - 1].is_ascii_alphanumeric() {
            return None;
        }
        let scheme = (i..to.min(i + 33))
            .take_while(|&j| is_scheme_char(self.b[j]) || self.b[j] == b'.')
            .count();
        let colon = i + scheme;
        if scheme == 0 || !self.b[colon..to].starts_with(b"://") {
            return None;
        }
        let body = colon + 3;
        let mut end = (body..to)
            .find(|&j| self.b[j].is_ascii_whitespace())
            .unwrap_or(to);
        while end > body {
            match self.b[end - 1] {
                b'.' | b',' | b';' | b':' | b'!' | b'?' | b'\'' | b'"' | b'>' => end -= 1,
                b')' if unbalanced_close(&self.b[body..end], b'(', b')') => end -= 1,
                b']' if unbalanced_close(&self.b[body..end], b'[', b']') => end -= 1,
                _ => break,
            }
        }
        if end == body {
            return None;
        }
        out.spans.push((i..end, Style::Link));
        out.links.push(LinkRef {
            text: i..end,
            target: i..end,
        });
        Some(end)
    }

    /// True when `from..to` holds only whitespace.
    fn is_blank(&self, from: usize, to: usize) -> bool {
        // The slice is ASCII-delimited, so it is valid UTF-8 text.
        std::str::from_utf8(&self.b[from..to]).is_ok_and(|s| s.trim().is_empty())
    }
}

/// True when `s` has more `close` than `open`, so its last `close` is not part of a pair.
fn unbalanced_close(s: &[u8], open: u8, close: u8) -> bool {
    s.iter().filter(|&&c| c == close).count() > s.iter().filter(|&&c| c == open).count()
}

fn is_escapable(c: u8) -> bool {
    matches!(c, b'*' | b'_' | b'~' | b'`' | b'#' | b'.')
}

fn is_scheme_char(c: u8) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, b'+' | b'-')
}

/// What the web client accepts as the target of a link: a `scheme://` url, a host with a dot (or
/// `localhost`), a scheme without slashes (`mailto:`), or `+` and digits. No whitespace.
fn valid_href(h: &[u8]) -> bool {
    if h.is_empty() || h.iter().any(|c| c.is_ascii_whitespace()) {
        return false;
    }
    let scheme = h.iter().take_while(|&&c| is_scheme_char(c)).count();
    if (1..=32).contains(&scheme) && h.get(scheme) == Some(&b':') && h.len() > scheme + 1 {
        return true;
    }
    if h[0] == b'+' {
        return h.len() > 1 && h[1..].iter().all(u8::is_ascii_digit);
    }
    let host_end = h
        .iter()
        .position(|c| matches!(c, b'/' | b'?' | b'#' | b':'))
        .unwrap_or(h.len());
    let host = &h[..host_end];
    let host_ok = host
        .iter()
        .all(|&c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.'));
    host_ok
        && (host == b"localhost"
            || (host.contains(&b'.') && host[0] != b'.' && host[host.len() - 1] != b'.'))
}

// The markers a wrapped text carries. Each style has a start and an end marker taken from the
// Unicode tag block, which `sanitize` removes from server text (so only the client can write one)
// and which measures zero columns. A style has its own end marker, since a mention can end after
// the style around it does (`_hi @bob_`).
const START_FIRST: u32 = 0xe_0021;
const END_FIRST: u32 = 0xe_0031;

fn start_char(style: Style) -> char {
    char::from_u32(START_FIRST + style.index() as u32).unwrap_or('\u{e0021}')
}

fn end_char(style: Style) -> char {
    char::from_u32(END_FIRST + style.index() as u32).unwrap_or('\u{e0031}')
}

/// True for any character `mark` writes: a mention marker or end (`ui::mention`), or the start or
/// end of a style. A cheap test on the code point, as it runs for every character of every row.
fn is_marker(c: char) -> bool {
    matches!(
        c as u32,
        0x2066..=0x2069 | 0x202c | 0xe_0021..=0xe_0025 | 0xe_0031..=0xe_0035
    )
}

fn style_of_start(c: char) -> Option<Style> {
    Style::ALL.into_iter().find(|&s| start_char(s) == c)
}

fn style_of_end(c: char) -> Option<Style> {
    Style::ALL.into_iter().find(|&s| end_char(s) == c)
}

/// What a range of a drawn row is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Style(Style),
    Mention(Kind),
}

/// `text` ready to wrap: the hidden delimiters taken out, and a start marker before and an end
/// marker after each styled range and each mention token (`tokens`, from `mention::tokens` on the
/// same `text`). Text with nothing to do is returned as it is, without allocating.
pub fn mark<'a>(text: &'a str, parsed: &Parsed, tokens: &[(Range<usize>, Kind)]) -> Cow<'a, str> {
    if parsed.is_empty() && tokens.is_empty() {
        return Cow::Borrowed(text);
    }
    let inserts = inserts(parsed, tokens);
    let mut out = String::with_capacity(text.len() + inserts.len() * 4);
    let (mut next, mut hidden) = (0, 0);
    let emit_inserts = |out: &mut String, upto: usize, next: &mut usize| {
        while *next < inserts.len() && inserts[*next].0 <= upto {
            out.push(inserts[*next].2);
            *next += 1;
        }
    };
    for (at, c) in text.char_indices() {
        emit_inserts(&mut out, at, &mut next);
        while hidden < parsed.hidden.len() && parsed.hidden[hidden].end <= at {
            hidden += 1;
        }
        if !(hidden < parsed.hidden.len() && parsed.hidden[hidden].start <= at) {
            out.push(c);
        }
    }
    emit_inserts(&mut out, text.len(), &mut next);
    Cow::Owned(out)
}

/// The markers to put into a text, as (byte position, order, marker): a start marker before each
/// styled range and each mention token, an end marker after it. An end goes before a start at the
/// same position so two ranges that touch are not read as one. Sorted by position.
pub(crate) fn inserts(parsed: &Parsed, tokens: &[(Range<usize>, Kind)]) -> Vec<(usize, u8, char)> {
    let mut inserts: Vec<(usize, u8, char)> = Vec::new();
    for (r, style) in &parsed.spans {
        inserts.push((r.start, 1, start_char(*style)));
        inserts.push((r.end, 0, end_char(*style)));
    }
    for (r, kind) in tokens {
        inserts.push((r.start, 1, mention::start_marker(*kind)));
        inserts.push((r.end, 0, mention::END));
    }
    inserts.sort_by_key(|&(at, order, _)| (at, order));
    inserts
}

/// The style of the piece `a..b` of a row given its `marks`, laid over `base`: the markdown styles
/// first, in their fixed order, then the kind of mention.
pub fn piece_style(
    marks: &[(Range<usize>, Mark)],
    a: usize,
    b: usize,
    base: ratatui::style::Style,
    theme: &Theme,
) -> ratatui::style::Style {
    let covers = |r: &Range<usize>| r.start <= a && b <= r.end;
    let styles = marks
        .iter()
        .filter(|(r, _)| covers(r))
        .fold(Styles::NONE, |set, (_, mark)| match mark {
            Mark::Style(style) => set.with(*style),
            Mark::Mention(_) => set,
        });
    let look = styles.over(base, theme);
    match marks.iter().find_map(|(r, mark)| match mark {
        Mark::Mention(kind) if covers(r) => Some(*kind),
        _ => None,
    }) {
        Some(kind) => look.patch(kind.style(theme)),
        None => look,
    }
}

/// What is open at the end of a drawn row, carried to the start of the next: a style or a mention
/// cut by wrapping is a range in both rows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Open {
    styles: Styles,
    mention: Option<Kind>,
}

/// One wrapped row of marked text without its markers, and the ranges of it (bytes of the clean
/// row) that are styled or are a mention, in the order they end. Ranges overlap where styles nest.
pub fn strip(row: &str, open: &mut Open) -> (String, Vec<(Range<usize>, Mark)>) {
    if *open == Open::default() && !row.contains(is_marker) {
        return (row.to_string(), Vec::new());
    }
    let mut clean = String::with_capacity(row.len());
    let mut ranges = Vec::new();
    // Where each open style, and the open mention, starts in `clean`: 0 when it came from the
    // previous row.
    let mut from = [0usize; 5];
    let mut mention_from = 0;
    for c in row.chars() {
        if let Some(style) = style_of_start(c) {
            open.styles = open.styles.with(style);
            from[style.index()] = clean.len();
        } else if let Some(style) = style_of_end(c) {
            if open.styles.contains(style) {
                open.styles = open.styles.without(style);
                let start = from[style.index()];
                if start < clean.len() {
                    ranges.push((start..clean.len(), Mark::Style(style)));
                }
            }
        } else if let Some(kind) = mention::marker_kind(c) {
            open.mention = Some(kind);
            mention_from = clean.len();
        } else if c == mention::END {
            if let Some(kind) = open.mention.take()
                && mention_from < clean.len()
            {
                ranges.push((mention_from..clean.len(), Mark::Mention(kind)));
            }
        } else {
            clean.push(c);
        }
    }
    for style in Style::ALL {
        if open.styles.contains(style) && from[style.index()] < clean.len() {
            ranges.push((from[style.index()]..clean.len(), Mark::Style(style)));
        }
    }
    if let Some(kind) = open.mention
        && mention_from < clean.len()
    {
        ranges.push((mention_from..clean.len(), Mark::Mention(kind)));
    }
    (clean, ranges)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The drawn text of `text`, with each styled run written `flags{run}` (`b` bold, `i` italic,
    /// `s` strike, `c` code, `l` link, in that order), so a test reads like the screen.
    fn view(text: &str) -> String {
        let p = scan(text);
        let mut out = String::new();
        let mut current = Styles::NONE;
        let mut chars = text.char_indices().filter(|&(at, _)| !p.is_hidden(at));
        let flags = |s: Styles| -> String {
            [
                (Style::Bold, 'b'),
                (Style::Italic, 'i'),
                (Style::Strike, 's'),
                (Style::Code, 'c'),
                (Style::Link, 'l'),
            ]
            .iter()
            .filter(|(st, _)| s.contains(*st))
            .map(|(_, c)| *c)
            .collect()
        };
        for (at, c) in chars.by_ref() {
            let now = p.styles_at(at);
            if now != current {
                if !current.is_empty() {
                    out.push('}');
                }
                if !now.is_empty() {
                    out.push_str(&flags(now));
                    out.push('{');
                }
                current = now;
            }
            out.push(c);
        }
        if !current.is_empty() {
            out.push('}');
        }
        out
    }

    #[test]
    fn bold_forms() {
        assert_eq!(view("this is *important*"), "this is b{important}");
        assert_eq!(view("**urgent** now"), "b{urgent} now");
    }

    #[test]
    fn italic_forms() {
        assert_eq!(view("_maybe_ or __perhaps__"), "i{maybe} or i{perhaps}");
    }

    #[test]
    fn strike_forms() {
        assert_eq!(view("~old~ ~~older~~"), "s{old} s{older}");
    }

    #[test]
    fn a_star_never_makes_italic_and_an_underscore_never_makes_bold() {
        assert_eq!(view("*x*"), "b{x}");
        assert_eq!(view("_x_"), "i{x}");
    }

    #[test]
    fn code_is_one_pair_of_backticks() {
        assert_eq!(view("run `cargo test` now"), "run c{cargo test} now");
    }

    #[test]
    fn ranges_and_hidden_bytes_are_byte_offsets() {
        let p = scan("a *bc* d");
        assert_eq!(p.spans, vec![(3..5, Style::Bold)]);
        assert_eq!(p.hidden, vec![2..3, 5..6]);
        let p = scan("é **x**");
        assert_eq!(p.spans, vec![(5..6, Style::Bold)]);
        assert_eq!(p.hidden, vec![3..5, 6..8]);
    }

    #[test]
    fn offsets_continue_across_lines() {
        let p = scan("one\n*two*");
        assert_eq!(p.spans, vec![(5..8, Style::Bold)]);
        assert_eq!(p.hidden, vec![4..5, 8..9]);
    }

    #[test]
    fn text_without_a_delimiter_is_not_scanned() {
        assert!(scan("just words, 100% plain").is_empty());
    }

    // The edge cases of the web client's grammar (see design.md).

    #[test]
    fn unclosed_delimiters_are_plain() {
        for text in ["*abc", "abc_", "~abc", "`abc", "**abc"] {
            assert!(scan(text).spans.is_empty(), "{text}");
        }
        assert_eq!(view("*abc"), "*abc");
        // A star that cannot open is plain and the next one may open.
        assert_eq!(view("**abc*"), "*b{abc}");
    }

    #[test]
    fn empty_and_blank_pairs_are_plain() {
        for text in ["**", "__", "~~", "``", "****", "* *", "_ _", "~~ ~~"] {
            assert!(scan(text).is_empty(), "{text}");
        }
    }

    #[test]
    fn closing_stops_at_the_first_closer() {
        assert_eq!(view("*a* b*"), "b{a} b*");
    }

    #[test]
    fn there_is_no_whitespace_rule_at_the_edges() {
        assert_eq!(view("x*y*z"), "xb{y}z");
        assert_eq!(view("* x*"), "b{ x}");
    }

    #[test]
    fn an_underscore_after_a_letter_or_digit_is_plain() {
        assert!(scan("use snake_case_name here").is_empty());
        assert!(scan("a_b_ c").is_empty());
        assert!(scan("x1_y_").is_empty());
    }

    #[test]
    fn an_italic_closed_before_a_letter_is_plain() {
        assert!(scan("_foo_bar").spans.is_empty());
        assert_eq!(view("_foo_ bar"), "i{foo} bar");
        assert_eq!(view("(_foo_)"), "(i{foo})");
    }

    #[test]
    fn a_backslash_makes_the_character_literal() {
        assert_eq!(view("\\*not bold\\*"), "*not bold*");
        let p = scan("\\*a\\*");
        assert!(p.spans.is_empty());
        assert_eq!(p.hidden, vec![0..1, 3..4]);
        assert_eq!(view("\\_ \\~ \\` \\# \\."), "_ ~ ` # .");
        assert_eq!(view("a\\b"), "a\\b");
    }

    #[test]
    fn code_content_is_literal() {
        assert_eq!(view("`*x* _y_ ~z~`"), "c{*x* _y_ ~z~}");
        assert_eq!(view("`\\*`"), "c{\\*}");
        assert_eq!(view("`[a](https://x.com)`"), "c{[a](https://x.com)}");
    }

    #[test]
    fn a_code_pair_needs_text_and_no_inner_backtick() {
        assert!(scan("``").is_empty());
        assert_eq!(view("a `` b"), "a `` b");
    }

    #[test]
    fn no_style_crosses_a_line_break() {
        assert!(scan("*start\nend*").spans.is_empty());
        assert!(scan("`a\nb`").spans.is_empty());
        assert_eq!(view("*a*\n_b_"), "b{a}\ni{b}");
    }

    #[test]
    fn a_fenced_block_is_left_as_written() {
        let text = "*a*\n```rust\nlet *p = x_y_;\n```\n_b_";
        let p = scan(text);
        assert_eq!(view(text), "b{a}\n```rust\nlet *p = x_y_;\n```\ni{b}");
        assert_eq!(p.spans.len(), 2);
        // Three backticks around text on one line is not a fence.
        assert!(scan("```x``` *y*").spans.contains(&(9..10, Style::Bold)));
        // A fence that is never closed is no fence: its lines are styled as usual.
        assert_eq!(view("```\n*a*"), "```\nb{a}");
        // A block with no body is no fence either.
        assert_eq!(view("```\n```\n*a*"), "```\n```\nb{a}");
    }

    #[test]
    fn a_long_line_is_left_plain() {
        let text = format!("*{}*", "a".repeat(MAX_LINE));
        assert!(scan(&text).is_empty());
    }

    #[test]
    fn many_unclosed_delimiters_stay_fast() {
        let text = "*_~[<".repeat(800);
        let p = scan(&text);
        assert!(p.spans.len() < text.len());
    }

    // Nesting.

    #[test]
    fn styles_nest_in_each_other() {
        assert_eq!(view("*bold _and italic_*"), "b{bold }bi{and italic}");
        assert_eq!(view("_a ~b~ c_"), "i{a }is{b}i{ c}");
        assert_eq!(view("~*x*~"), "bs{x}");
    }

    #[test]
    fn a_style_does_not_nest_in_itself() {
        // The first `*` after the opener closes it, and the next two pair up on their own.
        assert_eq!(view("*a *b* c*"), "b{a }bb{ c}");
    }

    #[test]
    fn three_stars_follow_the_grammar_not_a_guess() {
        // Recorded behaviour of this scanner; to be compared with the web client (design.md,
        // Open Questions): a literal star, bold `x`, a literal star.
        assert_eq!(view("***x***"), "*b{x}*");
    }

    #[test]
    fn code_inside_a_style_is_code() {
        assert_eq!(view("*see `x` now*"), "b{see }bc{x}b{ now}");
    }

    #[test]
    fn a_code_span_shields_a_closer() {
        assert_eq!(view("*a `*` b*"), "b{a }bc{*}b{ b}");
    }

    #[test]
    fn mentions_and_emoji_are_just_text_to_the_scanner() {
        assert_eq!(view("*ping @bob :tada:*"), "b{ping @bob :tada:}");
    }

    // Links.

    #[test]
    fn a_labelled_link_shows_its_label() {
        assert_eq!(
            view("see [the docs](https://example.com/d)"),
            "see l{the docs}"
        );
    }

    #[test]
    fn an_empty_label_shows_the_url() {
        assert_eq!(view("[](https://example.com)"), "l{https://example.com}");
    }

    #[test]
    fn an_angle_link_shows_its_title() {
        assert_eq!(view("go <https://example.com|here> now"), "go l{here} now");
        assert_eq!(view("<example.com|>"), "<example.com|>");
    }

    #[test]
    fn a_bare_url_is_a_link_as_written() {
        assert_eq!(view("https://example.com/x"), "l{https://example.com/x}");
        assert_eq!(
            view("see https://example.com/a_b_c."),
            "see l{https://example.com/a_b_c}."
        );
        assert_eq!(
            view("(https://example.com/a_(b))"),
            "(l{https://example.com/a_(b)})"
        );
    }

    #[test]
    fn plain_words_with_a_dot_are_not_links() {
        assert!(scan("open file.txt and node.js").is_empty());
        assert!(scan("ratio://").spans.is_empty());
    }

    #[test]
    fn a_label_may_hold_emphasis() {
        assert_eq!(view("[*docs*](https://example.com)"), "bl{docs}");
        assert_eq!(view("[a _b_ c](https://example.com)"), "l{a }il{b}l{ c}");
    }

    #[test]
    fn a_label_holds_no_link_and_no_code() {
        assert_eq!(view("[`x`](https://example.com)"), "l{`x`}");
    }

    #[test]
    fn a_link_inside_a_style_is_a_link_but_a_bare_url_is_not() {
        assert_eq!(view("*[a](https://x.com)*"), "bl{a}");
        assert_eq!(view("*see https://x.com*"), "b{see https://x.com}");
    }

    #[test]
    fn an_invalid_target_leaves_the_text_as_written() {
        assert_eq!(view("[text](not a url)"), "[text](not a url)");
        assert_eq!(view("[text](nothing)"), "[text](nothing)");
        assert_eq!(view("[text]()"), "[text]()");
        assert_eq!(view("[text] (https://x.com)"), "[text] (l{https://x.com})");
    }

    #[test]
    fn valid_targets() {
        for href in [
            "https://example.com",
            "example.com/path",
            "localhost",
            "localhost:3000/x",
            "mailto:a@b.com",
            "+351912345678",
            "a-b.example.org?q=1#x",
        ] {
            assert!(valid_href(href.as_bytes()), "{href}");
        }
        for href in [
            "",
            "nodots",
            "a b",
            "/relative",
            "#anchor",
            ".x.",
            "+12ab",
            "x:",
        ] {
            assert!(!valid_href(href.as_bytes()), "{href}");
        }
    }

    #[test]
    fn a_url_with_parentheses_is_balanced() {
        assert_eq!(
            view("[w](https://en.wikipedia.org/wiki/A_(b)) end"),
            "l{w} end"
        );
    }

    // Link targets.

    /// The (drawn text, target) of each link of `text`.
    fn links(text: &str) -> Vec<(String, String)> {
        let p = scan(text);
        p.links
            .iter()
            .map(|l| (p.drawn(text, &l.text), text[l.target.clone()].to_string()))
            .collect()
    }

    fn pair(a: &str, b: &str) -> (String, String) {
        (a.to_string(), b.to_string())
    }

    #[test]
    fn each_form_of_link_keeps_its_text_and_its_target() {
        assert_eq!(
            links("see [the docs](https://example.com/d) now"),
            vec![pair("the docs", "https://example.com/d")]
        );
        assert_eq!(
            links("go <https://example.com|here>"),
            vec![pair("here", "https://example.com")]
        );
        assert_eq!(
            links("[](https://example.com)"),
            vec![pair("https://example.com", "https://example.com")]
        );
        assert_eq!(
            links("a https://example.org/x. b"),
            vec![pair("https://example.org/x", "https://example.org/x")]
        );
    }

    #[test]
    fn links_come_in_the_order_of_their_text_across_lines() {
        let got =
            links("one https://a.example/1\n[two](https://b.example/2) and https://c.example/3");
        assert_eq!(
            got,
            vec![
                pair("https://a.example/1", "https://a.example/1"),
                pair("two", "https://b.example/2"),
                pair("https://c.example/3", "https://c.example/3"),
            ]
        );
        // Ranges are byte offsets into the whole text.
        let text = "é [a](https://x.example)";
        let p = scan(text);
        assert_eq!(&text[p.links[0].target.clone()], "https://x.example");
    }

    #[test]
    fn a_styled_label_is_drawn_without_its_delimiters() {
        assert_eq!(
            links("[*docs* and `x`](https://example.com)"),
            vec![pair("docs and `x`", "https://example.com")]
        );
        // A link inside emphasis is still a link.
        assert_eq!(
            links("*see [a](https://x.example)*"),
            vec![pair("a", "https://x.example")]
        );
    }

    #[test]
    fn text_without_a_link_has_none_and_code_is_not_searched() {
        assert!(scan("just *bold* text and file.txt").links.is_empty());
        assert!(
            scan("`[a](https://x.example)` and `https://y.example`")
                .links
                .is_empty()
        );
        assert!(scan("[text](not a url)").links.is_empty());
        // A bare url inside bold is not a link, as in the web client.
        assert!(scan("*see https://x.example*").links.is_empty());
    }

    // Markers.

    fn marked(text: &str, tokens: &[(Range<usize>, Kind)]) -> String {
        mark(text, &scan(text), tokens).into_owned()
    }

    #[test]
    fn mark_hides_the_delimiters_and_wraps_a_range_in_markers() {
        let m = marked("a *bc* d", &[]);
        assert_eq!(
            m,
            format!("a {}bc{} d", start_char(Style::Bold), end_char(Style::Bold))
        );
    }

    #[test]
    fn mark_without_anything_to_do_does_not_allocate() {
        assert!(matches!(
            mark("plain", &scan("plain"), &[]),
            Cow::Borrowed(_)
        ));
    }

    #[test]
    fn markers_measure_nothing() {
        use unicode_width::UnicodeWidthStr;
        let m = marked("*bold _it_* `c` [l](https://x.com) ~s~", &[]);
        assert_eq!(m.width(), "bold it c l s".width());
    }

    #[test]
    fn server_text_cannot_carry_a_style_marker() {
        let hostile = format!("a{}b{}c", start_char(Style::Code), end_char(Style::Code));
        assert_eq!(crate::ui::sanitize::sanitize(&hostile), "abc");
    }

    #[test]
    fn strip_gives_ranges_that_nest() {
        let m = marked("*bold _and italic_*", &[]);
        let (clean, ranges) = strip(&m, &mut Open::default());
        assert_eq!(clean, "bold and italic");
        assert_eq!(
            ranges,
            vec![
                (5..15, Mark::Style(Style::Italic)),
                (0..15, Mark::Style(Style::Bold)),
            ]
        );
    }

    #[test]
    fn a_style_cut_by_wrapping_is_a_range_in_both_rows() {
        let m = marked("*one two three*", &[]);
        let rows = textwrap::wrap(&m, 8);
        assert!(rows.len() >= 2);
        let mut open = Open::default();
        let mut covered = Vec::new();
        for row in &rows {
            let (clean, ranges) = strip(row, &mut open);
            assert_eq!(
                ranges,
                vec![(0..clean.len(), Mark::Style(Style::Bold))],
                "{row:?}"
            );
            covered.push(clean);
        }
        assert_eq!(open, Open::default());
        assert_eq!(covered.join(" "), "one two three");
    }

    #[test]
    fn a_mention_inside_bold_has_both_marks() {
        let text = "*ping @bob*";
        let tokens = mention::tokens(text, None, None);
        let m = mark(text, &scan(text), &tokens);
        let (clean, ranges) = strip(&m, &mut Open::default());
        assert_eq!(clean, "ping @bob");
        assert!(ranges.contains(&(5..9, Mark::Mention(Kind::User))));
        assert!(ranges.contains(&(0..9, Mark::Style(Style::Bold))));
    }

    #[test]
    fn a_mention_may_end_after_the_style_around_it() {
        // `@bob_` is a name by shape, and the italic closes before its last character.
        let text = "_hi @bob_";
        let tokens = mention::tokens(text, None, None);
        let m = mark(text, &scan(text), &tokens);
        let (clean, ranges) = strip(&m, &mut Open::default());
        assert_eq!(clean, "hi @bob");
        assert!(ranges.contains(&(0..7, Mark::Style(Style::Italic))));
        assert!(ranges.contains(&(3..7, Mark::Mention(Kind::User))));
    }

    #[test]
    fn styles_layer_over_the_body_style_and_the_later_one_wins() {
        use ratatui::style::{Color, Modifier, Style as Look};
        let theme = Theme {
            messages_bold: Look::new().fg(Color::Red).add_modifier(Modifier::BOLD),
            messages_italic: Look::new().fg(Color::Green).add_modifier(Modifier::ITALIC),
            messages_link: Look::new().fg(Color::Cyan),
            ..Theme::default()
        };
        let body = Look::new().bg(Color::Black);
        let both = Styles::NONE.with(Style::Bold).with(Style::Italic);
        let drawn = both.over(body, &theme);
        assert_eq!(drawn.fg, Some(Color::Green));
        assert_eq!(drawn.bg, Some(Color::Black));
        assert!(
            drawn
                .add_modifier
                .contains(Modifier::BOLD | Modifier::ITALIC)
        );
        let linked = Styles::NONE
            .with(Style::Bold)
            .with(Style::Link)
            .over(body, &theme);
        assert_eq!(linked.fg, Some(Color::Cyan));
        assert!(linked.add_modifier.contains(Modifier::BOLD));
        assert_eq!(Styles::NONE.over(body, &theme), body);
    }

    #[test]
    fn a_row_with_no_marker_and_nothing_open_is_returned_as_it_is() {
        let (clean, ranges) = strip("plain row", &mut Open::default());
        assert_eq!(clean, "plain row");
        assert!(ranges.is_empty());
    }
}
