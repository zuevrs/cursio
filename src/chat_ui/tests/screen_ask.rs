//! What a share that goes on asks of the person and says once it is over (`screen_ask.rs`): a question names the agent and the step it is about, a step that needs its own yes is a warning and a
//! step that only the person takes has no yes to give, a share that is over says who can no longer see what whoever ended it, and only an end that was not the person's own is a warning.
//! Pure: no window, and no word is pinned, only what each sentence has to carry.

use crate::chat_ui::screen_ask::{over, over_warns, question, step_text, step_words};
use crate::screen::attended_ui as share;

fn target() -> share::Target {
    share::Target { selector: "send".into(), label: "Send".into(), action: "click".into(), rect: share::Rect::new(1.0, 2.0, 3.0, 4.0) }
}

fn ask(kind: share::AskKind) -> share::Ask {
    share::Ask { id: 1, kind, target: target() }
}

fn window() -> share::Scope {
    share::Scope::Window { id: 102, app: "Notes".into(), title: "Shopping list".into() }
}

/// Every risk and every thing done by hand, said by a match with no wildcard so that one added later has to be given its place here too.
fn every_kind() -> Vec<share::AskKind> {
    let mut all = vec![share::AskKind::Target, share::AskKind::Work];
    for risk in [share::Risk::Send, share::Risk::Delete, share::Risk::Permission, share::Risk::Payment] {
        match risk {
            share::Risk::Send | share::Risk::Delete | share::Risk::Permission | share::Risk::Payment => all.push(share::AskKind::Risky(risk)),
        }
    }
    for manual in [share::Manual::Password, share::Manual::Protected] {
        match manual {
            share::Manual::Password | share::Manual::Protected => all.push(share::AskKind::Manual(manual)),
        }
    }
    all
}

/// Every way a share ends, in each form that says something of its own.
fn every_end() -> Vec<share::EndWhy> {
    vec![
        share::EndWhy::Person,
        share::EndWhy::DoubleEscape,
        share::EndWhy::WindowGone,
        share::EndWhy::ThreadClosed,
        share::EndWhy::Quit,
        share::EndWhy::Refused("not allowed".into()),
        share::EndWhy::Refused(String::new()),
        share::EndWhy::Lost("the window was moved to another display".into()),
        share::EndWhy::Lost(String::new()),
        share::EndWhy::Agent,
    ]
}

#[test]
fn a_question_names_the_agent_and_every_kind_of_question_says_something() {
    for kind in every_kind() {
        let said = question(&ask(kind), "Codex");
        assert!(!said.title.trim().is_empty() && !said.says.trim().is_empty(), "{kind:?} asks and explains: {} / {}", said.title, said.says);
        assert!(said.title.contains("Codex") || said.says.contains("Codex"), "{kind:?} is about the agent: {} / {}", said.title, said.says);
    }
}

#[test]
fn a_question_about_a_step_names_the_step_and_one_about_the_persons_own_hands_does_not_need_to() {
    for kind in every_kind() {
        let said = question(&ask(kind), "Codex");
        match kind {
            share::AskKind::Target | share::AskKind::Risky(_) => assert!(said.says.contains("Send") && said.says.contains("click"), "{kind:?} says the step: {}", said.says),
            // The right to work the window was added as a question with no step in it: like a step by hand, it names none.
            share::AskKind::Work | share::AskKind::Manual(_) => assert!(!said.says.contains("click"), "a step that is not the agent's is not told as one: {}", said.says),
        }
    }
}

#[test]
fn only_a_step_that_asks_for_its_own_yes_is_a_warning_and_only_a_step_by_hand_has_no_yes() {
    for kind in every_kind() {
        let said = question(&ask(kind), "Codex");
        let (warns, by_hand) = match kind {
            share::AskKind::Target | share::AskKind::Work => (false, false),
            share::AskKind::Risky(_) => (true, false),
            share::AskKind::Manual(_) => (false, true),
        };
        assert_eq!((said.warns, said.by_hand), (warns, by_hand), "{kind:?}");
    }
}

#[test]
fn a_step_is_told_from_its_action_and_its_element_whichever_of_them_is_known() {
    let both = step_text("click", "Send");
    assert!(both.contains("click") && both.contains("Send"), "{both}");
    assert!(step_text("", "Send").contains("Send"));
    assert_eq!(step_text("click", "  "), "click");
    assert!(!step_text("", "").trim().is_empty(), "a step that is not said at all is still a step");
    assert_eq!(step_words(&target()), both, "a target is told as its action and its element");
}

#[test]
fn a_share_that_is_over_says_who_can_no_longer_see_what_whoever_ended_it() {
    for why in every_end() {
        let ended = share::Ended { why: why.clone(), scope: Some(window()), agent: "Codex".into() };
        let (head, says) = over(&ended);
        assert!(head.contains("Codex") && head.contains("Notes"), "{why:?} says who and what: {head}");
        assert!(!says.trim().is_empty(), "{why:?} says why");
    }
    let nameless = share::Ended { why: share::EndWhy::Person, scope: None, agent: String::new() };
    let (head, _) = over(&nameless);
    assert!(!head.trim().is_empty(), "a share that has no name and no scope still says what it is: {head}");
    let said: Vec<String> = every_end().iter().map(|why| over(&share::Ended { why: why.clone(), scope: Some(window()), agent: "Codex".into() }).1).collect();
    let mut once = said.clone();
    once.sort();
    once.dedup();
    assert_eq!(once.len(), said.len(), "each way to end says its own reason: {said:?}");
}

#[test]
fn only_an_end_that_was_not_the_persons_own_is_a_warning() {
    for why in every_end() {
        let own = matches!(why, share::EndWhy::Person | share::EndWhy::DoubleEscape | share::EndWhy::Agent);
        assert_eq!(over_warns(&why), !own, "{why:?}");
    }
}
