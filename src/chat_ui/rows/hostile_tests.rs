//! A tool prints a file with the number of each line in front of it (`  12<tab>` or `12<arrow>`, as `cat -n` does), and what follows is
//! whatever the file says. The number is cut off at the edge of a letter, and the colours begin after it.

use super::*;
use crate::testkit::hostile;

#[test]
fn the_number_that_a_tool_put_before_a_line_is_cut_off_at_the_edge_of_a_letter() {
    for (name, text) in hostile::texts() {
        for lead in ["", "  12\t", "12\u{2192}", "     7\u{2192}", "0\t", "\u{2192}", "\t", "12", "1 2\t", "\u{661}\t", "  \u{2192}", "99999999999999999999\t"] {
            let line = format!("{lead}{text}");
            let skip = number_width(&line);
            assert!(skip <= line.len() && line.is_char_boundary(skip), "`{name}` after {lead:?}: {skip}");
            if skip > 0 {
                let number = line[..skip].trim_start_matches(' ').trim_end_matches(['\t', '\u{2192}']);
                assert!(!number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit()), "`{name}` after {lead:?}: {number:?} is not a number");
            }
        }
    }
}

#[test]
fn a_number_and_its_sign_are_what_is_cut_off_and_nothing_of_the_text() {
    assert_eq!(number_width("  12\tfn main() {}"), 5);
    assert_eq!(number_width("12\u{2192}\u{43f}\u{440}\u{438}\u{432}\u{435}\u{442}"), 2 + '\u{2192}'.len_utf8());
    assert_eq!(number_width("12 \u{43f}\u{440}\u{438}\u{432}\u{435}\u{442}"), 0);
    assert_eq!(number_width("\u{661}\u{662}\t"), 0);
    assert_eq!(number_width(""), 0);
}
