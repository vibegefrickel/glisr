//! The chart of a list: one horizontal bar per category. The module gives the bars as text, so
//! the draw only adds the names, the weights and the styles.

mod bars;

pub(crate) use bars::bars;
