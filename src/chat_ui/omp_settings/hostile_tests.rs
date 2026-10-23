//! Text that is not ASCII, put through what shows what failed in the settings of omp (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is cut between letters and is what the helper says it is.

use super::*;
use crate::testkit::hostile;

#[test]
fn the_first_line_of_what_failed_is_a_line_of_it_whatever_it_is_written_in() {
    hostile::each_cut(0, |text, _| {
        for said in [text.to_string(), format!("Error: {text}"), format!("error:{text}"), format!("ERROR\u{44f}{text}"), format!("\u{44f}rror: {text}")] {
            let out = first_line(&said);
            assert!(said.contains(&out), "{out:?}");
        }
    });
}
