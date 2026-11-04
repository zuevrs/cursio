//! What a person is told when an agent fails or takes a question back (`fix184`), by the way the failure came: a sentence that is the answer
//! (Cursor Agent), a login that ran out, a turn that retried and gave up (pi), the kind of a failure, a notice that was worded as a thought,
//! a question that was withdrawn. Each is read through the engine as a window hears it, with no real agent: the agent's side is the lines it
//! was seen to send (the adapters' own sources, kept in `.par/ref/fix137_material/adapters/`, and `src/vendors/fixtures/`).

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

// The words of a failure are the window's (`chat_states`), which the headless build has not.
#[cfg(feature = "gui")]
#[test]
fn each_failure_that_cursor_agent_says_as_its_answer_is_told_in_the_state_it_means() {
    use crate::chat_states::{Action, LimitKind, plain_error, words};
    let cases = [
        ("Please sign in to continue", words::NOT_SIGNED_IN.to_string(), Some(Action::SignIn)),
        ("Upgrade your plan to continue", words::limit(LimitKind::Plan, None), Some(Action::TryAgain)),
        ("Add a payment method to continue", words::limit(LimitKind::Plan, None), Some(Action::TryAgain)),
        ("Check your settings to continue", "Check your settings to continue".to_string(), Some(Action::TryAgain)),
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

#[cfg(feature = "gui")]
#[test]
fn a_login_that_ran_out_is_offered_the_way_to_sign_in_and_not_a_bare_sentence() {
    use crate::chat_states::{Action, plain_error, words};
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

#[cfg(feature = "gui")]
#[test]
fn the_turn_that_pi_gave_up_on_is_told_as_one_line_with_try_again() {
    use crate::chat_states::{Action, plain_error};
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
