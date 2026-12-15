//! What a Cancel or an Escape over the form of an Automation would throw away is told by what the form reads now against what it read when it opened (`Draft::says_the_same`), and by
//! nothing else: not by the clock, which the part of the time that cannot be read follows.

use super::*;

#[test]
fn a_draft_says_the_same_as_itself_and_every_word_or_choice_that_differs_says_another() {
    let blank = Draft::blank();
    assert!(blank.says_the_same(&blank.clone()), "what was read again is what it was");
    let changes: Vec<(&str, fn(&mut Draft))> = vec![
        ("name", |draft| draft.name.push('x')),
        ("when", |draft| draft.when = "daily 10:00".to_string()),
        ("project", |draft| draft.project = "~/app".to_string()),
        ("agent", |draft| draft.agent = "claude".to_string()),
        ("agent_pick", |draft| draft.agent_pick = "claude".to_string()),
        ("prompt", |draft| draft.prompt = "Look at it.".to_string()),
        ("command", |draft| draft.command = "make".to_string()),
        ("only_if", |draft| draft.only_if = "git status --short".to_string()),
        ("about", |draft| draft.about = "Checks the tests".to_string()),
        ("starts", |draft| draft.starts = Starts::Command),
        ("queue", |draft| draft.queue = true),
    ];
    for (what, change) in changes {
        let mut other = blank.clone();
        change(&mut other);
        assert!(!blank.says_the_same(&other) && !other.says_the_same(&blank), "a changed {what} is something to lose");
    }
}

#[test]
fn what_is_worked_out_from_the_words_is_not_a_word() {
    let blank = Draft::blank();
    let mut late = blank.clone();
    late.when_refusal = Some(Refused { at: Asked::Date, text: "that moment has gone by".to_string() });
    assert!(blank.says_the_same(&late) && late.says_the_same(&blank), "a moment that went by while the form was open is no change of the person's");
}
