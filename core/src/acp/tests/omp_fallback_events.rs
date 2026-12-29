//! Ten events of omp's own protocol that the bridge dropped with no word (fix185 t4, b744). omp 18.6.1 names them in its wire table, the
//! decoder read none of them, so each went to the engine as the agent's talk, was kept for the end of a run that went wrong and was shown
//! there as omp's raw JSON. Now they are read. Four have words, because a person watching the Thread would otherwise see something change
//! with no reason: the model that took the place of one that failed, the answer that a rule of omp's cut, the list of todos that omp
//! cleared, and an IRC message (b1541, `omp_helper_card.rs`). The other six are read and say nothing. `advisor_cost_changed` stays unread on purpose (`omp_unworded_events.rs`).

use super::*;
use crate::acp::omp_rpc::{OmpRpcBridge, RpcEvent, RpcStdoutFrame, parse_stdout_frame, translate_event_to_acp, translate_event_to_chat};
use crate::acp::wire::Message;

const FALLBACK: &str = r#"{"type":"retry_fallback_applied","from":"anthropic/claude-sonnet-4-5","to":"openai/gpt-5","role":"default","reason":"overloaded_error"}"#;
const SUCCEEDED: &str = r#"{"type":"retry_fallback_succeeded","model":"openai/gpt-5","role":"default"}"#;
const TTSR: &str = r#"{"type":"ttsr_triggered","rules":[{"name":"ts-no-local-is-record","path":"/home/me/.omp/rules/records.md","content":"Use the shared guards."}]}"#;
const REMINDER: &str = r#"{"type":"todo_reminder","todos":[{"content":"Write the parser","status":"pending"}],"attempt":1,"maxAttempts":3}"#;
const CLEARED: &str = r#"{"type":"todo_auto_clear"}"#;
/// The frame as omp's own source makes it (`irc-bridge.ts`, as the study of its Agent Hub read it; hand-made, no real omp ran): the `customType` of a message that
/// reaches the agent is `irc:incoming` and its words are `details.message`. This test used to say `irc`, which omp never sends; the words of it are pinned in `omp_helper_card.rs`.
const IRC: &str = r#"{"type":"irc_message","message":{"role":"custom","customType":"irc:incoming","content":"<irc>hello from a peer</irc>","display":true,"timestamp":1,"details":{"from":"peer","message":"hello from a peer"}}}"#;
const WARNINGS: &str = r#"{"type":"config_warnings_changed"}"#;
const WARM_START: &str = r#"{"type":"cache_warming_start","phase":"idle","provider":"anthropic","model":"claude-sonnet-4-5"}"#;
const WARM_END: &str = r#"{"type":"cache_warming_end","phase":"idle","provider":"anthropic","model":"claude-sonnet-4-5","outcome":"hit","warmingStopReason":"idle"}"#;
const YIELDED: &str = r#"{"type":"advisor_yielded"}"#;

/// The six that are read and say nothing (a seventh, `irc_message`, has words since `b1541`).
const SILENT: [(&str, &str); 6] = [
    ("retry_fallback_succeeded", SUCCEEDED),
    ("todo_reminder", REMINDER),
    ("config_warnings_changed", WARNINGS),
    ("cache_warming_start", WARM_START),
    ("cache_warming_end", WARM_END),
    ("advisor_yielded", YIELDED),
];

fn event(line: &str) -> RpcEvent {
    match parse_stdout_frame(line) {
        Some(RpcStdoutFrame::Event(event)) => event,
        other => panic!("{line} is an event of omp's and is read, not {other:?}"),
    }
}

/// What the bridge says to the engine of one line of omp's: the update of each notice, and what it sends back to omp.
fn bridged(line: &str) -> (Vec<String>, Vec<Value>) {
    let (to_omp, to_engine) = OmpRpcBridge::new().from_rpc(line);
    let updates = to_engine
        .into_iter()
        .map(|message| match message {
            Message::Notice { method, params } => {
                assert_eq!(method, "session/update", "{line}");
                params["update"].clone()
            }
            other => panic!("{line}: a notice was wanted, not {other:?}"),
        })
        .collect();
    (to_omp, updates)
}

fn notice(level: &str, message: &str) -> Value {
    json!({"sessionUpdate": "notice", "level": level, "message": message})
}

/// The notes that the window was told, in order, by whether they are an error.
fn notes(told: &[chat::Event]) -> Vec<(String, bool)> {
    told.iter().filter_map(|event| match event { chat::Event::Note { text, bad } => Some((text.clone(), *bad)), _ => None }).collect()
}

/// A Thread that is up, told what the bridge said of a line.
fn told_by(talk: &mut Talk, line: &str) -> Vec<chat::Event> {
    for update in bridged(line).1 {
        talk.update(update);
    }
    talk.heard()
}

fn up() -> Talk {
    let mut talk = Talk::new(chatty());
    talk.up();
    talk.heard();
    talk
}

#[test]
fn the_ten_events_are_read_and_the_eleventh_is_not() {
    for line in [FALLBACK, SUCCEEDED, TTSR, REMINDER, CLEARED, IRC, WARNINGS, WARM_START, WARM_END, YIELDED] {
        assert!(matches!(parse_stdout_frame(line), Some(RpcStdoutFrame::Event(_))), "{line} is read by the decoder");
    }
    assert!(parse_stdout_frame(r#"{"type":"advisor_cost_changed","cost":0.002,"currency":"USD"}"#).is_none(), "the one that has no words stays unread");
}

#[test]
fn a_model_that_takes_the_place_of_one_that_failed_is_said_with_both_names_and_the_reason() {
    let (to_omp, updates) = bridged(FALLBACK);
    assert!(to_omp.is_empty(), "nothing is asked of omp: {to_omp:?}");
    assert_eq!(updates, [notice("warning", "Using openai/gpt-5 in place of anthropic/claude-sonnet-4-5: overloaded_error")]);
    // The Thread's own translation of the same event has the same words, and a fallback is no fault: the note is not red.
    assert_eq!(
        translate_event_to_chat(&event(FALLBACK), 1),
        [chat::Event::Note { text: "Using openai/gpt-5 in place of anthropic/claude-sonnet-4-5: overloaded_error".into(), bad: false }]
    );
    assert_eq!(translate_event_to_acp("s1", &event(FALLBACK), 1).len(), 1);
}

#[test]
fn the_model_of_another_role_says_the_role_and_a_fallback_with_no_reason_says_no_colon() {
    let plan = r#"{"type":"retry_fallback_applied","from":"a/big","to":"b/small","role":"plan"}"#;
    assert_eq!(bridged(plan).1, [notice("warning", "Using b/small in place of a/big for the plan role")]);
    // No model that it came from: the words say what omp has now and nothing else.
    let unknown = r#"{"type":"retry_fallback_applied","from":"","to":"b/small","role":"default","reason":"rate limit"}"#;
    assert_eq!(bridged(unknown).1, [notice("warning", "Using b/small as a fallback: rate limit")]);
    // No model to go to: there is nothing to say.
    let nothing = r#"{"type":"retry_fallback_applied","from":"a/big","to":"","role":"default"}"#;
    assert!(bridged(nothing).1.is_empty());
    assert!(translate_event_to_chat(&event(nothing), 1).is_empty());
}

#[test]
fn what_omp_names_is_one_line_without_what_turns_it_round_and_is_cut_whole() {
    let hostile = format!(
        r#"{{"type":"retry_fallback_applied","from":"a/\u202eevil\u2066","to":"b/\u0007bell\nsecond","role":"default","reason":"{}"}}"#,
        "word ".repeat(80)
    );
    let [update] = <[Value; 1]>::try_from(bridged(&hostile).1).expect("one notice");
    let said = update["message"].as_str().expect("words");
    assert!(!said.chars().any(|c| crate::wire::is_turning(c) || (c.is_control() && c != ' ')), "{said:?}");
    assert!(said.starts_with("Using b/ bell second in place of a/evil: word word"), "{said:?}");
    assert!(said.chars().count() < 260 && said.ends_with('\u{2026}'), "the reason is cut with a mark that it was: {said:?}");
    // The names of the rules are cleaned and cut too, and not more than three are named.
    let rules = r#"{"type":"ttsr_triggered","rules":[{"name":"one\u202e"},{"name":"two"},{"name":"three"},{"name":"four"},{"name":5},{}]}"#;
    let [update] = <[Value; 1]>::try_from(bridged(rules).1).expect("one notice");
    let said = update["message"].as_str().expect("words");
    assert!(said.contains("one, two, three") && !said.contains("four") && !said.chars().any(crate::wire::is_turning), "{said:?}");
}

#[test]
fn an_answer_that_a_rule_cut_is_said_with_the_names_of_the_rules() {
    let (to_omp, updates) = bridged(TTSR);
    assert!(to_omp.is_empty(), "{to_omp:?}");
    assert_eq!(
        updates,
        [notice("info", "A rule matched the answer: ts-no-local-is-record. omp may cut the answer short and write it again.")]
    );
    // A rule with no name, and an event with no rules, say what is known.
    for line in [r#"{"type":"ttsr_triggered","rules":[{"path":"/x.md"}]}"#, r#"{"type":"ttsr_triggered","rules":[]}"#, r#"{"type":"ttsr_triggered"}"#] {
        assert_eq!(bridged(line).1, [notice("info", "A rule matched the answer. omp may cut the answer short and write it again.")], "{line}");
    }
    assert_eq!(
        translate_event_to_chat(&event(TTSR), 1),
        [chat::Event::Note {
            text: "A rule matched the answer: ts-no-local-is-record. omp may cut the answer short and write it again.".into(),
            bad: false
        }]
    );
}

#[test]
fn the_list_that_omp_cleared_is_cleared_in_the_window_and_said() {
    let (to_omp, updates) = bridged(CLEARED);
    assert!(to_omp.is_empty(), "{to_omp:?}");
    assert_eq!(updates, [json!({"sessionUpdate": "todo_auto_clear"}), notice("info", "The todo list was cleared.")]);
    // The Thread's own translation clears the list first and says why after it.
    assert_eq!(
        translate_event_to_chat(&event(CLEARED), 1),
        [chat::Event::Todos { phases: Vec::new() }, chat::Event::Note { text: "The todo list was cleared.".into(), bad: false }]
    );

    let mut talk = up();
    talk.update(json!({"sessionUpdate": "todo_state", "todos": [{"content": "Step one", "status": "in_progress"}]}));
    let mut log = chat::ChatLog::default();
    for event in talk.heard() {
        log.apply(event);
    }
    assert_eq!(log.todos.len(), 1, "the list is shown first");
    let told = told_by(&mut talk, CLEARED);
    assert_eq!(notes(&told), [("The todo list was cleared.".to_string(), false)], "{told:?}");
    for event in told {
        log.apply(event);
    }
    assert!(log.todos.is_empty(), "the list is gone from the window");
}

#[test]
fn the_notes_reach_a_thread_as_notes_and_a_fallback_is_no_error() {
    let mut talk = up();
    assert_eq!(
        notes(&told_by(&mut talk, FALLBACK)),
        [("Using openai/gpt-5 in place of anthropic/claude-sonnet-4-5: overloaded_error".to_string(), false)]
    );
    assert_eq!(
        notes(&told_by(&mut talk, TTSR)),
        [("A rule matched the answer: ts-no-local-is-record. omp may cut the answer short and write it again.".to_string(), false)]
    );
}

#[test]
fn the_six_that_have_no_words_are_read_and_say_nothing_to_anyone() {
    for (name, line) in SILENT {
        let (to_omp, updates) = bridged(line);
        assert!(to_omp.is_empty() && updates.is_empty(), "{name} is read, and nothing is sent or said of it: {to_omp:?} {updates:?}");
        let event = event(line);
        assert!(translate_event_to_chat(&event, 1).is_empty() && translate_event_to_acp("s1", &event, 1).is_empty(), "{name}");
    }
}

#[test]
fn a_decoded_event_is_no_more_the_agents_raw_talk_in_a_failure() {
    // Before: each of the ten went to the engine as talk (`cli.rs`), and a run that went wrong showed its JSON as what omp had printed. A line that
    // the decoder reads is not talk, so what is left of the line in a failure is the lines that nobody read.
    for line in [FALLBACK, SUCCEEDED, TTSR, REMINDER, CLEARED, IRC, WARNINGS, WARM_START, WARM_END, YIELDED] {
        assert!(parse_stdout_frame(line).is_some(), "{line} would be talk");
    }
    // A line of the same name that is not made as omp makes it is still not read, and is shown as it was.
    for line in [r#"{"type":"ttsr_triggered","rules":"x"}"#, r#"{"type":"retry_fallback_applied","from":5,"to":"b"}"#] {
        assert!(parse_stdout_frame(line).is_none(), "{line}");
    }
}
