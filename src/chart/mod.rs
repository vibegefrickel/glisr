//! The charts of a list: one horizontal bar per category, and the pie of the details view. The
//! module gives the bars as text and the pie as Braille cells, so the draw only adds the names,
//! the weights and the styles.

mod bars;
mod pie;

pub(crate) use bars::bars;
pub(crate) use pie::pie;
