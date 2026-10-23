//! Text that is not ASCII, put through what takes the tail of an output (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is cut between letters and is what the helper says it is.

use super::*;
use crate::testkit::hostile;

#[test]
fn the_tail_of_an_output_is_whole_lines_and_whole_letters_in_so_many_bytes() {
    hostile::each_cut(40, |text, bytes| {
        for output in [text.to_string(), format!("{text}\n{text}\n{text}\n"), format!("{text}\r\n{text}\r\n")] {
            for lines in [0, 1, 2, 50] {
                let out = tail_lines_and_bytes(&output, lines, bytes);
                assert!(out.len() <= bytes.max(output.len()) && (lines == 0 || bytes == 0 || out.len() <= bytes), "{} bytes of {bytes}", out.len());
                assert!(hostile::bare(&output).ends_with(&hostile::bare(&out)), "{out:?} is not the end of the output");
                assert!(tail_lines(&output, lines).lines().count() <= lines);
            }
        }
    });
}
