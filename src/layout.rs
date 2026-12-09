//! Word layout for rendering: margins and greedy wrapping.

/// Left and right margin for the words and the timer.
pub const MARGIN_X: u16 = 4;

/// Greedy word wrap over the words' display lengths. Each line is a list of
/// `(word index, starting column)`.
pub fn wrap(lengths: &[usize], width: usize) -> Vec<Vec<(usize, usize)>> {
    let mut lines = Vec::new();
    let mut line: Vec<(usize, usize)> = Vec::new();
    let mut column = 0usize;

    for (index, &len) in lengths.iter().enumerate() {
        let needed = if line.is_empty() { len } else { len + 1 };
        if !line.is_empty() && column + needed > width {
            lines.push(std::mem::take(&mut line));
            column = 0;
        }
        if !line.is_empty() {
            column += 1;
        }
        line.push((index, column));
        column += len;
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrap_breaks_lines_greedily() {
        let lines = wrap(&[5, 4, 5, 5], 12);
        // alpha beta (10 cols) fits, gamma (5) does not.
        assert_eq!(lines[0].len(), 2);
        assert_eq!(lines[1][0].0, 2);
    }

    #[test]
    fn wrap_keeps_oversized_words_alone() {
        let lines = wrap(&[20, 3], 12);
        assert_eq!(lines[0], vec![(0, 0)]);
        assert_eq!(lines[1], vec![(1, 0)]);
    }
}
