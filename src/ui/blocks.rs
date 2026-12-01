//! Which lines of a message are blocks, the way the Rocket.Chat web client reads them.
//!
//! `parse` gives every line of a text a kind: a paragraph, a quote, a list item, a heading, a rule,
//! a line of fenced code or a fence, and the byte range of the line's content (the text after the
//! syntax). The rules follow the grammar of `@rocket.chat/message-parser`:
//!
//! - Formats are tried in this order: quote, fenced code, rule, heading, task, ordered list,
//!   unordered list. A line that matches none is a paragraph of its own.
//! - A quote line starts with `>` (spaces or tabs after it are not content); quotes do not nest.
//! - A heading is one to four `#`, a space or tab, and text. A rule is three or more `-` and
//!   nothing else.
//! - A list item is `-` or `*`, digits and `.`, or `- [ ]` and `- [x]`, then a space or tab and
//!   text. The number as typed is kept. A list line indented below a list line is nested, and a
//!   blank line or any other line ends the list.
//! - A fence is three or more backticks and only an optional language, at least one body line and
//!   a closing line of the same number of backticks. A fence never closed is not a fence.
//! - A table is a closed row (it starts and ends with `|`), a delimiter row (`|:--|:-:|--:|`) and
//!   any number of closed rows; any other line ends it. `cells` splits a row.
//!
//! Pure: no IO. How a block is drawn is for `ui::wrap`; the text itself is never changed.

use std::ops::Range;

/// What a line of a message is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    Paragraph,
    Quote,
    /// A list item at `depth` (0 for a top-level item).
    Item {
        marker: Marker,
        depth: usize,
    },
    /// A heading of one to four `#`.
    Heading,
    Rule,
    /// A line of a fenced block, as written.
    Code,
    /// A line that opens or closes a fenced block: not drawn.
    Fence,
    /// A line of a table; the layout reads the lines of one table together.
    Table(TableLine),
}

/// Which line of a table a line is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TableLine {
    Header,
    /// The delimiter row, with the alignment of each column.
    Delimiter(Vec<Align>),
    Row,
}

/// The alignment of a table column.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
}

/// The marker of a list item.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Marker {
    /// `-` or `*`.
    Bullet,
    /// The digits as typed, without the `.`.
    Ordered(String),
    /// `- [ ]` (false) or `- [x]` (true).
    Task(bool),
}

/// One line of the text: its kind and the bytes of the text that are its content.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlockLine {
    pub kind: Kind,
    pub content: Range<usize>,
}

/// What a line is in a fenced block.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// Not part of a fenced block.
    None,
    /// The opening fence.
    Open,
    /// A line of the block.
    Body,
    /// The closing fence.
    Close,
}

/// The characters a fence's language may hold.
fn is_language_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, ' ' | '_' | '-' | '.')
}

/// The number of backticks (three or more) of an opening fence line, if it is one: only an optional
/// language may follow them, so three backticks around text on one line is not a fence.
fn open_fence(line: &str) -> Option<usize> {
    let ticks = line.bytes().take_while(|&b| b == b'`').count();
    (ticks >= 3 && line[ticks..].chars().all(is_language_char)).then_some(ticks)
}

/// True for a line that closes a fence of `ticks` backticks: exactly that many, then nothing but
/// spaces or tabs.
fn closes_fence(line: &str, ticks: usize) -> bool {
    let n = line.bytes().take_while(|&b| b == b'`').count();
    n == ticks && line[n..].chars().all(|c| matches!(c, ' ' | '\t'))
}

/// The line that closes the fence of `ticks` backticks opened at `open`, if there is one. At least
/// one body line must come first. A block of three backticks cannot hold three in a body line (the
/// grammar's code lines exclude them), so such a line ends the search; only a longer fence can show
/// three.
fn closing_line(lines: &[&str], open: usize, ticks: usize) -> Option<usize> {
    for (j, line) in lines.iter().enumerate().skip(open + 1) {
        if closes_fence(line, ticks) {
            return (j > open + 1).then_some(j);
        }
        if ticks == 3 && line.contains("```") {
            return None;
        }
    }
    None
}

/// For each of `lines`, its part in a fenced block. An opening line needs a closing line of the same
/// number of backticks after at least one body line; without one it is an ordinary line, and so is
/// every line after it that does not open a block of its own.
pub fn fence_roles(lines: &[&str]) -> Vec<Role> {
    let mut roles = vec![Role::None; lines.len()];
    let mut i = 0;
    while i < lines.len() {
        match open_fence(lines[i]).and_then(|ticks| closing_line(lines, i, ticks)) {
            Some(j) => {
                roles[i] = Role::Open;
                roles[i + 1..j].fill(Role::Body);
                roles[j] = Role::Close;
                i = j + 1;
            }
            None => i += 1,
        }
    }
    roles
}

/// The columns of leading spaces and tabs of `line`, and where its text starts.
fn indent_of(line: &str) -> (usize, usize) {
    let mut columns = 0;
    for (i, c) in line.char_indices() {
        match c {
            ' ' => columns += 1,
            '\t' => columns += 4,
            _ => return (columns, i),
        }
    }
    (columns, line.len())
}

/// The text after the spaces or tabs that follow a marker, or `None` when there is no space or tab
/// or no text after it.
fn after_blanks(rest: &str) -> Option<usize> {
    let blanks = rest.len() - rest.trim_start_matches([' ', '\t']).len();
    (blanks > 0 && blanks < rest.len()).then_some(blanks)
}

/// A list item at the start of `body` (the line without its indent): its marker and the offset of
/// its text in `body`.
fn item_of(body: &str) -> Option<(Marker, usize)> {
    // A task, before the plain bullet it would otherwise be.
    if let Some(rest) = body.strip_prefix("- [")
        && let Some(flag) = rest.chars().next().filter(|c| matches!(c, ' ' | 'x'))
        && let Some(after) = rest[1..].strip_prefix(']')
        && let Some(blanks) = after_blanks(after)
    {
        return Some((Marker::Task(flag == 'x'), 3 + 1 + 1 + blanks));
    }
    let digits = body.bytes().take_while(u8::is_ascii_digit).count();
    if digits > 0
        && let Some(after) = body[digits..].strip_prefix('.')
        && let Some(blanks) = after_blanks(after)
    {
        return Some((
            Marker::Ordered(body[..digits].to_string()),
            digits + 1 + blanks,
        ));
    }
    if let Some(after) = body.strip_prefix(['-', '*'])
        && let Some(blanks) = after_blanks(after)
    {
        // As in the web client, the text of a `*` item cannot hold a `*` that is not part of
        // something else (a bold pair, a code span, an escape): `* a * b` is a paragraph.
        if body.starts_with('*') && has_bare_star(&after[blanks..]) {
            return None;
        }
        return Some((Marker::Bullet, 1 + blanks));
    }
    None
}

/// True when `text` holds a `*` that inline markdown draws as a star of its own: not a delimiter, not
/// in a code span and not escaped.
fn has_bare_star(text: &str) -> bool {
    if !text.contains('*') {
        return false;
    }
    let parsed = crate::ui::markdown::scan_line(text);
    let bytes = text.as_bytes();
    (0..bytes.len()).any(|i| {
        let escaped = i > 0 && bytes[i - 1] == b'\\' && parsed.is_hidden(i - 1);
        let in_code = parsed
            .styles_at(i)
            .contains(crate::ui::markdown::Style::Code);
        bytes[i] == b'*' && !parsed.is_hidden(i) && !in_code && !escaped
    })
}

/// A heading: one to four `#`, a space or tab and text. The offset of the text.
fn heading_of(line: &str) -> Option<usize> {
    let hashes = line.bytes().take_while(|&b| b == b'#').count();
    if !(1..=4).contains(&hashes) {
        return None;
    }
    after_blanks(&line[hashes..]).map(|blanks| hashes + blanks)
}

/// A rule: three or more `-` and nothing else but spaces or tabs around them.
fn is_rule(line: &str) -> bool {
    let t = line.trim_matches([' ', '\t']);
    t.len() >= 3 && t.bytes().all(|b| b == b'-')
}

/// The cells of `line` when it is a closed table row: it starts with `|` and ends with a `|` that is
/// not escaped, with at least one cell between. A cell is the text between two pipes, trimmed, with
/// `\|` turned into `|`. Anything else is `None`.
pub fn cells(line: &str) -> Option<Vec<String>> {
    let line = line.trim_end_matches([' ', '\t']);
    let mut chars = line.chars().peekable();
    if chars.next() != Some('|') {
        return None;
    }
    let mut cells = Vec::new();
    let mut cell = String::new();
    let mut closed = true;
    while let Some(c) = chars.next() {
        match c {
            '\\' if chars.peek() == Some(&'|') => {
                chars.next();
                cell.push('|');
                closed = false;
            }
            '|' => {
                cells.push(cell.trim_matches([' ', '\t']).to_string());
                cell.clear();
                closed = true;
            }
            _ => {
                cell.push(c);
                closed = false;
            }
        }
    }
    (closed && !cells.is_empty()).then_some(cells)
}

/// The alignments of `line` when it is a delimiter row: a closed row whose every cell is dashes with
/// an optional `:` at either end. `:--` is left, `:-:` centre, `--:` right, and no colon is left.
pub fn delimiter_aligns(line: &str) -> Option<Vec<Align>> {
    cells(line)?
        .iter()
        .map(|cell| {
            let left = cell.starts_with(':');
            let right = cell.ends_with(':') && cell.len() > 1;
            let dashes = cell.trim_start_matches(':').trim_end_matches(':');
            (!dashes.is_empty() && dashes.bytes().all(|b| b == b'-')).then_some(
                match (left, right) {
                    (true, true) => Align::Center,
                    (false, true) => Align::Right,
                    _ => Align::Left,
                },
            )
        })
        .collect()
}

/// The part of each line in a table, if any: a closed row followed by a delimiter row, then closed
/// rows until a line that is not one. Lines of a fenced block are never part of a table.
fn table_lines(lines: &[&str], roles: &[Role]) -> Vec<Option<TableLine>> {
    let mut tables = vec![None; lines.len()];
    let mut i = 0;
    while i < lines.len() {
        let delimiter =
            (i + 1 < lines.len() && roles[i] == Role::None && roles[i + 1] == Role::None)
                .then(|| cells(lines[i]).and_then(|_| delimiter_aligns(lines[i + 1])))
                .flatten();
        let Some(aligns) = delimiter else {
            i += 1;
            continue;
        };
        tables[i] = Some(TableLine::Header);
        tables[i + 1] = Some(TableLine::Delimiter(aligns));
        let mut j = i + 2;
        while j < lines.len() && roles[j] == Role::None && cells(lines[j]).is_some() {
            tables[j] = Some(TableLine::Row);
            j += 1;
        }
        i = j;
    }
    tables
}

/// The kind of every line of `text`, with the byte range of each line's content.
pub fn parse(text: &str) -> Vec<BlockLine> {
    let mut starts = Vec::new();
    let mut at = 0;
    let lines: Vec<&str> = text
        .split('\n')
        .inspect(|l| {
            starts.push(at);
            at += l.len() + 1;
        })
        .collect();
    let roles = fence_roles(&lines);
    let tables = table_lines(&lines, &roles);
    let mut out = Vec::with_capacity(lines.len());
    // The indents of the list being read, which is over at the first line that is not an item.
    let mut indents: Vec<usize> = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let whole = starts[i]..starts[i] + line.len();
        let (kind, content) = match (&roles[i], &tables[i]) {
            (Role::Open | Role::Close, _) => (Kind::Fence, whole.clone()),
            (Role::Body, _) => (Kind::Code, whole.clone()),
            (Role::None, Some(table)) => (Kind::Table(table.clone()), whole.clone()),
            (Role::None, None) => classify(line, starts[i], &mut indents),
        };
        if !matches!(kind, Kind::Item { .. }) {
            indents.clear();
        }
        out.push(BlockLine { kind, content });
    }
    out
}

/// The kind and content of a line that is not in a fenced block; `indents` is the list being read.
fn classify(line: &str, start: usize, indents: &mut Vec<usize>) -> (Kind, Range<usize>) {
    let whole = start..start + line.len();
    if let Some(rest) = line.strip_prefix('>') {
        let skip = rest.len() - rest.trim_start_matches([' ', '\t']).len();
        return (Kind::Quote, start + 1 + skip..whole.end);
    }
    if is_rule(line) {
        return (Kind::Rule, whole);
    }
    if let Some(offset) = heading_of(line) {
        return (Kind::Heading, start + offset..whole.end);
    }
    let (columns, at) = indent_of(line);
    // An indented line is an item only below another item.
    if (columns == 0 || !indents.is_empty())
        && let Some((marker, offset)) = item_of(&line[at..])
    {
        while indents.last().is_some_and(|&top| top > columns) {
            indents.pop();
        }
        if indents.last() != Some(&columns) {
            indents.push(columns);
        }
        let depth = indents.len() - 1;
        return (Kind::Item { marker, depth }, start + at + offset..whole.end);
    }
    (Kind::Paragraph, whole)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The kinds of the lines of `text`.
    fn kinds(text: &str) -> Vec<Kind> {
        parse(text).into_iter().map(|b| b.kind).collect()
    }

    fn bullet(depth: usize) -> Kind {
        Kind::Item {
            marker: Marker::Bullet,
            depth,
        }
    }

    fn ordered(n: &str, depth: usize) -> Kind {
        Kind::Item {
            marker: Marker::Ordered(n.to_string()),
            depth,
        }
    }

    /// The content text of each line.
    fn contents(text: &str) -> Vec<&str> {
        parse(text)
            .iter()
            .map(|b| &text[b.content.clone()])
            .collect()
    }

    fn roles(lines: &[&str]) -> Vec<Role> {
        fence_roles(lines)
    }

    // Fences.

    #[test]
    fn a_closed_fence_with_a_body_is_a_block() {
        assert_eq!(
            roles(&["```", "let *p = x_y_;", "```"]),
            vec![Role::Open, Role::Body, Role::Close]
        );
        assert_eq!(
            roles(&["a", "```rust", "x", "y", "```", "b"]),
            vec![
                Role::None,
                Role::Open,
                Role::Body,
                Role::Body,
                Role::Close,
                Role::None
            ]
        );
    }

    #[test]
    fn a_language_may_hold_letters_digits_space_and_a_few_signs() {
        assert_eq!(roles(&["```c++", "x", "```"])[0], Role::None);
        for lang in ["rust", "objective-c", "my_lang.v2", "type script"] {
            let open = format!("```{lang}");
            assert_eq!(roles(&[&open, "x", "```"])[0], Role::Open, "{lang}");
        }
    }

    #[test]
    fn a_fence_never_closed_is_not_a_fence() {
        assert_eq!(roles(&["```", "*a*"]), vec![Role::None, Role::None]);
        assert_eq!(roles(&["```", "x", "``"]), vec![Role::None; 3]);
    }

    #[test]
    fn a_block_needs_a_body() {
        assert_eq!(roles(&["```", "```"]), vec![Role::None, Role::None]);
        // The second fence line may then open a block of its own: a body line of a block of
        // three backticks cannot hold three, so the first cannot close on the last.
        assert_eq!(
            roles(&["```", "```", "x", "```"]),
            vec![Role::None, Role::Open, Role::Body, Role::Close]
        );
    }

    #[test]
    fn three_backticks_around_text_on_one_line_is_not_a_fence() {
        assert_eq!(roles(&["```x```", "y", "```"]), vec![Role::None; 3]);
        assert_eq!(roles(&["```x!", "y", "```"])[0], Role::None);
    }

    #[test]
    fn a_longer_fence_closes_only_on_the_same_number() {
        assert_eq!(
            roles(&["````", "```", "x", "````"]),
            vec![Role::Open, Role::Body, Role::Body, Role::Close]
        );
        // A line of three does not close four, so the block never closes.
        assert_eq!(roles(&["````", "x", "```"]), vec![Role::None; 3]);
    }

    #[test]
    fn a_fence_must_start_the_line() {
        assert_eq!(roles(&[" ```", "x", "```"]), vec![Role::None; 3]);
        assert_eq!(roles(&["```", "x", " ```"]), vec![Role::None; 3]);
        assert_eq!(roles(&["```", "x", "``` "])[2], Role::Close);
    }

    // Lines.

    #[test]
    fn plain_lines_are_paragraphs_and_so_are_blank_ones() {
        assert_eq!(kinds("one\n\ntwo"), vec![Kind::Paragraph; 3]);
        assert_eq!(kinds(""), vec![Kind::Paragraph]);
        assert_eq!(contents("one\n\ntwo"), vec!["one", "", "two"]);
    }

    #[test]
    fn syntax_not_at_the_line_start_is_text() {
        for text in ["see - this", "a > b", " > quoted", "x # y", "x --- y"] {
            assert_eq!(kinds(text), vec![Kind::Paragraph], "{text}");
        }
    }

    #[test]
    fn quotes_drop_the_marker_and_the_blanks_after_it() {
        assert_eq!(
            kinds("> first\n>second\n>\n>  \tthird"),
            vec![Kind::Quote; 4]
        );
        assert_eq!(
            contents("> first\n>second\n>\n>  \tthird"),
            vec!["first", "second", "", "third"]
        );
        // They do not nest: the second marker is text.
        assert_eq!(contents("> > deep"), vec!["> deep"]);
    }

    #[test]
    fn bullets_need_a_space_and_text() {
        assert_eq!(kinds("- one\n* two\n-\t three"), vec![bullet(0); 3]);
        assert_eq!(contents("- one\n* two"), vec!["one", "two"]);
        for text in ["-", "- ", "-x", "*", "*x", "* "] {
            assert_eq!(kinds(text), vec![Kind::Paragraph], "{text:?}");
        }
    }

    #[test]
    fn a_star_item_cannot_hold_a_bare_star() {
        // The web client reads `* a * b` as a paragraph (with ` a ` in bold), not a list.
        assert_eq!(kinds("* a * b"), vec![Kind::Paragraph]);
        assert_eq!(kinds("* lone *"), vec![Kind::Paragraph]);
        // Stars that are part of a bold pair, a code span or an escape are fine.
        assert_eq!(kinds("* a *b* c"), vec![bullet(0)]);
        assert_eq!(kinds("* `a*b`"), vec![bullet(0)]);
        assert_eq!(kinds("* a \\* b"), vec![bullet(0)]);
        assert_eq!(kinds("* a ** b"), vec![Kind::Paragraph]);
        // A `-` item may hold any star.
        assert_eq!(kinds("- a * b"), vec![bullet(0)]);
    }

    #[test]
    fn ordered_items_keep_the_number_as_typed() {
        assert_eq!(
            kinds("3. third\n1. first\n10. tenth"),
            vec![ordered("3", 0), ordered("1", 0), ordered("10", 0)]
        );
        assert_eq!(contents("3. third"), vec!["third"]);
        for text in ["1.5 is", "1. ", "1.", ".1 x", "a. x"] {
            assert_eq!(kinds(text), vec![Kind::Paragraph], "{text:?}");
        }
    }

    #[test]
    fn tasks_are_a_lowercase_x_or_a_space() {
        let task = |done| Kind::Item {
            marker: Marker::Task(done),
            depth: 0,
        };
        assert_eq!(
            kinds("- [ ] write\n- [x] test"),
            vec![task(false), task(true)]
        );
        assert_eq!(contents("- [ ] write\n- [x] test"), vec!["write", "test"]);
        // A capital X is an ordinary item, with the box as text.
        assert_eq!(kinds("- [X] done"), vec![bullet(0)]);
        assert_eq!(contents("- [X] done"), vec!["[X] done"]);
        // No text after the box: an ordinary item whose text is the box.
        assert_eq!(kinds("- [x]"), vec![bullet(0)]);
        assert_eq!(contents("- [x]"), vec!["[x]"]);
    }

    #[test]
    fn headings_are_one_to_four_hashes_a_blank_and_text() {
        assert_eq!(kinds("# a\n## b\n### c\n#### d"), vec![Kind::Heading; 4]);
        assert_eq!(contents("## Plan"), vec!["Plan"]);
        for text in ["##### deep", "#tag", "#", "# ", "##x"] {
            assert_eq!(kinds(text), vec![Kind::Paragraph], "{text:?}");
        }
    }

    #[test]
    fn rules_are_three_or_more_hyphens_alone() {
        for text in ["---", "-----", "  ---  ", "\t---"] {
            assert_eq!(kinds(text), vec![Kind::Rule], "{text:?}");
        }
        for text in ["--", "--- x", "-- -", "***", "___"] {
            assert_ne!(kinds(text), vec![Kind::Rule], "{text:?}");
        }
    }

    #[test]
    fn the_formats_are_tried_in_the_web_clients_order() {
        // A rule before a list item, a heading before a list, a quote before all.
        assert_eq!(kinds("---"), vec![Kind::Rule]);
        assert_eq!(kinds("> - x"), vec![Kind::Quote]);
        assert_eq!(contents("> - x"), vec!["- x"]);
        assert_eq!(kinds("# - x"), vec![Kind::Heading]);
    }

    #[test]
    fn the_lines_of_a_fenced_block_are_code_and_its_fences_are_fences() {
        let text = "a\n```rust\n- not a list\n> not a quote\n```\n- b";
        assert_eq!(
            kinds(text),
            vec![
                Kind::Paragraph,
                Kind::Fence,
                Kind::Code,
                Kind::Code,
                Kind::Fence,
                bullet(0)
            ]
        );
        assert_eq!(contents(text)[2], "- not a list");
    }

    #[test]
    fn a_fence_never_closed_leaves_the_lines_to_their_own_formats() {
        assert_eq!(
            kinds("```\n- x\n> y"),
            vec![Kind::Paragraph, bullet(0), Kind::Quote]
        );
    }

    // Lists.

    #[test]
    fn a_blank_line_ends_a_list() {
        assert_eq!(
            kinds("- a\n- b\n\n- c"),
            vec![bullet(0), bullet(0), Kind::Paragraph, bullet(0)]
        );
        assert_eq!(
            kinds("- a\nplain\n  - b"),
            vec![bullet(0), Kind::Paragraph, Kind::Paragraph]
        );
    }

    #[test]
    fn indented_items_nest_by_the_indents_above_them() {
        assert_eq!(
            kinds("- a\n  - b\n    - c\n  - d\n- e"),
            vec![bullet(0), bullet(1), bullet(2), bullet(1), bullet(0)]
        );
        assert_eq!(contents("- a\n  - b\n    - c"), vec!["a", "b", "c"]);
    }

    #[test]
    fn a_nested_item_may_be_of_another_kind() {
        assert_eq!(
            kinds("- a\n  1. b\n    - [ ] c"),
            vec![
                bullet(0),
                ordered("1", 1),
                Kind::Item {
                    marker: Marker::Task(false),
                    depth: 2
                }
            ]
        );
    }

    #[test]
    fn an_indent_between_two_levels_is_a_level_of_its_own() {
        assert_eq!(
            kinds("- a\n    - b\n  - c"),
            vec![bullet(0), bullet(1), bullet(1)]
        );
    }

    #[test]
    fn an_indented_line_is_an_item_only_below_an_item() {
        assert_eq!(kinds("  - x"), vec![Kind::Paragraph]);
        assert_eq!(kinds("para\n  - x"), vec![Kind::Paragraph; 2]);
        assert_eq!(kinds("- a\n  text"), vec![bullet(0), Kind::Paragraph]);
    }

    #[test]
    fn tabs_count_as_four_columns() {
        assert_eq!(
            kinds("- a\n\t- b\n    - c"),
            vec![bullet(0), bullet(1), bullet(1)]
        );
    }

    #[test]
    fn contents_are_byte_ranges_of_the_text() {
        let text = "é\n> é\n- é";
        let parsed = parse(text);
        assert_eq!(&text[parsed[1].content.clone()], "é");
        assert_eq!(&text[parsed[2].content.clone()], "é");
        assert_eq!(parsed[2].content.end, text.len());
    }

    // Tables.

    fn cells_of(line: &str) -> Option<Vec<String>> {
        cells(line)
    }

    #[test]
    fn a_closed_row_is_split_at_unescaped_pipes_and_trimmed() {
        let want = |v: &[&str]| Some(v.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(cells_of("| a | b |"), want(&["a", "b"]));
        assert_eq!(cells_of("|a|b|"), want(&["a", "b"]));
        assert_eq!(cells_of("|  spaced  out  |"), want(&["spaced  out"]));
        assert_eq!(cells_of("| a |  |"), want(&["a", ""]));
        assert_eq!(cells_of("||"), want(&[""]));
        assert_eq!(cells_of("| a | b |   "), want(&["a", "b"]));
        // An escaped pipe is part of the cell.
        assert_eq!(
            cells_of(r"| pipe \| inside | x |"),
            want(&["pipe | inside", "x"])
        );
        // Other backslashes are left for the inline pass.
        assert_eq!(cells_of(r"| \*a\* |"), want(&[r"\*a\*"]));
    }

    #[test]
    fn a_row_that_is_not_closed_is_not_a_row() {
        for line in [
            "|", "| a", "| a | b", "a | b |", " | a |", "", "text", r"| a \|",
        ] {
            assert_eq!(cells_of(line), None, "{line:?}");
        }
    }

    #[test]
    fn a_delimiter_row_is_dashes_with_optional_colons() {
        use Align::*;
        assert_eq!(delimiter_aligns("|---|---|"), Some(vec![Left, Left]));
        assert_eq!(
            delimiter_aligns("|:-----|:---:|------:|"),
            Some(vec![Left, Center, Right])
        );
        assert_eq!(
            delimiter_aligns("| :-- | :-: | --: |"),
            Some(vec![Left, Center, Right])
        );
        assert_eq!(delimiter_aligns("|-|"), Some(vec![Left]));
        for line in [
            "|--x--|",
            "| |",
            "|::|",
            "|:|",
            "|---",
            "--|--|--",
            "| a | b |",
            "||",
        ] {
            assert_eq!(delimiter_aligns(line), None, "{line:?}");
        }
    }

    fn table(text: &str) -> Vec<Option<TableLine>> {
        parse(text)
            .into_iter()
            .map(|b| match b.kind {
                Kind::Table(t) => Some(t),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_header_a_delimiter_row_and_rows_are_a_table() {
        use Align::*;
        assert_eq!(
            table("| a | b |\n|:-:|--:|\n| 1 | 2 |\n| 3 | 4 |"),
            vec![
                Some(TableLine::Header),
                Some(TableLine::Delimiter(vec![Center, Right])),
                Some(TableLine::Row),
                Some(TableLine::Row)
            ]
        );
        // A table may have no rows.
        assert_eq!(table("| a |\n|---|").len(), 2);
        assert!(table("| a |\n|---|").iter().all(Option::is_some));
    }

    #[test]
    fn what_is_not_a_table_stays_a_paragraph() {
        // No delimiter row.
        assert_eq!(table("| no | delimiter |\n| a | b |"), vec![None, None]);
        // No leading pipe.
        assert_eq!(
            table("a | b |\n--|--|--\nx | y | z"),
            vec![None, None, None]
        );
        // A delimiter row alone, or a header that is not closed.
        assert_eq!(table("|---|"), vec![None]);
        assert_eq!(table("| a\n|---|"), vec![None, None]);
        assert_eq!(
            kinds("| no | delimiter |\n| a | b |"),
            vec![Kind::Paragraph; 2]
        );
    }

    #[test]
    fn a_table_ends_at_the_first_line_that_is_not_a_closed_row() {
        let t = table("| a |\n|---|\n| 1 |\n\n| x |");
        assert_eq!(
            t,
            vec![
                Some(TableLine::Header),
                Some(TableLine::Delimiter(vec![Align::Left])),
                Some(TableLine::Row),
                None,
                None
            ]
        );
        // A row that is not closed ends it too.
        assert_eq!(table("| a |\n|---|\n| 1 |\n| 2")[3], None);
    }

    #[test]
    fn a_table_is_never_inside_a_fenced_block_and_other_blocks_are_unchanged() {
        let t = table("```\n| a |\n|---|\n| 1 |\n```");
        assert!(t.iter().all(Option::is_none), "{t:?}");
        let text = "- item\n| a |\n|---|\n> quote\n# head";
        assert_eq!(
            kinds(text),
            vec![
                bullet(0),
                Kind::Table(TableLine::Header),
                Kind::Table(TableLine::Delimiter(vec![Align::Left])),
                Kind::Quote,
                Kind::Heading
            ]
        );
        // A table ends a list, and its lines are whole-line contents.
        assert_eq!(contents("| a |\n|---|"), vec!["| a |", "|---|"]);
    }
}
