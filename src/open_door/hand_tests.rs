//! The proposal of work to hand to another agent as a question to the window (`Asked::Hand`): the pane that asks and the key of the file that holds the request go on one line, and what the window
//! answers comes back as it was said: a card stands and waits for a person, or a rule that a person made began the work, or nothing was done and why. What is pinned is that no line can name a path
//! for a key, and that a refusal is never read as a task.

use super::*;

#[test]
fn a_proposal_is_the_pane_and_the_key_on_one_line_and_comes_back_as_it_was() {
    let asked = Asked::Hand { pane: 7, key: "hand-1a2b3c".to_string() };
    assert_eq!(question(&asked), "hand 7 hand-1a2b3c");
    assert_eq!(parse("hand 7 hand-1a2b3c"), Some(asked.clone()));
    assert_eq!(parse("  hand   7 hand-1a2b3c  "), Some(asked), "the line is read as the other questions are, with its edges trimmed");
}

#[test]
fn a_proposal_whose_key_is_a_path_or_whose_pane_is_none_is_nobodys() {
    for line in ["hand", "hand 7", "hand x hand-1", "hand 7 ../x", "hand 7 a/b", "hand 7 a.b", "hand -1 hand-1", "hand 7 ", "hands 7 hand-1", "HAND 7 hand-1"] {
        assert_eq!(parse(line), None, "{line:?}");
    }
    assert_eq!(parse(&format!("hand 7 {}", "k".repeat(49))), None, "a key is not longer than the commands make it");
}

#[test]
fn what_the_window_says_of_a_proposal_comes_back_as_it_was_and_a_refusal_is_never_a_task() {
    for said in [Said::Offered("task-1".to_string()), Said::Begun("task-2".to_string()), Said::Opened, Said::Went] {
        assert_eq!(Said::read(&said.line()), said);
    }
    let refused = Said::read(&Said::Refused("offered task-9 is what a program would read".to_string()).line());
    assert!(matches!(refused, Said::Refused(_)), "a refusal that mentions a task is still a refusal: {refused:?}");
    assert_eq!(Said::Refused("a\nb  c".to_string()).line(), "cursio: a b c\n", "one line, whatever the words were");
}
