//! A provider's refusal that Codex says as its answer, and then ends the turn well with (b823, `fix195` t2: the real Codex on 2026-11-04 11:30, with the
//! provider's balance spent). Codex's own client words an unexpected answer of the provider as ONE line, `unexpected status 403 Forbidden: <what the
//! provider said>, url: <address>`; its adapter sends that line as an agent message and answers `end_turn`, so the turn ended green and `Done` with the
//! refusal as its answer. The card of Codex knows the line (`VendorAcpQuirks::failure_in_answer`), and the engine takes the turn for a failure by the
//! same path as Cursor Agent's `Please sign in to continue` (`failures_told`). Every sentence here is made up in the shape of the real one: the real
//! one carried the provider's own request number, and none of it is kept.

use super::*;
use crate::vendors::{FailureCause, SaidFailure, VendorId};

const ADDRESS: &str = "https://provider.example.test/v1/responses";

/// What the card of Codex says of an answer.
fn card(answer: &str) -> Option<SaidFailure> {
    VendorId::Codex.spec().acp_quirks.failure_in_answer(answer)
}

/// The refusal with `status` and `reason`, whose body is `body`, as Codex words it.
fn refusal(status: u16, reason: &str, body: &str) -> String {
    format!("unexpected status {status} {reason}: {body}, url: {ADDRESS}")
}

/// The sentence of the real run, made up: the quota is the account's, the balance and the price are of the request, and the request's number is not
/// the provider's.
const SPENT_BODY: &str = "预扣费额度失败, 用户剩余额度: $0.037, 需要预扣费额度: $0.039 (request id: 20261104000000000000-made-up)";

#[test]
fn the_refusal_of_the_real_run_is_a_plan_limit_and_is_told_whole() {
    let said = refusal(403, "Forbidden", SPENT_BODY);
    let failure = card(&said).expect("the whole answer is the refusal");
    assert_eq!(failure.cause, Some(FailureCause::PlanLimit));
    // Nothing is added to it and nothing is taken from it: the status, the reason, what the provider said and the address are the agent's words.
    assert_eq!(failure.said, said);
}

#[test]
fn each_status_is_the_cause_that_it_means_and_a_403_by_what_its_body_says() {
    let spent = [
        "You exceeded your current quota, please check your plan and billing details.",
        r#"{"error":{"message":"insufficient_quota","type":"insufficient_quota"}}"#,
        "Your credits are used up",
        "Account balance is too low",
        "billing_hard_limit_reached",
        "额度不足",
        "余额不足",
        "INSUFFICIENT QUOTA",
    ];
    for body in spent {
        assert_eq!(card(&refusal(403, "Forbidden", body)).map(|failure| failure.cause), Some(Some(FailureCause::PlanLimit)), "{body}");
    }
    for (status, reason, cause) in [
        (401, "Unauthorized", Some(FailureCause::SignedOut)),
        (402, "Payment Required", Some(FailureCause::PlanLimit)),
        (429, "Too Many Requests", Some(FailureCause::RateLimit)),
        (500, "Internal Server Error", Some(FailureCause::ServiceBusy)),
        (502, "Bad Gateway", Some(FailureCause::ServiceBusy)),
        (503, "Service Unavailable", Some(FailureCause::ServiceBusy)),
        (504, "Gateway Timeout", Some(FailureCause::ServiceBusy)),
        // No cause is guessed from a status that does not say one: the line is a failure, and is told in the agent's own words.
        (400, "Bad Request", None),
        (404, "Not Found", None),
        (405, "Method Not Allowed", None),
        (408, "Request Timeout", None),
        (418, "I'm a teapot", None),
        (505, "HTTP Version Not Supported", None),
        (520, "<unknown status code>", None),
    ] {
        let said = refusal(status, reason, "the provider's own words");
        let failure = card(&said).unwrap_or_else(|| panic!("{status} is a refusal"));
        assert_eq!((failure.cause, failure.said.as_str()), (cause, said.as_str()), "{status}");
    }
    // A 403 whose body does not say that the account is spent has no cause, whatever else it says.
    for body in ["Your IP address is not on the list", "country, region, or territory not supported", "", "forbidden"] {
        let failure = card(&refusal(403, "Forbidden", body)).expect("a refusal");
        assert_eq!(failure.cause, None, "{body:?}");
    }
}

#[test]
fn the_tail_that_codex_may_add_after_the_address_is_part_of_the_line_and_nothing_else_is() {
    let tails = [", cf-ray: 8a1b2c3d4e5f-AMS", ", request id: req_made_up_123", ", cf-ray: 8a1b2c3d4e5f-AMS, request id: req_made_up_123"];
    for tail in tails {
        let said = format!("{}{tail}", refusal(429, "Too Many Requests", "slow down"));
        let failure = card(&said).unwrap_or_else(|| panic!("{tail}"));
        assert_eq!((failure.cause, failure.said.as_str()), (Some(FailureCause::RateLimit), said.as_str()), "{tail}");
    }
    // Words after the address are an answer that begins like a refusal.
    for tail in [" and then I stopped", ", and then I stopped", ", cf-ray: ", ", request id: two words", ", something: else"] {
        let said = format!("{}{tail}", refusal(429, "Too Many Requests", "slow down"));
        assert_eq!(card(&said), None, "{tail:?}");
    }
}

#[test]
fn what_is_not_the_line_whole_is_an_answer() {
    let line = refusal(403, "Forbidden", SPENT_BODY);
    for answer in [
        // Among other words, before or after.
        format!("I tried the request and got: {line}"),
        format!("{line} Please add credit and try again."),
        format!("The provider said \"{line}\""),
        format!("Error: {line}"),
        // A paragraph, or any second line, after the first (or before it).
        format!("{line}\n\nI will try again when the balance is back."),
        format!("{line}\nsecond line"),
        format!("Sorry.\n{line}"),
        // Not the words of Codex's own client.
        refusal(403, "Forbidden", SPENT_BODY).replacen("unexpected status", "Unexpected status", 1),
        refusal(403, "Forbidden", SPENT_BODY).replacen("unexpected status", "status", 1),
        "unexpected status".to_string(),
        "unexpected status 403 Forbidden".to_string(),
        "unexpected status 403 Forbidden: quota spent".to_string(),
        "unexpected status 403 Forbidden: quota spent, url: not an address".to_string(),
        "unexpected status 403 Forbidden: quota spent, url: https://has a space.example.test/".to_string(),
        // A status that is not three digits, or not one.
        refusal(40, "Forbidden", "quota spent"),
        refusal(1000, "Forbidden", "quota spent"),
        refusal(99, "Continue", "quota spent"),
        "unexpected status abc Forbidden: quota spent, url: https://provider.example.test/".to_string(),
        // The reason is a few words, not a sentence.
        "unexpected status 403 this reason is not a reason at all and runs on and on: quota spent, url: https://provider.example.test/".to_string(),
        "".to_string(),
        "   \n  ".to_string(),
    ] {
        assert_eq!(card(&answer), None, "{answer:?}");
    }
}

#[test]
fn a_body_that_is_long_is_cut_at_a_whole_letter_and_the_rest_of_the_line_is_whole() {
    let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
    let body = family.repeat(400);
    let said = refusal(500, "Internal Server Error", &body);
    let failure = card(&said).expect("a refusal");
    assert_eq!(failure.cause, Some(FailureCause::ServiceBusy));
    let (head, end) = failure.said.split_once('\u{2026}').expect("the body was cut with an ellipsis");
    assert_eq!(end, format!(", url: {ADDRESS}"), "the address is told whole after the cut");
    let body_told = head.strip_prefix("unexpected status 500 Internal Server Error: ").expect("the status and the reason are told whole before it");
    assert!(!body_told.is_empty() && body_told.replace(family, "").is_empty(), "every letter of what is left is whole: {body_told:?}");
    assert!(body_told.chars().count() <= 300, "{} letters", body_told.chars().count());
    // A body that fits is told as it is.
    let fits = refusal(500, "Internal Server Error", &"x".repeat(300));
    assert_eq!(card(&fits).map(|failure| failure.said), Some(fits));
}

#[test]
fn no_other_card_reads_the_line_and_codex_does_not_read_the_sentences_of_another_card() {
    let line = refusal(403, "Forbidden", SPENT_BODY);
    for id in VendorId::ALL {
        let said = id.spec().acp_quirks.failure_in_answer(&line);
        assert_eq!(said.is_some(), id == VendorId::Codex, "{id:?}");
    }
    for sentence in ["Please sign in to continue", "Upgrade your plan to continue", "Error: the request was refused"] {
        assert_eq!(card(sentence), None, "{sentence}");
    }
}

// ---- through the engine, as a window hears it ----------------------------------------------------------------------------------------------

const CODEX: [&str; 3] = ["npx", "-y", "@agentclientprotocol/codex-acp"];

/// Codex's engine, up and ready; a turn that fails is not sent again by itself, so that the failure is what a test reads.
fn codex() -> Talk {
    let mut talk = Talk::new(Options { command: CODEX.iter().map(|word| word.to_string()).collect(), ..chatty() });
    talk.engine.tries_again_by(|| false, None);
    talk.up();
    talk.heard();
    talk
}

/// Codex says `answer` and ends the turn well, and what the window is told of the end.
fn ends_after(answer: &str) -> (Talk, chat::How, String) {
    let mut talk = codex();
    talk.says(chat::Input::Say { text: "ask me which of the two".into(), files: vec![] });
    talk.update(said(answer));
    let id = last_id(&talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "end_turn"}}));
    let told = talk.heard();
    let ends: Vec<(chat::How, String)> = told
        .iter()
        .filter_map(|event| match event {
            chat::Event::Done { how, words, .. } => Some((*how, words.clone())),
            _ => None,
        })
        .collect();
    assert_eq!(ends.len(), 1, "the turn had one end: {told:?}");
    let (how, words) = ends[0].clone();
    (talk, how, words)
}

#[test]
fn a_turn_that_codex_ends_well_after_the_providers_refusal_is_a_failed_turn_with_the_lead_of_its_cause() {
    let said = refusal(403, "Forbidden", SPENT_BODY);
    let (talk, how, words) = ends_after(&said);
    assert_eq!(how, chat::How::Failed, "a green Done under a refusal is a lie: {words:?}");
    // The turn's own line is `it failed:` and then the failure's words, as it is for every failed turn (`turns.rs`); the lead of the cause is the first of them.
    assert_eq!(words, format!("it failed: Codex hit its plan limit: {said}"), "the lead of the cause, then what the agent said, whole");
    assert_eq!(talk.told.last().and_then(|rail| rail.state), Some(AgentState::Error));
    // Every other cause has its own lead, and a refusal with no cause is told in the agent's words alone. The sign-in has no `it failed:` in front: the
    // engine reads it from the word `Unauthorized` and tells a sign-in by its lead alone, as it tells every agent's (`turns.rs`).
    for (status, reason, begins) in [
        (401, "Unauthorized", "Codex is not signed in: "),
        (429, "Too Many Requests", "it failed: Codex hit a rate limit: "),
        (503, "Service Unavailable", "it failed: Codex's service is overloaded: "),
        (404, "Not Found", "it failed: "),
    ] {
        let said = refusal(status, reason, "the provider's own words");
        let (_, how, words) = ends_after(&said);
        assert_eq!((how, words), (chat::How::Failed, format!("{begins}{said}")), "{status}");
    }
}

#[test]
fn a_refusal_is_led_by_its_own_cause_once_whatever_the_engine_reads_from_its_letters() {
    // `Unauthorized` is a sign-in by its own word, and the lead of the sign-in was put in front by the card's cause already: not two.
    let said = refusal(401, "Unauthorized", "the provider's own words");
    let (_, how, words) = ends_after(&said);
    assert_eq!(how, chat::How::Failed);
    assert_eq!(words, format!("Codex is not signed in: {said}"));
    assert_eq!(words.matches("is not signed in").count(), 1, "{words:?}");
    // A limit whose body says `not authorized` is read as a sign-in by the same letters: the lead that stands is the card's, the limit's, and no lead of
    // the sign-in is put in front of it.
    let said = refusal(403, "Forbidden", "not authorized to spend more: insufficient_quota");
    let (_, how, words) = ends_after(&said);
    assert_eq!((how, words), (chat::How::Failed, format!("Codex hit its plan limit: {said}")));
}

#[test]
fn the_same_words_inside_an_answer_leave_the_turn_done() {
    let line = refusal(403, "Forbidden", SPENT_BODY);
    for answer in [format!("I got: {line}"), format!("{line}\n\nI will try again later."), "The build passes.".to_string()] {
        let (talk, how, words) = ends_after(&answer);
        assert_eq!(how, chat::How::Fine, "{answer:?} is an answer: {words:?}");
        assert_eq!(talk.told.last().and_then(|rail| rail.state), Some(AgentState::Done), "{answer:?}");
    }
    // A turn that was stopped is stopped, whatever the agent said last.
    let mut talk = codex();
    talk.says(chat::Input::Say { text: "ask me which of the two".into(), files: vec![] });
    talk.update(said(&refusal(403, "Forbidden", SPENT_BODY)));
    let id = last_id(&talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "cancelled"}}));
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Done { how: chat::How::Stopped, .. })), "{told:?}");
}

// The words of a failure are the window's (`chat_states`), which the headless build has not.
#[cfg(feature = "gui")]
#[test]
fn the_window_reads_the_refusal_as_the_state_that_it_means() {
    use crate::chat_states::{Action, LimitKind, plain_error, words};
    let said = refusal(403, "Forbidden", SPENT_BODY);
    let (_, how, said_words) = ends_after(&said);
    assert_eq!(how, chat::How::Failed);
    let plain = plain_error(&said_words);
    assert_eq!((plain.line.as_str(), plain.action.clone()), (words::limit(LimitKind::Plan, None).as_str(), Some(Action::TryAgain)), "{said_words:?}");
    assert!(plain.details.contains(&said), "what the provider said is behind more: {plain:?}");
    // A refusal that is a sign-in is the sign-in with its action, and one that is a limit whose body says `not authorized` is still the limit.
    let (_, _, signed_out) = ends_after(&refusal(401, "Unauthorized", "the provider's own words"));
    let plain = plain_error(&signed_out);
    assert_eq!((plain.line.as_str(), plain.action.clone()), (words::NOT_SIGNED_IN, Some(Action::SignIn)), "{signed_out:?}");
    let (_, _, limit) = ends_after(&refusal(403, "Forbidden", "not authorized to spend more: insufficient_quota"));
    let plain = plain_error(&limit);
    assert_eq!((plain.line.as_str(), plain.action.clone()), (words::limit(LimitKind::Plan, None).as_str(), Some(Action::TryAgain)), "{limit:?}");
}
