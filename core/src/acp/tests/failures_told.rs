//! What a person is told when an agent fails or takes a question back (`fix184`), by the way the failure came: a sentence that is the answer
//! (Cursor Agent), a login that ran out, a turn that retried and gave up (pi), the kind of a failure, a notice that was worded as a thought,
//! a question that was withdrawn. Each is read through the engine as a window hears it, with no real agent: the agent's side is the lines it
//! was seen to send (the adapters' own sources, and `src/vendors/fixtures/`).

use super::*;

/// Cursor Agent's engine, up and ready.
fn cursor() -> Talk {
    agent(&["cursor-agent", "acp"])
}

fn say(talk: &mut Talk, text: &str) {
    talk.says(chat::Input::Say { text: text.into(), files: vec![] });
}

/// The agent ends the request that is at work well.
fn finish(talk: &mut Talk) {
    let id = last_id(talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "end_turn"}}));
}

/// The one end that a turn had, and its words.
fn the_end(told: &[chat::Event]) -> (chat::How, String) {
    let ends: Vec<(chat::How, String)> = told
        .iter()
        .filter_map(|event| match event {
            chat::Event::Done { how, words, .. } => Some((*how, words.clone())),
            _ => None,
        })
        .collect();
    assert_eq!(ends.len(), 1, "the turn had one end: {told:?}");
    ends[0].clone()
}

const CLAUDE: [&str; 3] = ["npx", "-y", "claude-agent-acp"];
const CODEX: [&str; 3] = ["npx", "-y", "@agentclientprotocol/codex-acp"];
const PI: [&str; 3] = ["npx", "-y", "pi-acp"];
const OMP: [&str; 2] = ["/usr/local/bin/omp", "acp"];

/// An agent of the card that its program names, up and ready. A turn that fails is not sent again by itself, so that the failure is what a test reads.
fn agent(command: &[&str]) -> Talk {
    let mut talk = Talk::new(Options { command: command.iter().map(|word| word.to_string()).collect(), ..chatty() });
    talk.engine.tries_again_by(|| false, None);
    talk.up();
    talk.heard();
    talk
}

/// The agent fails the request that is at work, with the code, the words and the `data` that it says.
fn fail_with(talk: &mut Talk, code: i64, message: &str, data: Option<Value>) {
    let id = last_id(talk);
    let mut error = json!({"code": code, "message": message});
    if let Some(data) = data {
        error["data"] = data;
    }
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "error": error}));
}

// ---- t1 (b738): a failure that Cursor Agent says as its answer

/// The sentences that Cursor Agent's prompt sends as an agent message when it fails, and then ends the turn with `end_turn`.
const CURSOR_FAILURES: [&str; 5] = [
    "Please sign in to continue",
    "Upgrade your plan to continue",
    "Add a payment method to continue",
    "Check your settings to continue",
    "Error: [unavailable] the model service did not answer",
];

#[test]
fn a_cursor_agent_that_says_its_failure_as_the_answer_and_ends_the_turn_well_has_failed_the_turn() {
    for sentence in CURSOR_FAILURES {
        let mut talk = cursor();
        say(&mut talk, "fix the build");
        talk.update(said(sentence));
        finish(&mut talk);
        let told = talk.heard();
        let (how, words) = the_end(&told);
        assert_eq!(how, chat::How::Failed, "{sentence}: a green Done under a failure is a lie: {told:?}");
        assert!(words.contains(sentence), "{sentence}: what it said stays whole in the words: {words:?}");
        let rail = talk.told.last().expect("the rail is told");
        assert_eq!(rail.state, Some(AgentState::Error), "{sentence}: {rail:?}");
    }
}

#[test]
fn each_failure_that_cursor_agent_says_as_its_answer_is_told_in_the_state_it_means() {
    use crate::thread_states::{Action, LimitKind, plain_error, words};
    let cases = [
        ("Please sign in to continue", words::NOT_SIGNED_IN.to_string(), Some(Action::SignIn)),
        ("Upgrade your plan to continue", words::limit(LimitKind::Plan, None), Some(Action::TryAgain)),
        ("Add a payment method to continue", words::limit(LimitKind::Plan, None), Some(Action::TryAgain)),
        // MENDED to the new fact (`thread_states::errors_form`): a sentence that no row of its table says is the one line that the agent stopped with an error,
        // and the sentence itself is behind `more` (it was the sentence as its own line).
        ("Check your settings to continue", "The agent stopped with an error".to_string(), Some(Action::TryAgain)),
        ("Error: the request was refused", "The request was refused".to_string(), Some(Action::TryAgain)),
    ];
    for (sentence, line, action) in cases {
        let mut talk = cursor();
        say(&mut talk, "fix the build");
        talk.update(said(sentence));
        finish(&mut talk);
        let told = talk.heard();
        let (how, said_words) = the_end(&told);
        assert_eq!(how, chat::How::Failed, "{sentence}: {told:?}");
        let plain = plain_error(&said_words);
        assert_eq!((plain.line.as_str(), plain.action.clone()), (line.as_str(), action), "{sentence}: {said_words:?}");
        assert!(
            plain.line.eq_ignore_ascii_case(sentence) || plain.details.contains(sentence),
            "{sentence}: the line says it, or it is behind more: {plain:?}"
        );
    }
}

#[test]
fn what_is_not_one_of_the_sentences_whole_is_an_answer_and_the_turn_is_done() {
    let long_error = format!("Error: {}", "x".repeat(1200));
    for answer in [
        "Please sign in to continue, then run it again",
        "I could not sign in. Please sign in to continue.",
        "To use it, please sign in to continue",
        "error: expected `;` on line 3",
        "Error:",
        "Error: the compiler stopped at line 3.\n\nI fixed the missing import and it builds now.",
        long_error.as_str(),
        "All done: the build passes.",
    ] {
        let mut talk = cursor();
        say(&mut talk, "fix the build");
        talk.update(said(answer));
        finish(&mut talk);
        let told = talk.heard();
        let (how, words) = the_end(&told);
        assert_eq!(how, chat::How::Fine, "{answer:?} is an answer: {words:?}");
        assert_eq!(talk.told.last().and_then(|rail| rail.state), Some(AgentState::Done), "{answer:?}");
    }
}

#[test]
fn a_sentence_that_was_said_before_a_step_is_not_the_end_of_the_turn() {
    let mut talk = cursor();
    say(&mut talk, "fix the build");
    talk.update(said("Please sign in to continue"));
    talk.update(call("t1", "Read a file", "read", "pending"));
    talk.update(said("The build passes now."));
    finish(&mut talk);
    let told = talk.heard();
    assert_eq!(the_end(&told).0, chat::How::Fine, "{told:?}");
}

#[test]
fn a_turn_that_was_stopped_stays_stopped_whatever_the_agent_said_last() {
    let mut talk = cursor();
    say(&mut talk, "fix the build");
    talk.update(said("Please sign in to continue"));
    let id = last_id(&talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "cancelled"}}));
    let told = talk.heard();
    assert_eq!(the_end(&told).0, chat::How::Stopped, "{told:?}");
}

#[test]
fn the_sentences_are_cursors_and_no_other_agents_answer_is_taken_for_a_failure() {
    for command in [
        vec!["npx", "-y", "claude-agent-acp"],
        vec!["npx", "-y", "@agentclientprotocol/codex-acp"],
        vec!["npx", "-y", "pi-acp"],
        vec!["/usr/local/bin/omp", "acp"],
        vec!["/opt/fake/agent", "--acp"],
    ] {
        let mut talk = Talk::new(Options { command: command.iter().map(|word| word.to_string()).collect(), ..chatty() });
        talk.up();
        talk.heard();
        say(&mut talk, "fix the build");
        talk.update(said("Please sign in to continue"));
        finish(&mut talk);
        let told = talk.heard();
        assert_eq!(the_end(&told).0, chat::How::Fine, "{command:?}: {told:?}");
    }
}

// ---- t2 (b740): a login that ran out

#[test]
fn a_login_that_ran_out_is_told_as_not_signed_in_by_each_agent_that_says_it_by_the_code() {
    for (command, who) in [(&CLAUDE[..], "Claude Code"), (&CODEX[..], "Codex"), (&PI[..], "pi")] {
        let mut talk = agent(command);
        say(&mut talk, "fix the build");
        fail_with(&mut talk, -32000, "Authentication required", None);
        let told = talk.heard();
        let (how, words) = the_end(&told);
        assert_eq!(how, chat::How::Failed, "{who}: {told:?}");
        assert_eq!(words, format!("{who} is not signed in: Authentication required"), "{who}: the lead is omp's, the agent's own words stay");
        assert_eq!(talk.told.last().and_then(|rail| rail.state), Some(AgentState::Error), "{who}");
    }
}

#[test]
fn a_login_that_ran_out_is_offered_the_way_to_sign_in_and_not_a_bare_sentence() {
    use crate::thread_states::{Action, plain_error, words};
    for command in [&CLAUDE[..], &CODEX[..], &PI[..]] {
        let mut talk = agent(command);
        say(&mut talk, "fix the build");
        fail_with(&mut talk, -32000, "Authentication required", None);
        let told = talk.heard();
        let (_, said_words) = the_end(&told);
        let plain = plain_error(&said_words);
        assert_eq!((plain.line.as_str(), plain.action.clone()), (words::NOT_SIGNED_IN, Some(Action::SignIn)), "{command:?}: {said_words:?}");
        assert!(plain.details.contains("Authentication required"), "{command:?}: the agent's words are behind more: {plain:?}");
    }
}

#[test]
fn a_failure_that_only_has_the_letters_of_authentication_in_another_word_is_not_a_login() {
    for message in ["The author of the file is not named", "Could not read the authority record", "The authorship check broke"] {
        let mut talk = agent(&CLAUDE);
        say(&mut talk, "fix the build");
        fail_with(&mut talk, -32603, message, None);
        let told = talk.heard();
        let (how, words) = the_end(&told);
        assert_eq!(how, chat::How::Failed, "{message}");
        assert_eq!(words, format!("it failed: {message}"), "{message}: told as it was said");
    }
}

// ---- what a window was told, as text

/// The answer that a window was told, as one text.
fn answer_told(told: &[chat::Event]) -> String {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Said { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

/// The notes that a window was told, in order, each with whether it is red.
fn notes_told(told: &[chat::Event]) -> Vec<(String, bool)> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Note { text, bad } => Some((text.clone(), *bad)),
            _ => None,
        })
        .collect()
}

// ---- t3 (b739): the lines that pi says about its retries

/// What pi-acp 0.0.34 says as the AGENT'S words when the model fails and it tries again, and when it stops trying (`auto_retry_start` and
/// `auto_retry_end` in its `dist/index.js`): the second always, whether the retry won or not.
const RETRY_BEGINS: &str = "Retrying (attempt 1/3, waiting 2s)...";
const RETRY_ENDS: &str = "Retry finished, resuming.";

#[test]
fn the_lines_pi_says_about_its_retries_are_notes_and_not_the_answer() {
    let mut talk = agent(&PI);
    say(&mut talk, "fix the build");
    talk.heard();
    for line in [RETRY_BEGINS, "Retrying (attempt 2/3, waiting 4s)...", "Retrying...", RETRY_ENDS] {
        talk.update(said(line));
    }
    talk.update(said("The build passes now."));
    finish(&mut talk);
    let told = talk.heard();
    let notes: Vec<(String, bool)> = [RETRY_BEGINS, "Retrying (attempt 2/3, waiting 4s)...", "Retrying...", RETRY_ENDS]
        .iter()
        .map(|line| (line.to_string(), false))
        .collect();
    assert_eq!(notes_told(&told), notes, "{told:?}");
    assert_eq!(answer_told(&told), "The build passes now.", "the lines are not the answer: {told:?}");
    assert_eq!(the_end(&told).0, chat::How::Fine, "{told:?}");
}

#[test]
fn a_turn_that_ends_with_nothing_after_the_line_that_says_pis_retries_are_over_did_not_finish() {
    for before in [None, Some("Let me look at the build.")] {
        let mut talk = agent(&PI);
        say(&mut talk, "fix the build");
        if let Some(words) = before {
            talk.update(said(words));
        }
        talk.update(said(RETRY_BEGINS));
        talk.update(said(RETRY_ENDS));
        finish(&mut talk);
        let told = talk.heard();
        let (how, words) = the_end(&told);
        assert_eq!(how, chat::How::Failed, "{before:?}: a green Done under a retry that gave up is a lie: {told:?}");
        assert_eq!(words, "it failed: The answer did not come after pi tried again", "{before:?}");
        assert_eq!(talk.told.last().and_then(|rail| rail.state), Some(AgentState::Error), "{before:?}");
    }
}

#[test]
fn something_that_came_after_the_retries_ended_makes_the_turn_a_turn_that_finished() {
    let after = [
        said("Here it is."),
        call("t1", "Read a file", "read", "pending"),
        json!({"sessionUpdate": "agent_thought_chunk", "content": {"type": "text", "text": "Hm."}}),
    ];
    for update in after {
        let mut talk = agent(&PI);
        say(&mut talk, "fix the build");
        talk.update(said(RETRY_BEGINS));
        talk.update(said(RETRY_ENDS));
        talk.update(update.clone());
        finish(&mut talk);
        let told = talk.heard();
        assert_eq!(the_end(&told).0, chat::How::Fine, "{update}: {told:?}");
    }
}

#[test]
fn what_only_says_how_things_are_after_the_retries_ended_is_not_something_that_came() {
    let mut talk = agent(&PI);
    say(&mut talk, "fix the build");
    talk.update(said(RETRY_BEGINS));
    talk.update(said(RETRY_ENDS));
    talk.update(json!({"sessionUpdate": "usage_update", "used": 1200, "size": 200000}));
    finish(&mut talk);
    let told = talk.heard();
    assert_eq!(the_end(&told).0, chat::How::Failed, "{told:?}");
}

#[test]
fn a_turn_that_was_stopped_after_pis_retries_ended_stays_stopped() {
    let mut talk = agent(&PI);
    say(&mut talk, "fix the build");
    talk.update(said(RETRY_BEGINS));
    talk.update(said(RETRY_ENDS));
    let id = last_id(&talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "cancelled"}}));
    let told = talk.heard();
    assert_eq!(the_end(&told).0, chat::How::Stopped, "{told:?}");
}

#[test]
fn the_end_of_the_retries_in_one_turn_is_not_held_against_the_next() {
    let mut talk = agent(&PI);
    say(&mut talk, "fix the build");
    talk.update(said(RETRY_ENDS));
    finish(&mut talk);
    let told = talk.heard();
    assert_eq!(the_end(&told).0, chat::How::Failed, "{told:?}");
    say(&mut talk, "and again");
    talk.update(said("It builds."));
    finish(&mut talk);
    let told = talk.heard();
    assert_eq!(the_end(&told).0, chat::How::Fine, "{told:?}");
}

#[test]
fn another_agents_words_that_are_pis_retry_lines_are_its_answer() {
    for command in [&CLAUDE[..], &CODEX[..], &OMP[..], &["cursor-agent", "acp"][..]] {
        let mut talk = agent(command);
        say(&mut talk, "fix the build");
        talk.update(said(RETRY_BEGINS));
        talk.update(said(RETRY_ENDS));
        finish(&mut talk);
        let told = talk.heard();
        assert!(notes_told(&told).is_empty(), "{command:?}: {told:?}");
        assert_eq!(answer_told(&told), format!("{RETRY_BEGINS}{RETRY_ENDS}"), "{command:?}");
        assert_eq!(the_end(&told).0, chat::How::Fine, "{command:?}: {told:?}");
    }
}

#[test]
fn a_chunk_that_only_begins_like_pis_retry_line_is_the_answer() {
    for words in [
        "Retrying (attempt 1/3, waiting 2s)... and then it passed",
        "retry finished, resuming.",
        "Retry finished, resuming. The build passes.",
        "Retrying the build now.",
        "Retrying (attempt one, waiting a bit)...",
    ] {
        let mut talk = agent(&PI);
        say(&mut talk, "fix the build");
        talk.update(said(words));
        finish(&mut talk);
        let told = talk.heard();
        assert!(notes_told(&told).is_empty(), "{words:?}: {told:?}");
        assert_eq!(answer_told(&told), words);
        assert_eq!(the_end(&told).0, chat::How::Fine, "{words:?}: {told:?}");
    }
}

#[test]
fn the_turn_that_pi_gave_up_on_is_told_as_one_line_with_try_again() {
    use crate::thread_states::{Action, plain_error};
    let mut talk = agent(&PI);
    say(&mut talk, "fix the build");
    talk.update(said(RETRY_BEGINS));
    talk.update(said(RETRY_ENDS));
    finish(&mut talk);
    let told = talk.heard();
    let (_, words) = the_end(&told);
    let plain = plain_error(&words);
    assert_eq!((plain.line.as_str(), plain.action.clone()), ("The answer did not come after pi tried again", Some(Action::TryAgain)), "{words:?}");
}
// ---- t4 (b746): a failure is read by its KIND, and by its words only where it has no kind

/// How a failure of each cause begins in the words that a window reads its state from (`FailureCause::lead`; `{who}` is the agent's name).
const NOT_SIGNED_IN: &str = "{who} is not signed in";
const RATE_LIMIT: &str = "{who} hit a rate limit";
const PLAN_LIMIT: &str = "{who} hit its plan limit";
const MODEL_GONE: &str = "{who} says the model is not available";
const OVERLOADED: &str = "{who}'s service is overloaded";
const CONNECTION: &str = "{who}'s connection failed";

/// What the window is told of a failure that said `said`: the lead of its cause in front of it, or the plain `it failed:` where the failure has none.
fn told_as(lead: Option<&str>, who: &str, said: &str) -> String {
    match lead {
        Some(lead) => format!("{}: {said}", lead.replace("{who}", who)),
        None => format!("it failed: {said}"),
    }
}

/// The agent fails the turn with an internal error, in words that say nothing, with `data` that says the kind: how the turn ends.
fn failed_by(command: &[&str], data: Value) -> (chat::How, String) {
    let mut talk = agent(command);
    say(&mut talk, "fix the build");
    fail_with(&mut talk, -32603, REWORDED, Some(data));
    let told = talk.heard();
    the_end(&told)
}

/// Words that no table of the window or of the retry knows.
const REWORDED: &str = "The assistant could not finish that turn";

#[test]
fn claude_codes_error_kind_says_the_state_whatever_its_message_says() {
    let kinds: [(&str, Option<&str>); 18] = [
        ("authentication_failed", Some(NOT_SIGNED_IN)),
        ("oauth_org_not_allowed", Some(NOT_SIGNED_IN)),
        ("billing_error", Some(PLAN_LIMIT)),
        ("account_on_hold", Some(PLAN_LIMIT)),
        ("rate_limit", Some(RATE_LIMIT)),
        ("model_not_found", Some(MODEL_GONE)),
        ("overloaded", Some(OVERLOADED)),
        ("server_error", Some(OVERLOADED)),
        ("invalid_request", None),
        ("max_output_tokens", None),
        ("verification_required", None),
        ("cloud_credential_error", None),
        ("unknown", None),
        ("incomplete_tool_call", None),
        ("no_result", None),
        ("worker_shutdown", None),
        ("transport_lost", None),
        ("a_kind_that_nobody_has_heard_of", None),
    ];
    for (kind, lead) in kinds {
        let (how, words) = failed_by(&CLAUDE, json!({"errorKind": kind}));
        assert_eq!(how, chat::How::Failed, "{kind}");
        assert_eq!(words, told_as(lead, "Claude Code", REWORDED), "{kind}");
    }
}

#[test]
fn codexs_error_info_says_the_state_in_the_forms_it_has() {
    let infos: [(Value, Option<&str>); 13] = [
        (json!("unauthorized"), Some(NOT_SIGNED_IN)),
        (json!("usageLimitExceeded"), Some(PLAN_LIMIT)),
        (json!("usage_limit_exceeded"), Some(PLAN_LIMIT)),
        (json!("serverOverloaded"), Some(OVERLOADED)),
        (json!("internalServerError"), Some(OVERLOADED)),
        (json!({"httpConnectionFailed": {"httpStatusCode": 502}}), Some(CONNECTION)),
        (json!({"responseStreamConnectionFailed": {"httpStatusCode": null}}), Some(CONNECTION)),
        (json!({"responseStreamDisconnected": {"httpStatusCode": null}}), Some(CONNECTION)),
        (json!("contextWindowExceeded"), None),
        (json!("badRequest"), None),
        (json!("sandboxError"), None),
        (json!("other"), None),
        (json!({"somethingNew": {"code": 7}}), None),
    ];
    for (info, lead) in infos {
        let (how, words) = failed_by(&CODEX, json!({"codexErrorInfo": info}));
        assert_eq!(how, chat::How::Failed, "{info}");
        assert_eq!(words, told_as(lead, "Codex", REWORDED), "{info}");
    }
}

#[test]
fn omps_http_status_says_the_state_where_the_bridge_passes_it() {
    let statuses: [(u64, Option<&str>); 12] = [
        (401, Some(NOT_SIGNED_IN)),
        (402, Some(PLAN_LIMIT)),
        (429, Some(RATE_LIMIT)),
        (500, Some(OVERLOADED)),
        (502, Some(OVERLOADED)),
        (503, Some(OVERLOADED)),
        (504, Some(OVERLOADED)),
        (529, Some(OVERLOADED)),
        (400, None),
        (403, None),
        (404, None),
        (418, None),
    ];
    for (status, lead) in statuses {
        let (how, words) = failed_by(&OMP, json!({"httpStatus": status}));
        assert_eq!(how, chat::How::Failed, "{status}");
        assert_eq!(words, told_as(lead, "omp", REWORDED), "{status}");
    }
}

#[test]
fn a_kind_says_more_than_the_words_that_come_with_it() {
    for (command, who, data, message, lead) in [
        (&CLAUDE[..], "Claude Code", json!({"errorKind": "authentication_failed"}), "Request timed out", NOT_SIGNED_IN),
        (&CLAUDE[..], "Claude Code", json!({"errorKind": "rate_limit"}), "529 overloaded_error: slow down", RATE_LIMIT),
        (&CODEX[..], "Codex", json!({"codexErrorInfo": "usageLimitExceeded"}), "503 Service Unavailable", PLAN_LIMIT),
    ] {
        let mut talk = agent(command);
        say(&mut talk, "fix the build");
        fail_with(&mut talk, -32603, message, Some(data.clone()));
        let told = talk.heard();
        let (_, words) = the_end(&told);
        assert_eq!(words, told_as(Some(lead), who, message), "{data}");
    }
}

#[test]
fn a_failure_with_no_kind_is_told_by_its_words_as_it_was() {
    for (command, data, message) in [
        (&CLAUDE[..], None, "429 Too many requests"),
        (&CLAUDE[..], Some(json!({"errorKind": "unknown"})), "529 overloaded_error: Overloaded"),
        (&CODEX[..], Some(json!({"codexErrorInfo": "other"})), "model_not_found"),
        (&OMP[..], Some(json!({"httpStatus": null})), "Internal error"),
        (&["cursor-agent", "acp"][..], Some(json!({"errorKind": "rate_limit"})), "Request timed out"),
    ] {
        let mut talk = agent(command);
        say(&mut talk, "fix the build");
        fail_with(&mut talk, -32603, message, data.clone());
        let told = talk.heard();
        let (how, words) = the_end(&told);
        assert_eq!(how, chat::How::Failed, "{message}");
        assert_eq!(words, format!("it failed: {message}"), "{message}: {data:?}");
    }
}

#[test]
fn the_state_that_the_kind_says_is_the_state_that_a_thread_shows_whatever_the_words_are() {
    use crate::thread_states::{Action, LimitKind, plain_error, words};
    let cases = [
        (&CLAUDE[..], json!({"errorKind": "authentication_failed"}), words::NOT_SIGNED_IN.to_string(), Some(Action::SignIn)),
        (&CLAUDE[..], json!({"errorKind": "billing_error"}), words::limit(LimitKind::Plan, None), Some(Action::TryAgain)),
        (&CLAUDE[..], json!({"errorKind": "rate_limit"}), words::limit(LimitKind::Rate, None), Some(Action::TryAgain)),
        (&CLAUDE[..], json!({"errorKind": "model_not_found"}), words::MODEL_NOT_AVAILABLE.to_string(), Some(Action::SwitchModel)),
        (&CLAUDE[..], json!({"errorKind": "overloaded"}), words::SERVICE_BUSY.to_string(), Some(Action::TryAgain)),
        (&CODEX[..], json!({"codexErrorInfo": {"httpConnectionFailed": {"httpStatusCode": null}}}), words::CONNECTION_LOST.to_string(), Some(Action::TryAgain)),
        (&CODEX[..], json!({"codexErrorInfo": "unauthorized"}), words::NOT_SIGNED_IN.to_string(), Some(Action::SignIn)),
        (&OMP[..], json!({"httpStatus": 429}), words::limit(LimitKind::Rate, None), Some(Action::TryAgain)),
        (&OMP[..], json!({"httpStatus": 401}), words::NOT_SIGNED_IN.to_string(), Some(Action::SignIn)),
    ];
    for (command, data, line, action) in cases {
        let (_, said_words) = failed_by(command, data.clone());
        let plain = plain_error(&said_words);
        assert_eq!((plain.line.as_str(), plain.action.clone()), (line.as_str(), action), "{data}: {said_words:?}");
    }
}

/// The page that an edge network puts in front of the service when it blocks a request, as Claude Code words it: with the code and the kind of a sign-in that failed.
const EDGE_PAGE: &str = "Failed to authenticate. API Error: 403 Attention Required! | Cloudflare";

#[test]
fn the_block_page_of_an_edge_network_is_not_told_as_a_sign_in_whatever_the_agent_calls_it() {
    use crate::thread_states::{Action, plain_error};
    let sign_in_failed = || Some(json!({"errorKind": "authentication_failed"}));
    let mut talk = agent(&CLAUDE);
    say(&mut talk, "fix the build");
    fail_with(&mut talk, -32000, EDGE_PAGE, sign_in_failed());
    let (how, said_words) = the_end(&talk.heard());
    assert_eq!(how, chat::How::Failed);
    assert_eq!(said_words, told_as(None, "Claude Code", EDGE_PAGE), "no lead of a sign-in in front of the page");
    let plain = plain_error(&said_words);
    assert_eq!(plain.action, Some(Action::TryAgain), "a sign-in would change nothing: {said_words}");
    // The same words with no mark of an edge are the person's login that the agent says they are.
    let plain_403 = "Failed to authenticate. API Error: 403 Forbidden";
    let mut talk = agent(&CLAUDE);
    say(&mut talk, "fix the build");
    fail_with(&mut talk, -32000, plain_403, sign_in_failed());
    let (_, said_words) = the_end(&talk.heard());
    assert_eq!(said_words, told_as(Some(NOT_SIGNED_IN), "Claude Code", plain_403));
    assert_eq!(plain_error(&said_words).action, Some(Action::SignIn), "{said_words}");
}

/// An engine of the agent's card that sends a turn that failed in a way that may pass again, with the wait that the window is told of.
fn retrying(command: &[&str]) -> Talk {
    let mut talk = Talk::new(Options { command: command.iter().map(|word| word.to_string()).collect(), ..chatty() });
    talk.engine.tries_again_by(|| true, None);
    talk.up();
    talk.heard();
    talk
}

/// The tries that a window was told: the one that waits, the count it is of, and the seconds left.
fn tries_told(told: &[chat::Event]) -> Vec<(u32, u32, Option<u64>)> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Retrying { attempt, of, left } => Some((*attempt, *of, *left)),
            _ => None,
        })
        .collect()
}

#[test]
fn a_failure_whose_kind_says_the_service_failed_is_sent_again_though_its_words_are_in_no_table() {
    let cases: [(&[&str], Value); 6] = [
        (&CLAUDE, json!({"errorKind": "overloaded"})),
        (&CLAUDE, json!({"errorKind": "server_error"})),
        (&CODEX, json!({"codexErrorInfo": "serverOverloaded"})),
        (&CODEX, json!({"codexErrorInfo": {"httpConnectionFailed": {"httpStatusCode": null}}})),
        (&OMP, json!({"httpStatus": 503})),
        (&OMP, json!({"httpStatus": 529})),
    ];
    for (command, data) in cases {
        let mut talk = retrying(command);
        say(&mut talk, "fix the build");
        talk.heard();
        fail_with(&mut talk, -32603, REWORDED, Some(data.clone()));
        let told = talk.heard();
        // MENDED to the new fact: the first wait is 8 s moved by up to a fifth either way for the Thread's session (`retry::spread`), told in whole seconds: 7 to 10.
        assert!(matches!(tries_told(&told).as_slice(), [(1, 3, Some(7..=10))]), "{data}: {told:?}");
        assert!(!told.iter().any(|event| matches!(event, chat::Event::Done { .. })), "{data}: the turn waits, it is not over: {told:?}");
    }
}

#[test]
fn a_failure_whose_kind_says_it_is_never_to_be_asked_again_is_not_sent_again_whatever_its_words_say() {
    let cases: [(&[&str], Value, &str); 8] = [
        (&CLAUDE, json!({"errorKind": "rate_limit"}), "529 overloaded_error: slow down"),
        (&CLAUDE, json!({"errorKind": "billing_error"}), "503 Service Unavailable"),
        (&CLAUDE, json!({"errorKind": "authentication_failed"}), "Request timed out"),
        (&CLAUDE, json!({"errorKind": "model_not_found"}), "Connection reset by peer (ECONNRESET)"),
        (&CLAUDE, json!({"errorKind": "invalid_request"}), "502 Bad Gateway"),
        (&CODEX, json!({"codexErrorInfo": "usageLimitExceeded"}), "529 overloaded_error: Overloaded"),
        (&CODEX, json!({"codexErrorInfo": "badRequest"}), "500 Internal Server Error"),
        (&OMP, json!({"httpStatus": 429}), "503 Service Unavailable"),
    ];
    for (command, data, message) in cases {
        let mut talk = retrying(command);
        say(&mut talk, "fix the build");
        talk.heard();
        fail_with(&mut talk, -32603, message, Some(data.clone()));
        let told = talk.heard();
        assert!(tries_told(&told).is_empty(), "{data}: {message}: {told:?}");
        assert_eq!(the_end(&told).0, chat::How::Failed, "{data}: {message}");
    }
}

#[test]
fn the_block_page_of_an_edge_network_is_sent_again_though_the_agent_calls_it_a_sign_in_that_failed() {
    let sign_in_failed = || Some(json!({"errorKind": "authentication_failed"}));
    let mut talk = retrying(&CLAUDE);
    say(&mut talk, "fix the build");
    talk.heard();
    fail_with(&mut talk, -32000, EDGE_PAGE, sign_in_failed());
    let told = talk.heard();
    // The first wait is 8 s moved by up to a fifth either way for the Thread's session (`retry::spread`), told in whole seconds: 7 to 10.
    assert!(matches!(tries_told(&told).as_slice(), [(1, 3, Some(7..=10))]), "{told:?}");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Done { .. })), "the turn waits, it is not over: {told:?}");
    // The person's own login, said with the same code and kind, is not asked again.
    for said in ["Failed to authenticate. API Error: 403 Forbidden", "Failed to authenticate. API Error: 401 invalid x-api-key"] {
        let mut talk = retrying(&CLAUDE);
        say(&mut talk, "fix the build");
        talk.heard();
        fail_with(&mut talk, -32000, said, sign_in_failed());
        let told = talk.heard();
        assert!(tries_told(&told).is_empty(), "{said}: {told:?}");
        assert_eq!(the_end(&told).0, chat::How::Failed, "{said}");
    }
}

#[test]
fn a_failure_with_no_kind_is_sent_again_by_its_words_as_it_was() {
    for data in [None, Some(json!({"errorKind": "unknown"})), Some(json!({"codexErrorInfo": "other"}))] {
        let mut talk = retrying(&CLAUDE);
        say(&mut talk, "fix the build");
        talk.heard();
        fail_with(&mut talk, -32603, "529 overloaded_error: Overloaded", data.clone());
        let told = talk.heard();
        // MENDED to the new fact: the first wait is 8 s moved by up to a fifth either way for the Thread's session (`retry::spread`), told in whole seconds: 7 to 10.
        assert!(matches!(tries_told(&told).as_slice(), [(1, 3, Some(7..=10))]), "{data:?}: {told:?}");
    }
}

#[test]
fn the_bridge_of_omp_passes_the_status_that_the_provider_answered_with() {
    use crate::acp::omp_rpc::OmpRpcBridge;
    use crate::acp::wire::{request, Message};
    let prompt = |id: u64| request(id, "session/prompt", json!({"sessionId": "omp-rpc-1", "prompt": [{"type": "text", "text": "fail"}]}));
    let error_of = |to_engine: &[Message]| match to_engine {
        [Message::Response { result: Err(failure), .. }] => failure.clone(),
        other => panic!("one failure: {other:?}"),
    };
    // The structured error of the answer to the prompt.
    let mut bridge = OmpRpcBridge::new();
    let _ = bridge.from_engine(&prompt(11));
    let (_, to_engine) = bridge.from_rpc(
        r#"{"type":"prompt_result","status":"error","error":{"message":"Overloaded","model":"claude-sonnet-4-5","httpStatus":529,"retryable":true}}"#,
    );
    let failure = error_of(&to_engine);
    assert_eq!(failure.message, "Overloaded (claude-sonnet-4-5, HTTP 529, retryable)", "the words stay as they were");
    assert_eq!(failure.data, Some(json!({"httpStatus": 529})));
    // The turn that ended on the message of the assistant that failed.
    let mut bridge = OmpRpcBridge::new();
    let _ = bridge.from_engine(&prompt(12));
    let (_, to_engine) =
        bridge.from_rpc(r#"{"type":"agent_end","messages":[{"role":"assistant","stopReason":"error","errorMessage":"Overloaded","errorStatus":529}]}"#);
    let failure = error_of(&to_engine);
    assert_eq!(failure.message, "Overloaded");
    assert_eq!(failure.data, Some(json!({"httpStatus": 529})));
    // No status, no data: what is not said is not made up.
    let mut bridge = OmpRpcBridge::new();
    let _ = bridge.from_engine(&prompt(13));
    let (_, to_engine) = bridge.from_rpc(r#"{"type":"prompt_result","status":"error","error":"it broke"}"#);
    assert_eq!(error_of(&to_engine).data, None);
}

// ---- t5 (b745): a notice has its level, and the startup lines are taken and told to nobody

/// What pi-acp 0.0.34 says of the startup, in its answer to `session/new` and as ONE plain chunk a moment later (`buildStartupInfo`).
const STARTUP: &str = "pi v0.0.34\n---\n\n## Context\n- /work/AGENTS.md\n\n## Skills\n- /home/me/.pi/agent/skills/review.md\n";

/// The chunk that an extension's notice is, as pi-acp says it: `_meta.piAcp.notify` is an OBJECT with the level.
fn pi_notice(text: &str, level: &str) -> Value {
    json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": text}, "_meta": {"piAcp": {"notify": {"level": level}}}})
}

/// pi, up and ready, whose `session/new` told these startup lines.
fn pi_with_startup(startup: &str) -> Talk {
    let mut talk = Talk::new(Options { command: PI.iter().map(|word| word.to_string()).collect(), ..chatty() });
    talk.engine.tries_again_by(|| false, None);
    talk.up_saying(json!({"_meta": {"piAcp": {"startupInfo": startup}}}));
    talk.heard();
    talk
}

/// b745 made these lines one quiet note, so that they were no longer the first thing pi said. That note is gone on purpose, at the owner's word of
/// 2026-11-15 ("what is this in pi's Thread?"): it was a list of the paths of what pi loaded, in raw Markdown, standing where the first message goes. The
/// lines are still taken, so that they are never the first answer text and a second copy of the same words is no startup line, and nothing tells them:
/// a new pi Thread starts with no note.
#[test]
fn pis_startup_lines_are_told_to_nobody_and_are_not_the_first_thing_pi_said() {
    let mut talk = pi_with_startup(STARTUP);
    talk.update(said(STARTUP));
    let told = talk.heard();
    assert!(notes_told(&told).is_empty(), "no note in the Thread: {told:?}");
    assert_eq!(answer_told(&told), "", "and not the first answer: {told:?}");
    assert!(!talk.plain().contains("pi v0.0.34"), "and no line on the plain screen either: {:?}", talk.plain());
    // The same words again are no startup lines: they were taken once.
    talk.update(said(STARTUP));
    let told = talk.heard();
    assert!(notes_told(&told).is_empty(), "{told:?}");
    assert_eq!(answer_told(&told), STARTUP, "{told:?}");
}

#[test]
fn a_chunk_before_the_first_turn_that_is_not_the_startup_lines_is_what_pi_said() {
    let mut talk = pi_with_startup(STARTUP);
    talk.update(said("pi v0.0.34 is here"));
    let told = talk.heard();
    assert_eq!(answer_told(&told), "pi v0.0.34 is here", "{told:?}");
    assert!(notes_told(&told).is_empty(), "{told:?}");
    // And where pi told no startup lines, every chunk is what it said.
    let mut talk = agent(&PI);
    talk.update(said(STARTUP));
    let told = talk.heard();
    assert_eq!(answer_told(&told), STARTUP, "{told:?}");
}

#[test]
fn another_agents_chunk_that_is_pis_startup_lines_is_its_answer() {
    let mut talk = Talk::new(Options { command: CLAUDE.iter().map(|word| word.to_string()).collect(), ..chatty() });
    talk.up_saying(json!({"_meta": {"piAcp": {"startupInfo": STARTUP}}}));
    talk.heard();
    talk.update(said(STARTUP));
    let told = talk.heard();
    assert_eq!(answer_told(&told), STARTUP, "{told:?}");
    assert!(notes_told(&told).is_empty(), "{told:?}");
}

#[test]
fn an_extensions_notice_has_its_level_as_pi_says_it_before_a_turn_and_in_one() {
    for in_turn in [false, true] {
        for (level, red) in [("error", true), ("fatal", true), ("warning", false), ("info", false)] {
            let mut talk = agent(&PI);
            if in_turn {
                say(&mut talk, "fix the build");
            }
            talk.heard();
            talk.update(pi_notice("pi-git: could not reach the remote", level));
            let told = talk.heard();
            assert_eq!(notes_told(&told), [("pi-git: could not reach the remote".to_string(), red)], "{level} in a turn {in_turn}: {told:?}");
            assert_eq!(answer_told(&told), "", "{level} in a turn {in_turn}: {told:?}");
        }
    }
}

#[test]
fn the_old_form_of_the_notice_that_is_a_string_is_read_as_before() {
    let mut talk = agent(&PI);
    talk.update(json!({
        "sessionUpdate": "agent_message_chunk",
        "content": {"type": "text", "text": "Extension failed"},
        "_meta": {"piAcp": {"notify": "error"}}
    }));
    let told = talk.heard();
    assert_eq!(notes_told(&told), [("Extension failed".to_string(), true)], "{told:?}");
}

#[test]
fn omps_notice_goes_on_as_a_notice_with_its_level_and_not_as_a_thought() {
    use crate::acp::omp_rpc::{RpcStdoutFrame, parse_stdout_frame, translate_event_to_acp};
    use crate::acp::wire::Message;
    for (kind, level, red) in [("error", "error", true), ("warning", "warning", false), ("info", "info", false)] {
        let frame = format!(r#"{{"type":"extension_ui_request","id":"n1","method":"notify","message":"Plugin x failed","notifyType":"{kind}"}}"#);
        let Some(RpcStdoutFrame::Event(event)) = parse_stdout_frame(&frame) else { panic!("{frame}") };
        let sent = translate_event_to_acp("s1", &event, 1);
        let [Message::Notice { method, params }] = sent.as_slice() else { panic!("one update: {sent:?}") };
        assert_eq!(method, "session/update");
        assert_eq!(params["update"]["sessionUpdate"], "notice", "{kind}");
        assert_eq!(params["update"]["level"], level, "{kind}");
        assert_eq!(params["update"]["message"], "Plugin x failed", "{kind}");
        // The engine tells a window one note, and it is red for an error alone.
        let mut talk = agent(&OMP);
        say(&mut talk, "go");
        talk.heard();
        talk.update(params["update"].clone());
        let told = talk.heard();
        assert_eq!(notes_told(&told), [("Plugin x failed".to_string(), red)], "{kind}: {told:?}");
    }
    // A notice with no type is the plain kind, and what is only a status stays a thought of the line.
    let frame = r#"{"type":"extension_ui_request","id":"n2","method":"notify","message":"Saved"}"#;
    let Some(RpcStdoutFrame::Event(event)) = parse_stdout_frame(frame) else { panic!("{frame}") };
    let sent = translate_event_to_acp("s1", &event, 1);
    let [Message::Notice { params, .. }] = sent.as_slice() else { panic!("{sent:?}") };
    assert_eq!((params["update"]["sessionUpdate"].as_str(), params["update"]["level"].as_str()), (Some("notice"), Some("info")));
    let frame = r#"{"type":"extension_ui_request","id":"n3","method":"setStatus","statusKey":"lsp","statusText":"ready"}"#;
    let Some(RpcStdoutFrame::Event(event)) = parse_stdout_frame(frame) else { panic!("{frame}") };
    let sent = translate_event_to_acp("s1", &event, 1);
    let [Message::Notice { params, .. }] = sent.as_slice() else { panic!("{sent:?}") };
    assert_eq!(params["update"]["sessionUpdate"], "agent_thought_chunk");
}

// ---- t6 (b743): a question that the agent took back

/// The agent withdraws the request that it made, as ACP's own `$/cancel_request` says it (Codex's SDK sends it after a time or a cancel).
fn withdraws(talk: &mut Talk, id: u64) {
    talk.hears(json!({"jsonrpc": "2.0", "method": "$/cancel_request", "params": {"requestId": id}}));
}

/// A turn in which Codex asks a permission, and the question that a window was told of it.
fn asked_by_codex(id: u64) -> (Talk, u64) {
    let mut talk = agent(&CODEX);
    say(&mut talk, "fix the build");
    talk.update(call("t1", "Run the tests", "execute", "pending"));
    talk.hears(permission_request(id, "t1", &ALLOW_OR_NOT));
    let told = talk.heard();
    let (ask, ..) = ask_of(&told);
    (talk, ask)
}

#[test]
fn a_question_that_the_agent_withdrew_is_taken_off_the_screen_and_answered_as_cancelled() {
    let (mut talk, ask) = asked_by_codex(7);
    assert!(!talk.asks_is_empty());
    let sent = talk.sent.len();
    withdraws(&mut talk, 7);
    let told = talk.heard();
    assert!(talk.asks_is_empty(), "the question is gone: {told:?}");
    assert!(told.contains(&chat::Event::Answered { id: ask, label: None, ok: false }), "the window is told that it is no longer asked: {told:?}");
    assert_eq!(talk.sent.len(), sent + 1, "the agent is answered once: {:?}", &talk.sent[sent..]);
    let reply = talk.sent.last().unwrap();
    assert_eq!((&reply["id"], reply["error"]["code"].as_i64()), (&json!(7), Some(-32800)), "{reply}");
    assert!(reply.get("result").is_none(), "it is the cancelled answer, and not a choice: {reply}");
    // The turn goes on: the rail says it works.
    assert_eq!(talk.told.last().and_then(|rail| rail.state), Some(AgentState::Working), "{:?}", talk.told.last());
}

#[test]
fn a_question_that_waits_behind_another_is_taken_back_without_moving_the_one_in_front() {
    let (mut talk, first) = asked_by_codex(7);
    talk.hears(permission_request(8, "t1", &ALLOW_OR_NOT));
    talk.heard();
    assert_eq!(talk.engine.asks.len(), 2);
    let sent = talk.sent.len();
    withdraws(&mut talk, 8);
    let told = talk.heard();
    assert_eq!(talk.engine.asks.len(), 1, "{told:?}");
    assert_eq!(talk.sent[sent]["id"], 8);
    assert_eq!(talk.sent[sent]["error"]["code"], -32800);
    assert_eq!(talk.sent.len(), sent + 1, "{:?}", &talk.sent[sent..]);
    // The one in front is still the one that is asked, and is answered as a person answers it.
    talk.types(b"\r");
    let reply = talk.sent.last().unwrap();
    assert_eq!(reply["id"], 7, "{reply}");
    assert!(reply.get("result").is_some(), "{reply}");
    let _ = first;
}

#[test]
fn a_question_that_stands_in_front_is_taken_back_and_the_next_is_asked() {
    let (mut talk, first) = asked_by_codex(7);
    // What a window is told of a question that comes behind is the one in front again, with the count: its id is the first one's.
    talk.hears(permission_request(8, "t1", &ALLOW_OR_NOT));
    talk.heard();
    withdraws(&mut talk, 7);
    let told = talk.heard();
    assert_eq!(talk.engine.asks.len(), 1, "{told:?}");
    assert!(told.contains(&chat::Event::Answered { id: first, label: None, ok: false }), "{told:?}");
    let (now, ..) = ask_of(&told);
    assert_ne!(now, first, "the question that was behind is asked now: {told:?}");
    // It is the one that a person's answer goes to.
    talk.types(b"\r");
    let reply = talk.sent.last().unwrap();
    assert_eq!(reply["id"], 8, "{reply}");
}

#[test]
fn a_request_that_nothing_waits_on_is_withdrawn_for_nothing() {
    let (mut talk, _) = asked_by_codex(7);
    let sent = talk.sent.len();
    withdraws(&mut talk, 99);
    let told = talk.heard();
    assert_eq!(talk.engine.asks.len(), 1, "{told:?}");
    assert_eq!(talk.sent.len(), sent, "nothing is said to the agent: {:?}", &talk.sent[sent..]);
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Answered { .. })), "{told:?}");
    // A withdrawal with no request in it is no withdrawal.
    talk.hears(json!({"jsonrpc": "2.0", "method": "$/cancel_request", "params": {}}));
    assert_eq!(talk.engine.asks.len(), 1);
}

#[test]
fn omp_taking_its_dialog_back_reaches_the_engine_as_a_withdrawn_request_and_the_question_goes() {
    use crate::acp::omp_rpc::OmpRpcBridge;
    use crate::acp::wire::Message;
    let mut bridge = OmpRpcBridge::new();
    let (_, to_engine) = bridge.from_rpc(r#"{"type":"extension_ui_request","id":"u1","method":"select","title":"Pick one","options":["a","b"]}"#);
    let [asked] = to_engine.as_slice() else { panic!("the dialog is one request: {to_engine:?}") };
    let Message::Request { id, .. } = asked else { panic!("{asked:?}") };
    let id = id.clone();
    assert_eq!(bridge.pending_elicit_count(), 1);

    let mut talk = agent(&OMP);
    say(&mut talk, "go");
    talk.heard();
    talk.ev(Ev::Agent(asked.clone()));
    assert_eq!(talk.engine.asks.len(), 1, "omp's dialog is asked");

    let (to_rpc, to_engine) = bridge.from_rpc(r#"{"type":"extension_ui_request","id":"c1","method":"cancel","targetId":"u1"}"#);
    assert_eq!(bridge.pending_elicit_count(), 0, "the bridge forgets it");
    assert!(to_rpc.is_empty(), "{to_rpc:?}");
    let [Message::Notice { method, params }] = to_engine.as_slice() else { panic!("the engine is told once: {to_engine:?}") };
    assert_eq!(method, "$/cancel_request");
    assert_eq!(params["requestId"], id);

    let sent = talk.sent.len();
    talk.ev(Ev::Agent(to_engine[0].clone()));
    assert!(talk.asks_is_empty(), "the engine takes the question off");
    assert_eq!(talk.sent.len(), sent + 1, "{:?}", &talk.sent[sent..]);
    // What the engine answers to a request that the bridge has forgotten is not sent on to omp as the person's choice.
    let answer = talk.sent[sent].to_string();
    let (to_rpc, _) = bridge.from_engine(&answer);
    assert!(to_rpc.is_empty(), "{to_rpc:?}");
}
