//! Text that is not ASCII, put through what says what went wrong in a sentence (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is cut between letters and is what the helper says it is.

use super::*;
use crate::testkit::hostile;

#[test]
fn the_first_sentence_of_what_a_program_said_is_one_line_cut_between_letters() {
    hostile::each_cut(0, |text, _| {
        for said in [text.to_string(), format!("Error: {text}. More."), format!("{{\"error\":{{\"message\":\"{}\"}}}}", text.replace(['"', '\\'], "")), text.repeat(30)] {
            let out = first_sentence(&said);
            assert!(!out.is_empty() && !out.contains('\n'), "{out:?}");
        }
    });
}

#[test]
fn a_sentence_cut_at_a_word_is_in_so_many_letters() {
    hostile::each_cut(12, |text, most| {
        let out = cut_at_word(text, most);
        assert!(out.chars().count() <= most.max(1), "{} letters in {out:?} for {most}", out.chars().count());
        hostile::assert_cut_whole(text, most, &out);
    });
}

#[test]
fn a_line_a_program_printed_is_cut_between_clusters_to_so_many() {
    hostile::each_cut(0, |text, _| {
        let said = format!("x{}", hostile::long_of(&text.replace(['\n', '\r'], " "), DETAIL_LINE));
        let notes = vec![Item::Note { text: "no session: x".to_string(), bad: true }, Item::Note { text: said.clone(), bad: false }];
        let (_, details) = failure_of(&ChatLog { items: notes, ..ChatLog::default() });
        for line in details.iter().chain(detail_lines(&said, &[]).iter()) {
            hostile::assert_cut_whole(&said, DETAIL_LINE, line);
        }
    });
}
