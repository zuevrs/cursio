//! Text that is not ASCII, put through what shows the end of a reply in the rail (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is cut between letters and is what the helper says it is.

use super::*;
use crate::testkit::hostile;

#[test]
fn the_snippet_of_a_reply_is_two_lines_at_most_each_between_letters_and_in_so_many() {
    hostile::each_cut(0, |text, _| {
        for reply in [text.to_string(), format!("{text}\n\n{text}\n{text}  \n"), text.repeat(30), format!("{}\n{text}", text.repeat(30))] {
            let lines = last_reply_snippet(&reply);
            assert!(lines.len() <= 2, "{lines:?}");
            for line in &lines {
                assert!(!line.is_empty(), "an empty line");
                assert!(line.chars().count() <= 96, "{} letters", line.chars().count());
                let kept = line.strip_suffix('\u{2026}').unwrap_or(line);
                assert!(reply.lines().any(|whole| whole.trim().starts_with(kept)), "{line:?} is not the start of a line");
            }
        }
    });
}
