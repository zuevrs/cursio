//! Text that is not ASCII, put through what shows the first lines of a report (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is cut between letters and is what the helper says it is.

use super::*;
use crate::testkit::hostile;

#[test]
fn the_first_lines_of_a_report_are_joined_whatever_they_are_written_in() {
    hostile::each_cut(0, |text, _| {
        for count in 0..4 {
            let out = first_lines(&format!("{text}\n{text}\n\n{text}\n{text}"), count);
            assert!(out.split(" / ").count() <= count.max(1), "{out:?}");
        }
    });
}
