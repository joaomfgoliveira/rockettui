//! The column model of a table in a message: how wide each column is, how a cell is padded and the
//! lines of the box around them.
//!
//! A table is drawn in a box: a border, a blank, the cell, a blank and a border for every column, and
//! one more border at the end, so the box takes `3n + 1` columns beside the cells. A column is as
//! wide as its widest cell, so a table that fits is drawn at its natural width. One that does not fit
//! shrinks its widest column by one at a time until it does, down to a floor for each column (the
//! lesser of its natural width and `FLOOR`), and the text of a cell then wraps inside its column. At
//! the smallest panes the floors may still not fit, and a row is cut at the pane's edge.
//!
//! Pure: no IO and no styles; `ui::wrap` draws the cells.

use crate::ui::blocks::Align;

/// The narrowest a column is made when the table does not fit: or its natural width, if smaller.
pub const FLOOR: usize = 3;

/// The columns the box takes beside the cells of `columns` columns: a border and a blank on each
/// side of a cell, and the last border.
pub fn overhead(columns: usize) -> usize {
    if columns == 0 { 0 } else { 3 * columns + 1 }
}

/// The width of each column for cells whose widest text is `natural` columns, in `available` columns
/// with the box around them. A column is at least one column wide.
pub fn column_widths(natural: &[usize], available: usize) -> Vec<usize> {
    let mut widths: Vec<usize> = natural.iter().map(|&n| n.max(1)).collect();
    let floors: Vec<usize> = widths.iter().map(|&n| n.min(FLOOR)).collect();
    let room = available.saturating_sub(overhead(widths.len()));
    while widths.iter().sum::<usize>() > room {
        let widest = (0..widths.len())
            .filter(|&i| widths[i] > floors[i])
            .max_by_key(|&i| widths[i]);
        match widest {
            Some(i) => widths[i] -= 1,
            None => break,
        }
    }
    widths
}

/// The blanks to put before and after a text of `text` columns in a column of `column` columns, for
/// the alignment: all after it for left, all before it for right, and for centre the extra blank on
/// the right.
pub fn padding(text: usize, column: usize, align: Align) -> (usize, usize) {
    let spare = column.saturating_sub(text);
    match align {
        Align::Left => (0, spare),
        Align::Right => (spare, 0),
        Align::Center => (spare / 2, spare - spare / 2),
    }
}

/// The width of a table drawn in columns of `widths`, box included.
pub fn table_width(widths: &[usize]) -> usize {
    widths.iter().sum::<usize>() + overhead(widths.len())
}

/// Which of the horizontal lines of the box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line {
    /// `┌───┬───┐`.
    Top,
    /// `├───┼───┤`, under the header.
    Middle,
    /// `└───┴───┘`.
    Bottom,
}

/// A horizontal line of the box over columns of `widths`.
pub fn border(widths: &[usize], line: Line) -> String {
    let (left, join, right) = match line {
        Line::Top => ('\u{250c}', '\u{252c}', '\u{2510}'),
        Line::Middle => ('\u{251c}', '\u{253c}', '\u{2524}'),
        Line::Bottom => ('\u{2514}', '\u{2534}', '\u{2518}'),
    };
    let mut out = String::new();
    out.push(left);
    for (i, &w) in widths.iter().enumerate() {
        if i > 0 {
            out.push(join);
        }
        out.extend(std::iter::repeat_n('\u{2500}', w + 2));
    }
    out.push(right);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_box_takes_three_columns_a_column_and_one_more() {
        assert_eq!(overhead(0), 0);
        assert_eq!(overhead(1), 4);
        assert_eq!(overhead(3), 10);
        assert_eq!(table_width(&[5, 3, 6]), 14 + 10);
        assert_eq!(table_width(&[]), 0);
    }

    #[test]
    fn a_table_that_fits_is_drawn_at_its_natural_width() {
        assert_eq!(column_widths(&[5, 3, 6], 80), vec![5, 3, 6]);
        // Exactly full: the cells and the box.
        assert_eq!(column_widths(&[5, 3, 6], 24), vec![5, 3, 6]);
    }

    #[test]
    fn a_column_is_at_least_one_wide() {
        assert_eq!(column_widths(&[0, 4], 80), vec![1, 4]);
        assert_eq!(column_widths(&[], 80), Vec::<usize>::new());
    }

    #[test]
    fn the_widest_column_gives_up_width_first() {
        // 10 + 30 + the box of two columns (7) is 47: it does not fit 30, so the 30 column shrinks.
        assert_eq!(column_widths(&[10, 30], 30), vec![10, 13]);
        // Two long columns are narrowed together.
        let w = column_widths(&[40, 40, 5], 60);
        assert_eq!(w[2], 5);
        assert!(w[0].abs_diff(w[1]) <= 1, "{w:?}");
        assert!(table_width(&w) <= 60, "{w:?}");
    }

    #[test]
    fn a_short_column_stays_short_and_every_table_that_can_fit_does() {
        for available in 30..=100 {
            let w = column_widths(&[6, 50, 4, 30], available);
            assert!(table_width(&w) <= available, "{available}: {w:?}");
        }
        let w = column_widths(&[6, 50, 4, 30], 50);
        assert_eq!(w[0], 6);
        assert_eq!(w[2], 4);
    }

    #[test]
    fn a_column_is_never_made_narrower_than_the_floor_or_its_natural_width() {
        // Far too narrow: every column sits at its floor and the table is wider than the room.
        let w = column_widths(&[20, 20, 20], 5);
        assert_eq!(w, vec![FLOOR; 3]);
        assert!(table_width(&w) > 5);
        // A column narrower than the floor keeps its natural width.
        assert_eq!(column_widths(&[1, 2, 30], 12), vec![1, 2, 3]);
    }

    #[test]
    fn wide_characters_are_columns_like_any_other() {
        // The caller passes display widths: three CJK characters are six columns.
        assert_eq!(column_widths(&[6, 2], 20), vec![6, 2]);
    }

    #[test]
    fn alignment_pads_the_spare_room() {
        assert_eq!(padding(3, 8, Align::Left), (0, 5));
        assert_eq!(padding(3, 8, Align::Right), (5, 0));
        assert_eq!(padding(3, 8, Align::Center), (2, 3));
        assert_eq!(padding(3, 3, Align::Center), (0, 0));
        // A text wider than its column has no spare room.
        assert_eq!(padding(9, 3, Align::Right), (0, 0));
    }

    #[test]
    fn the_three_lines_of_the_box_are_as_wide_as_the_table() {
        let w = [5, 3, 6];
        assert_eq!(
            border(&w, Line::Top),
            "\u{250c}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{252c}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{252c}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2510}"
        );
        for line in [Line::Top, Line::Middle, Line::Bottom] {
            assert_eq!(
                border(&w, line).chars().count(),
                table_width(&w),
                "{line:?}"
            );
        }
        assert!(border(&w, Line::Middle).starts_with('\u{251c}'));
        assert!(border(&w, Line::Middle).contains('\u{253c}'));
        assert!(border(&w, Line::Bottom).ends_with('\u{2518}'));
        // One column has no joins.
        assert_eq!(
            border(&[2], Line::Top),
            "\u{250c}\u{2500}\u{2500}\u{2500}\u{2500}\u{2510}"
        );
    }
}
