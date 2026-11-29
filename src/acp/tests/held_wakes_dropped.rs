//! The reports of its helpers that a Thread Manager cannot hold are counted and told (`fix92`, t3, backlog b233). While a question of the agent is
//! open the Thread holds what its helpers report (`Engine::held_wakes`, 16 of them) and tells the model when the question is answered. The 17th
//! used to push the oldest out without a word, so the model was never told that a helper had finished, and never that it had not been told. A
//! Terminal Manager's box (`ParentReportBox`) already says it: `(+N earlier reports dropped)` at the end of what it tells. The Thread says it in the
//! same words, by the same function, at the end of the last report that it tells.

use super::hostile::{at_work, ends_turn};
use super::*;

/// The report that a helper (pane `child`) makes when it is done, as the server words it for a Manager.
fn report_of(child: u32) -> String {
    format!("[cursio] pane {child} (helper-{child}) finished in 3s. Its last answer: \"answer {child}\" (read all of it: cursio read {child})")
}

fn wake(child: u32) -> chat::Input {
    chat::Input::SubagentWake(crate::wire::SubagentWake {
        background: 0,
        parent_pane: 1,
        child_pane: child,
        child_name: Some(format!("helper-{child}")),
        state: AgentState::Done,
        message: Some(format!("answer {child}")),
        ask: None,
        report: Some(report_of(child)),
        waited: false,
    })
}

/// The number of the last prompt that went to the agent (its answer ends that turn).
fn last_prompt_id(talk: &Talk) -> u64 {
    talk.sent
        .iter()
        .rev()
        .find(|value| value["method"] == "session/prompt")
        .and_then(|value| value["id"].as_u64())
        .expect("a prompt went to the agent")
}

/// A Thread between turns with a question open, and the helpers `children` ending one after the other while it is open. The question is
/// answered, the turn that the first report begins is ended, and what the model was told since is returned: each prompt, in order.
fn told_after_a_question(children: std::ops::Range<u32>) -> Vec<String> {
    let mut talk = at_work();
    ends_turn(&mut talk, 3);
    talk.heard();
    talk.hears(permission_request(81, "late", &ALLOW_OR_NOT));
    let (ask, ..) = ask_of(&talk.heard());
    let before = prompts_sent(&talk).len();
    for child in children {
        talk.says(wake(child));
    }
    assert_eq!(prompts_sent(&talk).len(), before, "nothing goes to the model while the question is open");
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    // The oldest report that was kept begins a turn, and the others wait behind it and go as one prompt when it ends.
    let first = last_prompt_id(&talk);
    ends_turn(&mut talk, first);
    prompts_sent(&talk)[before..].to_vec()
}

#[test]
fn seventeen_reports_that_come_while_a_question_is_open_are_told_with_the_loss_named_and_the_newest_sixteen() {
    let told = told_after_a_question(10..27);
    let all = told.join("\n\n");
    for child in 11..27 {
        assert!(all.contains(&report_of(child)), "the report of pane {child} is kept and told: {all}");
    }
    assert!(!all.contains("[cursio] pane 10 "), "the oldest is the one that was let go: {all}");
    // The loss is said once, in the words of the Terminal Manager's box, at the end of what the model is told.
    assert_eq!(all.matches("dropped").count(), 1, "{all}");
    assert!(told.last().is_some_and(|last| last.ends_with("(+1 earlier report dropped)")), "{told:?}");
}

#[test]
fn many_more_than_sixteen_say_how_many_were_let_go_and_exactly_sixteen_are_told() {
    // 40 end while the question is open: 24 are let go, the 16 that came last are kept.
    let told = told_after_a_question(100..140);
    let all = told.join("\n\n");
    assert_eq!(all.matches("[cursio] pane ").count(), 16, "{all}");
    assert!(all.contains(&report_of(139)) && all.contains(&report_of(124)), "the newest 16 are 124 to 139: {all}");
    assert!(!all.contains(&report_of(123)), "{all}");
    assert!(told.last().is_some_and(|last| last.ends_with("(+24 earlier reports dropped)")), "{told:?}");
}

#[test]
fn sixteen_reports_or_fewer_are_told_whole_and_say_nothing_of_a_loss() {
    for count in [1, 15, 16] {
        let told = told_after_a_question(10..10 + count);
        let all = told.join("\n\n");
        assert_eq!(all.matches("[cursio] pane ").count(), count as usize, "{all}");
        assert!(!all.contains("dropped"), "{count}: nothing was let go: {all}");
    }
}
