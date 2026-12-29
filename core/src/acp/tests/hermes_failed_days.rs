//! The days that a Hermes Agent ends a turn because its provider refused the request, from the three wires of 2026-12-12 (a real Hermes Agent 1.0.0 against a stand-in provider on this computer: a model that is gone, a key that was
//! refused, a cap that was reached). On each day the agent said the cause as its answer, in a few lines with the status of HTTP in them and its closing sentence as the last of them, and then failed the prompt as `-32603 Internal error`
//! with the details `admitted_turn_failed`, which is a code's name and says nothing of why. The Thread reads the cause out of what the agent said, as it reads the words of any provider: a model that is gone offers another model, a key that
//! was refused offers the sign in, and a cap says that the plan's limit was reached. The words stay in the Thread as the agent said them, and the message is not sent again. No agent runs: the agent's side is a stand-in that says the words
//! that the real one said (the name of the model is the stand-in provider's).

use super::dialect_helpers::{say, thread_of};
use super::*;
use crate::testkit::small::log_of;
use crate::thread_states::{Action, Plain, plain_error, words};
use crate::vendors::VendorId;
use std::time::Duration;

/// What the person says, and the one time the agent is sent it.
const MESSAGE: &str = "Say pong.";

/// The sentence that Hermes Agent closes the answer of a turn that failed with (the first of its failure copy: SEEN on all three days).
pub(super) const CLOSING: &str = "Your request was not processed. Send it again if you still want me to carry it out.";

/// What the Thread must tell of a day.
#[derive(Clone, Copy, Debug)]
enum Tells {
    /// The model that was asked for is not to be had: the line, and the agent's own menu of models as the one thing to do.
    NoModel,
    /// The key was refused: the line, and the sign in as the one thing to do.
    SignedOut,
    /// The account is at the end of what its plan allows.
    PlanLimit,
}

impl Tells {
    fn is(self, plain: &Plain) -> bool {
        match self {
            Tells::NoModel => plain.line == words::MODEL_NOT_AVAILABLE && plain.action == Some(Action::SwitchModel),
            Tells::SignedOut => plain.line == words::NOT_SIGNED_IN && plain.action == Some(Action::SignIn),
            Tells::PlanLimit => plain.line.starts_with(words::PLAN_LIMIT),
        }
    }
}

/// One day: what the agent said before its closing sentence (the words of the real wire, whole), a part of it that must be behind `more`, and what the Thread must tell.
struct Day {
    name: &'static str,
    said: &'static str,
    behind_more: &'static str,
    tells: Tells,
}

const DAYS: [Day; 3] = [
    Day {
        name: "model gone (404)",
        said: "Model 'gone-model-1212' isn't available on custom. Pick a different model with /model (or `hermes model` in a terminal).\n\nProvider said: HTTP 404: The model `gone-model-1212` does not exist or you do not have access to it.",
        behind_more: "HTTP 404",
        tells: Tells::NoModel,
    },
    Day {
        name: "key refused (401)",
        said: "custom rejected your API key, so the model can't be reached. Update it in Settings \u{2192} Providers, or run `hermes setup` in a terminal.\n\nProvider said: HTTP 401: Incorrect API key provided: x. You can find your API key at https://platform.openai.com/account/api-keys.",
        behind_more: "HTTP 401",
        tells: Tells::SignedOut,
    },
    Day {
        name: "cap reached (429)",
        said: "Billing or credits exhausted: HTTP 429: You exceeded your current quota, please check your plan and billing details.\n\nCustom reported that billing, credits, or account entitlement is exhausted for gone-model-1212.\nAdd credits or update billing with that provider, then retry.\nYou can switch providers temporarily with /model <model> --provider <provider>.",
        behind_more: "HTTP 429",
        tells: Tells::PlanLimit,
    },
];

/// A Thread of Hermes Agent that is up and has been told `MESSAGE`, with the switch that sends a failed turn again by itself ON, so that a failure that is wrongly read as one that may pass shows as a second send; and every event that the
/// window was told so far.
fn at_work() -> (Talk, Vec<chat::Event>) {
    let mut talk = Talk::new(thread_of(VendorId::Hermes));
    talk.engine.tries_again_by(|| true, None);
    talk.up();
    let mut told = talk.heard();
    say(&mut talk, MESSAGE);
    told.extend(talk.heard());
    (talk, told)
}

/// The agent says `said` as its answer and then fails the prompt as `Internal error` with `details`; what the Thread was told from then to three minutes later, the clock going in steps of five seconds (every wait of the tries lies inside it).
fn answers_then_fails(talk: &mut Talk, said: &str, details: &str) -> Vec<chat::Event> {
    talk.update(json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": said}}));
    let id = last_prompt(talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32603, "message": "Internal error", "data": {"details": details}}}));
    for _ in 0..36 {
        talk.later(Duration::from_secs(5));
        talk.ev(Ev::Tick);
    }
    talk.heard()
}

/// How the turn ended and in which words, when it ended once.
fn end_of(told: &[chat::Event]) -> (chat::How, String) {
    let mut ends = dones(told);
    assert_eq!(ends.len(), 1, "the turn had one end: {told:?}");
    ends.remove(0)
}

#[test]
fn a_day_that_the_provider_refused_the_turn_ends_it_once_as_the_cause_that_the_agent_said_and_is_not_sent_again() {
    for day in &DAYS {
        let answer = format!("{}\n\n{CLOSING}", day.said);
        let (mut talk, mut told) = at_work();
        told.extend(answers_then_fails(&mut talk, &answer, "admitted_turn_failed"));
        let (how, said) = end_of(&told);
        assert_eq!(how, chat::How::Failed, "{}: {said:?}", day.name);
        // The cause is what the turn failed with: neither the code's name nor the closing sentence is.
        assert!(!said.contains("admitted_turn_failed") && !said.contains(CLOSING), "{}: {said:?}", day.name);
        let plain = plain_error(&said);
        assert!(day.tells.is(&plain), "{}: told as {plain:?}, from the words {said:?}", day.name);
        assert!(plain.details.contains(day.behind_more), "{}: what the provider said is behind `more`: {plain:?}", day.name);
        // What the agent said stays in the Thread as it said it, closing sentence and all.
        let stood: String = told.iter().filter_map(|event| if let chat::Event::Said { text, .. } = event { Some(text.as_str()) } else { None }).collect();
        assert!(stood.contains(day.behind_more) && stood.contains(CLOSING), "{}: {stood:?}", day.name);
        // The same message would be refused the same way: it is sent once, no try is told, and the Thread stays for what is mended to be tried at once.
        let prompts = prompts_sent(&talk);
        assert!(prompts.len() == 1 && prompts[0].contains(MESSAGE), "{}: {prompts:?}", day.name);
        assert!(!told.iter().any(|event| matches!(event, chat::Event::Retrying { .. })), "{}: {told:?}", day.name);
        assert_eq!(talk.exit, None, "{}", day.name);
        // The Thread is not at work any more, and what the person said is what the way out says again.
        let log = log_of(told);
        assert!(log.working.is_none(), "{}: the Thread looks alive over a turn that is over", day.name);
        assert_eq!(log.retry().map(|retry| retry.text), Some(MESSAGE.to_string()), "{}", day.name);
    }
}

#[test]
fn the_three_days_are_told_by_the_other_two_sentences_of_the_failure_copy_as_well() {
    // Not SEEN on a wire (only the first sentence of Hermes Agent's failure copy was): the same cause before each of the others.
    for closing in [
        "This turn did not complete. Some actions may already have run; verify their effects before resending.",
        "An automated delivery was interrupted and was not run again. Some actions may already have run; verify their effects.",
    ] {
        for day in &DAYS {
            let (mut talk, mut told) = at_work();
            told.extend(answers_then_fails(&mut talk, &format!("{}\n\n{closing}", day.said), "admitted_turn_failed"));
            let (_, said) = end_of(&told);
            let plain = plain_error(&said);
            assert!(day.tells.is(&plain), "{} / {closing}: told as {plain:?}, from the words {said:?}", day.name);
        }
    }
}

#[test]
fn what_has_no_cause_before_the_closing_sentence_stays_a_failure_as_it_was() {
    let long = "a long answer ".repeat(120);
    let day = DAYS[0].said;
    let cases = [
        // The closing sentence alone: there is no cause before it.
        ("the sentence alone", CLOSING.to_string(), "admitted_turn_failed"),
        // The sentence on the line of other words, or in the middle of them, is an answer.
        ("the sentence on a line of words", format!("{day} {CLOSING}"), "admitted_turn_failed"),
        ("the sentence in the middle", format!("{day}\n\n{CLOSING}\n\nand then more."), "admitted_turn_failed"),
        // An answer that the failure cut short is no account of why, however long it is: more than a refusal is.
        ("a long answer before it", format!("{long}\n\n{CLOSING}"), "admitted_turn_failed"),
        // Another failure of the prompt is not this one.
        ("another failure", format!("{day}\n\n{CLOSING}"), "something_else"),
    ];
    for (name, answer, details) in cases {
        let (mut talk, mut told) = at_work();
        told.extend(answers_then_fails(&mut talk, &answer, details));
        assert_eq!(end_of(&told), (chat::How::Failed, format!("it failed: Internal error ({details})")), "{name}");
    }
}

#[test]
fn an_agent_that_no_card_knows_says_its_own_words_and_they_are_left_as_they_came() {
    let mut talk = Talk::new(chatty());
    talk.up();
    talk.heard();
    talk.says(chat::Input::Say { text: MESSAGE.into(), files: vec![] });
    talk.heard();
    let told = answers_then_fails(&mut talk, &format!("{}\n\n{CLOSING}", DAYS[0].said), "admitted_turn_failed");
    assert_eq!(end_of(&told), (chat::How::Failed, "it failed: Internal error (admitted_turn_failed)".to_string()));
}
