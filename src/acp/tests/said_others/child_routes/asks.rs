//! Two permissions that wait together, asked from two sessions: the Thread's own and a helper's. Each is a request of its own (its number), and the card that is drawn is the first of them; what a
//! person does to a card, a late press of a card that was answered and a Stop must reach that request and no other, and nothing but a person's own choice of an offer that allows may allow.
//!
//! The offers are worded as each agent words them: Hermes's are the ones its recorded asks carry (`hermes-1.0.0-edit.jsonl`: `allow_once` and `deny`), OpenCode's are the three that its adapter lists
//! (`once`, `always`, `reject`; no ask of it was recorded). dsh over its SDK has its own two (`dsh_sdk::tests::asks`). The frames are made by hand; no agent is run.

use super::*;

/// How an agent words the offers of a permission: the id of each, its name and its kind, the one that allows first and the one that refuses last.
struct Offers {
    label: &'static str,
    card: VendorId,
    options: &'static [(&'static str, &'static str, &'static str)],
}

const WORDED: [Offers; 2] = [
    Offers { label: "OpenCode", card: VendorId::OpenCode, options: &OPENCODE_OFFERS },
    Offers { label: "Hermes", card: VendorId::Hermes, options: &[("allow_once", "Allow once", "allow_once"), ("deny", "Deny", "reject_once")] },
];

impl Offers {
    fn allows(&self) -> &'static str {
        self.options[0].0
    }

    fn refuses(&self) -> &'static str {
        self.options[self.options.len() - 1].0
    }
}

/// A Thread of the agent at work on one message, whose agent asked leave for a call of its own session (the request 40) and then for a call of a helper's session (the request 41): the first card is
/// drawn, and the second waits behind it. The number of the first card is given back.
fn waiting_in_two_sessions(worded: &Offers) -> (Talk, u64) {
    let mut talk = Talk::new(Options { command: line_of(worded.card), ..chatty() });
    talk.up();
    talk.heard();
    talk.says(chat::Input::Say { text: "run both".into(), files: Vec::new() });
    talk.heard();
    talk.hears(asks_leave(40, "s1", "t1", worded.options));
    let (first, ..) = ask_of(&talk.heard());
    talk.hears(asks_leave(41, "ses_helper", "t2", worded.options));
    assert_eq!(talk.engine.asks.len(), 2, "{}: one card is drawn and one waits behind it", worded.label);
    (talk, first)
}

#[test]
fn two_permissions_asked_from_two_sessions_are_answered_in_turn_each_to_its_own_request_and_a_late_press_goes_nowhere() {
    for worded in &WORDED {
        let label = worded.label;
        let (mut talk, first) = waiting_in_two_sessions(worded);
        // A press on a card that is not the one that is asked is no answer to either.
        talk.says(chat::Input::Answer { ask: first + 1000, choice: Some(0) });
        assert!(answers_to(&talk, 40).is_empty() && answers_to(&talk, 41).is_empty(), "{label}: nothing is answered by a card that is not asked");

        // The first card is refused: the agent that asked it hears its own no, and the card of the helper's request is the one that is asked now.
        talk.says(chat::Input::Answer { ask: first, choice: Some(worded.options.len() - 1) });
        let told = talk.heard();
        assert_eq!(answers_to(&talk, 40), [selected(worded.refuses())], "{label}: the refusal goes to the request of its own session");
        assert!(answers_to(&talk, 41).is_empty(), "{label}: the request behind it is not answered: it is asked now");
        let (second, ..) = ask_of(&told);
        assert_ne!(second, first, "{label}: the window is told of the next question as a card of its own: {told:?}");

        // A press on the first card that comes late, as a second click on a button that is on its way out does, finds the card of another request in front: it allows nothing of that one.
        talk.says(chat::Input::Answer { ask: first, choice: Some(0) });
        assert!(answers_to(&talk, 41).is_empty(), "{label}: a late press of the first card allows nothing of the second");
        assert_eq!(answers_to(&talk, 40).len(), 1, "{label}: and the first request is not answered twice");
        assert_eq!(talk.engine.asks.len(), 1, "{label}: the second card is still asked");

        // The second card is allowed once: its request is answered by that, and by nothing else.
        talk.says(chat::Input::Answer { ask: second, choice: Some(0) });
        assert_eq!(answers_to(&talk, 41), [selected(worded.allows())], "{label}");
        assert_eq!(answers_to(&talk, 40), [selected(worded.refuses())], "{label}: the first answer stands as it was");
        assert!(talk.asks_is_empty(), "{label}");
    }
}

#[test]
fn a_card_that_is_let_go_of_is_answered_with_the_agents_own_no_and_a_stop_gives_the_rest_up_and_neither_allows() {
    for worded in &WORDED {
        let label = worded.label;
        let (mut talk, first) = waiting_in_two_sessions(worded);
        // Let go of, not chosen: the agent is answered with the offer that refuses, and no offer that allows is taken for the person's.
        talk.says(chat::Input::Answer { ask: first, choice: None });
        assert_eq!(answers_to(&talk, 40), [selected(worded.refuses())], "{label}");
        // An offer that does not exist is no answer and no no.
        let (second, ..) = ask_of(&talk.heard());
        talk.says(chat::Input::Answer { ask: second, choice: Some(worded.options.len()) });
        assert!(answers_to(&talk, 41).is_empty(), "{label}: a number past the offers answers nothing");
        assert_eq!(talk.engine.asks.len(), 1, "{label}: the card is still asked");
        // A Stop gives up what is still asked, with the outcome that the protocol has for it, and after it has told the agent to stop.
        talk.says(chat::Input::Cancel);
        assert_eq!(answers_to(&talk, 41), [cancelled()], "{label}");
        let stop = talk.sent.iter().position(|sent| sent["method"] == "session/cancel").expect("the agent was told to stop");
        let answered = talk.sent.iter().position(|sent| sent["id"] == 41 && sent.get("method").is_none()).expect("the agent was answered");
        assert!(stop < answered, "{label}: the agent hears the Stop before the outcome that gives its question up");
        // Of every answer that was sent, none allowed anything.
        let allowed: Vec<&Value> = talk
            .sent
            .iter()
            .filter(|sent| sent.get("method").is_none())
            .filter(|sent| sent["result"]["outcome"]["optionId"].as_str().is_some_and(|option| option != worded.refuses()))
            .collect();
        assert!(allowed.is_empty(), "{label}: {allowed:?}");
    }
}
