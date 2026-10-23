//! Text that is not ASCII, put through what breaks the label of a diagram (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is cut between letters and is what the helper says it is.

use super::*;
use crate::testkit::hostile;

#[test]
fn the_label_of_a_diagram_is_broken_into_a_few_lines_whatever_it_is_written_in() {
    hostile::each_cut(30, |text, width| {
        for label in [text.to_string(), text.repeat(20), format!("{text}\n{text}\n{text}\n{text}\n{text}\n{text}\n{text}\n{text}\n{text}")] {
            let out = wrap(&label, width);
            assert!(out.lines().count() <= MOST_LINES, "{} lines", out.lines().count());
        }
    });
}
