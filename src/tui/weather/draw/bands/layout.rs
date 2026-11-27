//! The rows of a band for the height of the pane: the rows that show, and the split of the
//! chart rows between the curve and the bars.

use tuilibr::cells;

use super::SMALLEST_ROWS;

/// The chart rows of the smallest band: 2 curve rows and one bar row.
const SMALLEST_CHART_ROWS: usize = 3;

/// The chart rows from which a divider row sits above and under the icons and the wind, and a
/// rule above the hour axis.
const SPACER_FROM_ROWS: usize = 10;

/// The rows of a band for the height of the pane.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Rows {
    /// The second heading row: the wind and the snow of each day.
    pub(super) second_heading: bool,
    /// The rule under the headings.
    pub(super) rule: bool,
    /// The rows of the curve, the bars, the two dividers around the icons and the wind, and the
    /// rule above the hour axis.
    pub(super) chart: usize,
    pub(super) wind: bool,
}

impl Rows {
    /// The smallest band has 6 rows. The rows above it go, in turn, to 3 chart rows, the wind,
    /// the second heading and the rule. The chart takes all other rows, so the band fills the
    /// pane. The curve takes about 60 % of the chart rows and the bars the rest, the curve first.
    /// From 10 chart rows, a divider row sits above and under the icons and the wind, and a rule
    /// sits above the hour axis.
    pub(super) fn fit(height: u16) -> Self {
        let mut extra = usize::from(height.saturating_sub(SMALLEST_ROWS));
        let mut take = |wanted: usize| {
            let taken = wanted.min(extra);
            extra -= taken;
            taken
        };
        let chart = SMALLEST_CHART_ROWS + take(3);
        let wind = take(1) == 1;
        let second_heading = take(1) == 1;
        let rule = take(1) == 1;
        Self {
            second_heading,
            rule,
            chart: chart + take(usize::MAX),
            wind,
        }
    }

    /// The divider rows above and under the icons and the wind, and the rule above the hour axis.
    pub(super) const fn spacer(self) -> bool {
        self.chart >= SPACER_FROM_ROWS
    }

    /// The chart rows of the two dividers and the rule above the hour axis.
    fn dividers(self) -> usize {
        3 * usize::from(self.spacer())
    }

    /// The curve rows: the larger part of the golden ratio. A chart without dividers rounds up,
    /// so the curve keeps its rows first.
    pub(super) fn curve(self) -> usize {
        let part = (self.chart - self.dividers()) as f64 / std::f64::consts::GOLDEN_RATIO;
        let rows = if self.spacer() {
            part.round()
        } else {
            part.ceil()
        };
        cells::trunc_to_usize(rows)
    }

    /// The bar rows: the chart rows that the curve and the dividers leave.
    pub(super) fn bars(self) -> usize {
        self.chart - self.dividers() - self.curve()
    }
}
