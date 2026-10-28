//! Text that is not ASCII, put through what cuts and words the question card of the Thread (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is cut between letters and is what the helper says it is.

use super::*;
use crate::testkit::hostile;

use crate::chat::{Answer, Ask, AskKind};

#[test]
fn a_line_of_a_question_is_cut_between_clusters_to_so_many() {
    hostile::each_cut(12, |text, most| {
        // What a line of the card is cut from is the text without what turns a line round (`plain`, s6): the start it owes is that text's.
        hostile::assert_cut_whole(plain(text).trim(), most, &cut_to(text, most));
        let line = first_line(text);
        assert!(line == line.trim() && (line.is_empty() || text.contains(line)), "{line:?}");
    });
}

#[test]
fn the_answer_to_a_question_is_worded_whatever_its_label_is_written_in() {
    hostile::each_cut(0, |label, _| {
        for what in [AskKind::Permission, AskKind::Question, AskKind::Plan] {
            let ask = Ask { id: 1, what, title: label.to_string(), details: Vec::new(), offers: vec![label.to_string(), "Reject".to_string()], shape: Default::default(), answer: None };
            assert_eq!(answer_words(&ask, &Answer { label: None, ok: false }), "Not answered");
            for ok in [true, false] {
                let said = answer_words(&ask, &Answer { label: Some(label.to_string()), ok });
                if what != AskKind::Permission {
                    // fix107 s5: a label is the agent's text, so what it chose is said without the characters that turn a line round (this pin said "as it
                    // was", the nine included, and is mended to the new fact); a label that has none of them is still said to the byte as it was.
                    assert_eq!(said, plain(label), "a choice that is not a permission is said as it was, without what turns a line round");
                }
            }
        }
    });
}
