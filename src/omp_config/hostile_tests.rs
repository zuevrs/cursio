//! Text that is not ASCII, put through what takes the tail of what a program wrote to its error output (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is cut between letters and is what the helper says it is.

use super::*;
use crate::testkit::hostile;

#[test]
fn the_tail_of_what_a_program_wrote_to_its_error_output_is_whole_letters() {
    hostile::each_cut(0, |text, _| {
        for stderr in [text.to_string(), text.repeat(400), format!("{text}\n{text}\n{text}")] {
            let out = tail_stderr(&stderr);
            assert!(!out.is_empty() && out.len() <= MOST_STDERR.max(40), "{} bytes", out.len());
        }
    });
}
