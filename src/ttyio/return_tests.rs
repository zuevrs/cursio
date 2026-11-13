//! What Return does at a line with nothing written in it (b1443). Return at a line of nothing, or of nothing but blanks, is no line to send: the
//! keyboard never begins a turn with a prompt of no words. What does is a first prompt that is given blank on the command line, or a message whose
//! words are blank and whose files are gone; neither goes through this editor. This holds the editor to that, so that a prompt of nothing is not
//! put down to a bare Return.

use super::*;

fn type_in(line: &mut Line, text: &str) {
    for ch in text.chars() {
        line.apply(&Key::Char(ch));
    }
}

#[test]
fn return_at_a_line_of_nothing_is_no_line_and_leaves_nothing_to_come_back() {
    let mut line = Line::default();
    assert_eq!(line.apply(&Key::Enter), Edit::Same, "a bare Return, the first one");
    assert_eq!(line.apply(&Key::Enter), Edit::Same, "and the second");
    for blanks in ["   ", "\t", " \t  "] {
        type_in(&mut line, blanks);
        assert_eq!(line.apply(&Key::Enter), Edit::Same, "{blanks:?}");
        line.apply(&Key::Ctrl('u'));
    }
    // None of them was kept to come back with the arrows, and the line is there to be written on.
    assert_eq!(line.apply(&Key::Up), Edit::Same);
    assert_eq!(line.text(), "");
    type_in(&mut line, "go on");
    assert_eq!(line.apply(&Key::Enter), Edit::Submit("go on".to_string()));
}
