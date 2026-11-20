//! The horizontal bars as strings, pure and without ratatui. A bar has a resolution of one eighth
//! of a cell, so two close values still give bars of a different length.

/// The partial blocks from one eighth to seven eighths of a cell.
const EIGHTHS: [char; 7] = ['▏', '▎', '▍', '▌', '▋', '▊', '▉'];
/// The full block.
const FULL: char = '█';

/// Gives one bar per value. The longest bar fills `width` cells, the others take their part in
/// proportion. A value of 0 gives an empty bar, and a value above 0 gives at least `▏`, so a
/// small category stays visible.
pub(crate) fn bars(values: &[u32], width: usize) -> Vec<String> {
    let longest = values.iter().copied().max().unwrap_or(0);
    values
        .iter()
        .map(|&value| bar(eighths(value, longest, width)))
        .collect()
}

/// The length of one bar in eighths of a cell, rounded to the nearest eighth.
fn eighths(value: u32, longest: u32, width: usize) -> u64 {
    if value == 0 || longest == 0 || width == 0 {
        return 0;
    }
    let full = u64::try_from(width).unwrap_or(u64::MAX).saturating_mul(8);
    let scaled = full.saturating_mul(u64::from(value));
    let longest = u64::from(longest);
    (scaled.saturating_add(longest / 2) / longest).max(1)
}

/// The full blocks and the partial block of a bar of `eighths` eighths.
fn bar(eighths: u64) -> String {
    let full = usize::try_from(eighths / 8).unwrap_or(usize::MAX);
    let mut text: String = std::iter::repeat_n(FULL, full).collect();
    let rest = usize::try_from(eighths % 8).unwrap_or(0);
    if let Some(&partial) = rest.checked_sub(1).and_then(|index| EIGHTHS.get(index)) {
        text.push(partial);
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cells(text: &str) -> usize {
        text.chars().count()
    }

    #[test]
    fn the_longest_bar_fills_the_width() {
        let bars = bars(&[2779, 2085, 985], 20);
        assert_eq!(bars[0], "█".repeat(20));
        assert_eq!(cells(&bars[0]), 20);
    }

    #[test]
    fn the_other_bars_take_their_part_in_proportion() {
        let bars = bars(&[400, 200, 100, 300], 8);
        assert_eq!(bars, ["████████", "████", "██", "██████"]);
    }

    #[test]
    fn a_part_of_a_cell_takes_an_eighth_block() {
        // 16 cells are 128 eighths, so a value of 160 gives 128 eighths and a value of 10 gives 8.
        let bars = bars(&[160, 10, 15, 1, 5, 3], 16);
        assert_eq!(bars[1], "█");
        assert_eq!(bars[2], "█▌");
        assert_eq!(bars[3], "▏", "0.8 eighths rounds to 1 eighth");
        assert_eq!(bars[4], "▌");
        assert_eq!(bars[5], "▎", "2.4 eighths rounds to 2 eighths");
    }

    #[test]
    fn a_value_of_zero_gives_an_empty_bar() {
        assert_eq!(bars(&[500, 0], 10), ["█".repeat(10), String::new()]);
        assert_eq!(bars(&[0, 0], 10), ["", ""]);
    }

    #[test]
    fn a_tiny_value_gives_at_least_the_thinnest_block() {
        let bars = bars(&[100_000, 1], 10);
        assert_eq!(bars[1], "▏");
    }

    #[test]
    fn no_values_or_no_width_give_no_bars() {
        assert!(bars(&[], 10).is_empty());
        assert_eq!(bars(&[5, 3], 0), ["", ""]);
    }

    #[test]
    fn huge_values_do_not_overflow() {
        let bars = bars(&[u32::MAX, u32::MAX / 2], 40);
        assert_eq!(cells(&bars[0]), 40);
        assert_eq!(cells(&bars[1]), 20);
    }
}
