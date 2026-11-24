//! `Continue` on the way out of a failed turn that had written something (b3290): the card over the field and the line of a view with no foot offer it beside `Try again`, as the line
//! of a stopped turn does (`cards::continue_button`). `Try again` says the person's message once more, from the beginning; where the agent had already written or run something in that
//! turn, `Continue` tells it to go on from where it stopped and check whether its last step finished (`ChatView::continue_after_stop`: the same words and the same press).
//!
//! A turn that failed before the agent wrote anything has nothing to go on from, so it has `Try again` alone, and so has a turn whose way out is another one (a limit, an account, a
//! sign-in). What the turn wrote is read off the Thread's rows: this is the question, with no window.

use super::Item;

/// Whether the turn that ended at the row `ending` wrote something before it failed: the agent said something, ran a tool or made a plan after the last message of the person that
/// the turn answers (what was said before it is another turn's). A thought is no writing, and neither is a note of the window.
pub(super) fn wrote_something(items: &[Item], ending: usize) -> bool {
    let ending = ending.min(items.len());
    let began = items[..ending].iter().rposition(|item| matches!(item, Item::User { queued: false, .. })).map_or(0, |at| at + 1);
    items[began..ending].iter().any(|item| match item {
        Item::Said(text) => !text.trim().is_empty(),
        Item::Tool(_) | Item::Plan(_) => true,
        _ => false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::acp::{Step, StepStatus};
    use crate::chat::{How, Tool, ToolState};

    fn user(text: &str, queued: bool) -> Item {
        Item::User { text: text.into(), queued, files: Vec::new() }
    }

    fn tool() -> Item {
        Item::Tool(Tool {
            id: "t1".into(),
            title: "Read src/lib.rs".into(),
            kind: "read".into(),
            state: ToolState::Done,
            details: Vec::new(),
            whole: Vec::new(),
            parent: None,
            agent: None,
            args: None,
            purpose: None,
        })
    }

    fn failed() -> Item {
        Item::Footer { how: How::Failed, words: "it failed".into(), secs: 1 }
    }

    #[test]
    fn a_turn_that_said_something_before_it_failed_wrote_something() {
        let items = [user("fix it", false), Item::Said("I changed the file.".into()), failed()];
        assert!(wrote_something(&items, 2));
    }

    #[test]
    fn a_tool_or_a_plan_is_writing_too() {
        let step = Step { what: "look".into(), status: StepStatus::Done };
        assert!(wrote_something(&[user("fix it", false), tool(), failed()], 2));
        assert!(wrote_something(&[user("fix it", false), Item::Plan(vec![step]), failed()], 2));
    }

    #[test]
    fn a_turn_that_failed_with_nothing_written_has_nothing_to_go_on_from() {
        assert!(!wrote_something(&[user("fix it", false), failed()], 1));
        assert!(!wrote_something(&[user("fix it", false), Item::Thought("hm".into()), Item::Note { text: "overloaded".into(), bad: true }, failed()], 3), "a thought and a note are no writing");
        assert!(!wrote_something(&[user("fix it", false), Item::Said("  \n".into()), failed()], 2), "words of nothing but space are none");
    }

    #[test]
    fn what_an_earlier_turn_wrote_is_not_this_turns() {
        let items = [
            user("show me", false),
            Item::Said("Here it is.".into()),
            Item::Footer { how: How::Fine, words: "done".into(), secs: 1 },
            user("deploy", false),
            failed(),
        ];
        assert!(!wrote_something(&items, 4), "the answer above belongs to the turn before");
    }

    #[test]
    fn a_message_that_waits_does_not_begin_the_turn() {
        let items = [user("fix it", false), Item::Said("Working on it.".into()), user("and the tests", true), failed()];
        assert!(wrote_something(&items, 3), "a queued message is not what the turn answers");
    }

    #[test]
    fn a_row_past_the_end_reads_what_there_is() {
        assert!(!wrote_something(&[], 5));
        assert!(wrote_something(&[user("go", false), Item::Said("ok".into())], 9));
    }
}
