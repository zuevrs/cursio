//! What an agent shows in a page of its own (a field, a table, a block of markdown) is cut for the window by bytes, in whatever script it is written:
//! no panic, and what comes out is what the reader says it is.

use super::*;
use crate::testkit::hostile;

#[test]
fn a_text_that_is_clipped_for_the_page_of_a_program_is_whole_letters_in_so_many_bytes() {
    hostile::each_cut(60, |text, most| {
        let head = clip(text, most);
        assert!(head.len() <= most && text.starts_with(head), "{head:?}");
        assert_eq!(head.len() == text.len(), text.len() <= most);
        let doc = format!("{text}\n{text}\n```\n{text}\n```\n{text}");
        let head = clip_lines(&doc, most);
        assert!(head.len() <= most && doc.starts_with(head), "{head:?}");
    });
}

#[test]
fn the_lines_of_a_field_are_so_many_and_each_is_whole_letters_in_so_many_bytes() {
    hostile::each_cut(0, |text, _| {
        for said in [text.to_string(), format!("{text}\n{text}\n{text}"), format!("{}\n", text.repeat(300)), "\n".repeat(5)] {
            for most in [0, 1, 2, 5] {
                let (out, _left) = cut(&said, most);
                assert!(out.lines().count() <= most, "{out:?}");
                assert!(out.lines().all(|line| line.len() <= MOST_LINE + '\u{2026}'.len_utf8()));
            }
        }
    });
}
