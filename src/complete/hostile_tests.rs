//! The line that is typed at a prompt, and what a shell offers for it, are in whatever script the person works in:
//! no panic, and what comes out is what the reader says it is.

use super::*;
use crate::testkit::hostile;

#[test]
fn the_word_that_is_typed_begins_between_letters_whatever_the_line_is_written_in() {
    hostile::each_cut(0, |text, _| {
        for line in [text.to_string(), format!("cd {text}"), format!("echo '{text} {text}"), format!("ls {text}\\ {text}"), format!("{text} ")] {
            let at = word_start(&line);
            assert!(line.is_char_boundary(at), "{line:?} -> {at}");
            let candidate = Candidate::new(&line[at..], text);
            let _ = insertion(&line[..at], &candidate);
            let _ = Choices::new(vec![candidate], &line[at..]);
        }
        let _ = arrange(parse(text));
        let _ = arrange(parse(&format!("{text}\t{text}\n{text}:{text}\n{text} -- {text}")));
    });
}
