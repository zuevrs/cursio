//! A row that says another thing is measured again (`rows::signature`): two calls that differ only in what the agent said they are for (`Tool::purpose`, the words
//! of the row of a command: `Ran Build the pages`) are two rows, and one that is given its words later than the first look is not the row it was.
use super::*;

fn call(purpose: Option<&str>) -> Item {
    Item::Tool(Tool {
        id: "t".into(),
        title: "Run cargo build".into(),
        kind: "execute".into(),
        state: ToolState::Done,
        details: vec![],
        whole: Vec::new(),
        parent: None,
        agent: None,
        args: None,
        purpose: purpose.map(str::to_string),
    })
}

#[test]
fn two_calls_that_differ_only_in_the_words_of_what_they_are_for_have_two_signatures() {
    assert_ne!(signature(&call(Some("Build the pages"))), signature(&call(Some("Build the whole site"))), "other words, the same count of lines");
    assert_ne!(signature(&call(Some("Build the pages"))), signature(&call(Some("Build the paper"))), "other words of the same length");
    assert_ne!(signature(&call(None)), signature(&call(Some("Build the pages"))), "a call that was given its words after the first look");
    assert_eq!(signature(&call(Some("Build the pages"))), signature(&call(Some("Build the pages"))), "the same words are the same row");
}
