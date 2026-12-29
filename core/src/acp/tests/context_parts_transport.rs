//! Which words of an agent are read as the parts of its context, by the agent and by the road they come on. Claude Code's answer to `/context` is the agent's message of the turn that began with the command.
//! omp's RPC mode, which a Thread runs first, says a command's output as an event (`command_output`) that the bridge tells as a finished call of the kind of a command; omp's own ACP, which a Thread
//! runs where that mode could not answer, says it as the agent's message (`#emitCommandOutput` of omp's `acp-agent.ts`). Each is read only in its own form and only for the turn that began with the
//! command: the other agent's words, another turn's and a reply that came after the person went on are no parts. Nothing is asked for it. The shapes are the ones the agents write, with made-up
//! counts; no agent runs.

use super::*;
use crate::acp::omp_rpc::{RpcStdoutFrame, parse_stdout_frame, translate_event_to_acp};
use crate::acp::wire::Message;
use crate::chat::parts::{Fresh, Snapshot, Source};

const CLAUDE: &str = "npx -y @agentclientprotocol/claude-agent-acp";

/// The answer of Claude Code to `/context`, with made-up counts that add up to what is used.
const ANSWER: &str = "## Context Usage\n\n**Model:** claude-sonnet-4-5  \n**Tokens:** 40.2k / 200.0k (20%)\n\n### Estimated usage by category\n\n\
| Category | Tokens | Percentage |\n|----------|--------|------------|\n\
| System prompt | 2.7k | 1.3% |\n| System tools | 16.8k | 8.4% |\n| Messages | 20.7k | 10.4% |\n\
| Free space | 126.8k | 63.4% |\n| Autocompact buffer | 33.0k | 16.5% |\n";

/// A bar as omp draws it for `tokens` of `window`: twenty-four cells in brackets and the share of the window after them.
fn bar(tokens: u64, window: u64) -> String {
    let fraction = (tokens as f64 / window as f64).clamp(0.0, 1.0);
    let filled = (fraction * 24.0).round() as usize;
    format!("[{}{}] {}%", "\u{2588}".repeat(filled), "\u{2591}".repeat(24 - filled), (fraction * 100.0).round() as u64)
}

/// The report of omp's `/context` as it writes it, with made-up counts: the header, a line for each category, the reserve and the free room.
fn omp_report() -> String {
    let window = 200_000u64;
    let mut text = format!("Context window: {window} tokens (12% used)");
    for (label, tokens) in [("System prompt", 3_000u64), ("System tools", 6_000), ("Messages", 15_000), ("Auto-compact buf", 30_000), ("Free", 146_000)] {
        text.push_str(&format!("\n  {label:<16} {}  {tokens} tokens", bar(tokens, window)));
    }
    text
}

/// A Thread of an agent whose program is `program`, begun with the words `first`.
fn begun_with(program: &str, first: &str) -> Talk {
    let command = program.split_whitespace().map(str::to_string).collect();
    let mut talk = Talk::new(Options { command, prompt: Some(first.into()), ..chatty() });
    talk.up();
    talk.heard();
    talk
}

/// A Thread that runs omp's own ACP, the road that omp's RPC mode falls back to.
fn omp_acp() -> Talk {
    let mut talk = Talk::new(Options { name: Some("omp".into()), ..chatty() });
    talk.up();
    talk.heard();
    talk
}

/// The person types `text` in the Thread.
fn type_in(talk: &mut Talk, text: &str) {
    talk.says(chat::Input::Say { text: text.into(), files: Vec::new() });
    talk.heard();
}

/// The snapshots that the Thread was told, each with whether it was told as one that a turn has outdated.
fn parts_told(events: &[chat::Event]) -> Vec<(Snapshot, bool)> {
    events
        .iter()
        .filter_map(|event| match event {
            chat::Event::ContextParts { parts, older } => Some((parts.clone(), *older)),
            _ => None,
        })
        .collect()
}

/// The update that omp's bridge tells for the frame that omp writes for the output of a command: the frame is parsed as the bridge parses omp's lines, and told as it tells them.
fn bridge_tells(text: &str) -> Value {
    let line = json!({"type": "command_output", "text": text}).to_string();
    let Some(RpcStdoutFrame::Event(event)) = parse_stdout_frame(&line) else { panic!("{line} is an event of omp's") };
    let told = translate_event_to_acp("s1", &event, 0);
    let Some(Message::Notice { params, .. }) = told.into_iter().next() else { panic!("the reply is told as a notice") };
    params["update"].clone()
}

#[test]
fn omp_in_its_own_acp_says_the_report_as_the_agents_message_and_the_thread_is_told_the_parts() {
    let mut talk = omp_acp();
    type_in(&mut talk, "/context");
    let sent = talk.sent.len();
    talk.update(said(&omp_report()));
    let told = talk.heard();
    let parts = parts_told(&told);
    assert_eq!(parts.len(), 1, "{told:?}");
    let (snapshot, older) = &parts[0];
    assert!(!older, "a report that was just given is from now");
    assert_eq!((snapshot.source, snapshot.window, snapshot.free, snapshot.buffer), (Source::OmpContext, Some(200_000), Some(146_000), Some(30_000)));
    assert_eq!(snapshot.categories.iter().map(|category| category.id.as_str()).collect::<Vec<_>>(), ["system_prompt", "tools", "conversation"]);
    assert!(snapshot.basis.who.is_some() && snapshot.at > 0, "it says whose it is and when it was made: {:?}", snapshot.basis);
    assert_eq!(talk.sent.len(), sent, "nothing was asked of omp for it");
}

#[test]
fn omps_rpc_mode_says_the_report_as_a_finished_call_and_not_as_the_agents_message() {
    let mut talk = omp_thread();
    type_in(&mut talk, "/context");
    // The agent's message of the same words is no road that this mode has for a command: a model that quotes a report is no report.
    talk.update(said(&omp_report()));
    assert!(parts_told(&talk.heard()).is_empty(), "words are not the call of the command");
    // The frame that omp writes for the output of a command, as its bridge tells it.
    talk.update(bridge_tells(&omp_report()));
    let told = talk.heard();
    let parts = parts_told(&told);
    assert_eq!(parts.len(), 1, "{told:?}");
    assert_eq!((parts[0].0.source, parts[0].0.window, parts[0].0.total), (Source::OmpContext, Some(200_000), None));
    assert_eq!(parts[0].0.categories.iter().map(|category| category.tokens).collect::<Vec<_>>(), [Some(3_000), Some(6_000), Some(15_000)]);
}

#[test]
fn a_context_answer_split_inside_its_header_is_read_once_when_the_turn_ends() {
    let mut omp = omp_acp();
    type_in(&mut omp, "/context");
    for (mut talk, words, free) in [(omp, omp_report(), 146_000), (begun_with(CLAUDE, "/context"), ANSWER.to_string(), 126_800)] {
        let cut = words.find("category").or_else(|| words.find("window")).unwrap() + 2;
        let sent = prompts_sent(&talk);
        talk.update(said(&words[..cut]));
        talk.update(said(&words[cut..]));
        assert!(parts_told(&talk.heard()).is_empty());
        prompt_ends(&mut talk);
        let parts = parts_told(&talk.heard());
        assert_eq!(parts.len(), 1);
        assert_eq!((parts[0].0.window, parts[0].0.free), (Some(200_000), Some(free)));
        assert_eq!(prompts_sent(&talk), sent, "the table is read from the answer already given");
    }
}

#[test]
fn a_context_answer_never_joins_chunks_from_different_messages() {
    let mut talk = begun_with(CLAUDE, "/context");
    let cut = ANSWER.find("category").unwrap() + 2;
    for (id, words) in [("one", &ANSWER[..cut]), ("two", &ANSWER[cut..])] {
        let mut frame = said(words);
        frame["messageId"] = json!(id);
        talk.update(frame);
    }
    prompt_ends(&mut talk);
    assert!(parts_told(&talk.heard()).is_empty());
}

#[test]
fn each_agent_reads_its_own_words_and_the_words_of_the_other_tell_no_parts() {
    let mut claude = begun_with(CLAUDE, "/context");
    claude.update(said(&omp_report()));
    assert!(parts_told(&claude.heard()).is_empty(), "the report of omp is no answer of Claude Code");
    claude.update(said(ANSWER));
    assert_eq!(parts_told(&claude.heard()).len(), 1, "and its own answer is");

    let mut omp = omp_acp();
    type_in(&mut omp, "/context");
    omp.update(said(ANSWER));
    assert!(parts_told(&omp.heard()).is_empty(), "the answer of Claude Code is no report of omp");
    omp.update(said(&omp_report()));
    assert_eq!(parts_told(&omp.heard()).len(), 1, "and its own report is");
}

#[test]
fn words_that_come_when_the_person_asked_for_nothing_of_the_kind_tell_no_parts() {
    // Another command, and plain words: the reply of the agent is for what was asked.
    let mut omp = omp_acp();
    type_in(&mut omp, "/status");
    omp.update(said(&omp_report()));
    assert!(parts_told(&omp.heard()).is_empty(), "the turn began with another command");
    prompt_ends(&mut omp);
    omp.heard();
    type_in(&mut omp, "what is in my context?");
    omp.update(said(&omp_report()));
    assert!(parts_told(&omp.heard()).is_empty(), "a turn that began with plain words");

    // A reply that comes after the turn of the command is over and the person has gone on: it is a late one.
    let mut claude = begun_with(CLAUDE, "/context");
    prompt_ends(&mut claude);
    claude.heard();
    claude.says(chat::Input::Say { text: "and now something else".into(), files: Vec::new() });
    claude.heard();
    claude.update(said(ANSWER));
    assert!(parts_told(&claude.heard()).is_empty(), "the answer that came after another turn began is not read as the answer of this one");
}

/// What a window that follows the Thread holds, as it folds what it is told.
fn fold(talk: &mut Talk, log: &mut chat::ChatLog) {
    for event in talk.heard() {
        log.apply(event);
    }
}

#[test]
fn totals_that_the_agent_says_after_its_answer_leave_the_parts_in_the_thread() {
    let mut talk = Talk::new(Options { command: CLAUDE.split_whitespace().map(str::to_string).collect(), prompt: Some("/context".into()), ..chatty() });
    let mut log = chat::ChatLog::default();
    talk.up();
    talk.update(said(ANSWER));
    fold(&mut talk, &mut log);
    let given = log.context_parts().cloned().expect("the answer is held by the Thread");
    assert_eq!(given.fresh, Fresh::Current);
    prompt_ends(&mut talk);
    fold(&mut talk, &mut log);
    // The usage of Claude Code's adapter: more, less than the parts add up to, and the nothing that a request says before it has a count.
    for used in [52_000u64, 9_000, 0, 31_000] {
        talk.update(json!({"sessionUpdate": "usage_update", "used": used, "size": 200_000}));
        fold(&mut talk, &mut log);
        let held = log.context_parts().unwrap_or_else(|| panic!("the parts are still held after a total of {used}"));
        assert!(std::sync::Arc::ptr_eq(&held.snapshot, &given.snapshot), "the snapshot that was given, after a total of {used}");
        assert_eq!(held.fresh, Fresh::Current, "a total is no turn: {used}");
    }
    // What a window that comes later is told is the same.
    talk.says(chat::Input::Resend);
    let late = parts_told(&talk.heard());
    assert_eq!(late.len(), 1, "{late:?}");
    assert_eq!((late[0].0.at, late[0].1), (given.snapshot.at, false));
}
