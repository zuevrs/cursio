//! What the Thread is told of what its context is made of. The ring says a total (`Usage`) and nothing more; Claude Code and omp say the parts only when they are asked `/context`, and then as words.
//! Before this the words stayed words in the Thread and the tray had nothing but the total to draw; now the engine reads the answer to a `/context` that a person gave and tells the Thread a snapshot
//! (`Event::ContextParts`), for the session, the agent and the model it was said for, and tells it again to a window that comes later. Nothing is asked by the engine; any other words, another agent's
//! and an answer that is not the agent's table tell nothing. A table that comes late, into a turn that a later message of the person began or that the agent began by itself, is no answer of that
//! turn: it stays words, and what the Thread held before stays as the older breakdown it is. The shapes are those of the recordings; no agent runs here.

use super::async_tasks::state;
use super::*;
use crate::chat::parts::{Fresh, Snapshot, Source};

const CLAUDE: &str = "npx -y @agentclientprotocol/claude-agent-acp";

/// The answer of Claude Code to `/context`: the line of tokens, the table of categories with the free space and the buffer for compaction in it, and the table of what is in one of them.
const ANSWER: &str = "## Context Usage\n\n**Model:** claude-sonnet-4-5  \n**Tokens:** 40.2k / 200.0k (20%)\n\n### Estimated usage by category\n\n\
| Category | Tokens | Percentage |\n|----------|--------|------------|\n\
| System prompt | 2.7k | 1.3% |\n| System tools | 16.8k | 8.4% |\n| MCP tools | 5.1k | 2.5% |\n| Memory files | 3.0k | 1.5% |\n| Messages | 12.6k | 6.3% |\n\
| Free space | 126.8k | 63.4% |\n| Autocompact buffer | 33.0k | 16.5% |\n\n\
### Memory Files\n\n| Type | Path | Tokens |\n|------|------|--------|\n| Project | /work/app/CLAUDE.md | 2.1k |\n| User | /home/me/.claude/CLAUDE.md | 0.9k |\n";

/// The report of omp to `/context`: the header, a line for each category that has tokens, the reserve and the free room.
const OMP: &str = "Context window: 200000 tokens (23% used)\n\n  System prompt    \u{2588}\u{2588}\u{2591}\u{2591}\u{2591}\u{2591}\u{2591}\u{2591}\u{2591}\u{2591} 6200 tokens\n  System tools     \u{2588}\u{2588}\u{2588}\u{2591}\u{2591}\u{2591}\u{2591}\u{2591}\u{2591}\u{2591} 12400 tokens\n  Messages         \u{2588}\u{2588}\u{2588}\u{2588}\u{2591}\u{2591}\u{2591}\u{2591}\u{2591}\u{2591} 27400 tokens\n  Auto-compact buf \u{2591}\u{2591}\u{2591}\u{2591}\u{2591}\u{2591}\u{2591}\u{2591}\u{2591}\u{2591} 30000 tokens\n  Free             \u{2593}\u{2593}\u{2593}\u{2593}\u{2593}\u{2593}\u{2593}\u{2593}\u{2593}\u{2593} 124000 tokens\n";

/// A later answer of Claude Code to `/context`, made when more had been said: other counts, and three categories where `ANSWER` has five, so that one is never taken for the other.
const LATER: &str = "## Context Usage\n\n**Model:** claude-sonnet-4-5  \n**Tokens:** 43.9k / 200.0k (22%)\n\n### Estimated usage by category\n\n\
| Category | Tokens | Percentage |\n|----------|--------|------------|\n\
| System prompt | 2.7k | 1.3% |\n| System tools | 16.8k | 8.4% |\n| Messages | 24.4k | 12.2% |\n\
| Free space | 123.1k | 61.6% |\n| Autocompact buffer | 33.0k | 16.5% |\n";

/// The task that the adapter of Claude Code says for a cycle of the model's own (a real id is `autonomous-turn-` and a long number).
const CYCLE: &str = "autonomous-turn-S2";

/// The report of omp that was made later: the same lines with other counts, that add up as the first does.
fn omp_later() -> String {
    let later = OMP.replace("27400 tokens", "31200 tokens").replace("(23% used)", "(25% used)").replace("124000 tokens", "120200 tokens");
    assert_ne!(later, OMP, "the premise: a second report with other counts");
    later
}

fn begun_with(program: &str, first: &str) -> Talk {
    let command = program.split_whitespace().map(str::to_string).collect();
    let mut talk = Talk::new(Options { command, prompt: Some(first.into()), ..chatty() });
    talk.up();
    talk.heard();
    talk
}

/// What the Thread was told since it last looked, taken in by the log of a window that has followed it from the start: what that window holds is what a person sees.
fn hear(talk: &mut Talk, log: &mut chat::ChatLog) -> Vec<chat::Event> {
    let told = talk.heard();
    for event in &told {
        log.apply(event.clone());
    }
    told
}

/// A Thread that has begun with `first`, and the log of a window that follows it.
fn begun_with_log(program: &str, first: &str) -> (Talk, chat::ChatLog) {
    let command = program.split_whitespace().map(str::to_string).collect();
    let mut talk = Talk::new(Options { command, prompt: Some(first.into()), ..chatty() });
    talk.up();
    let mut log = chat::ChatLog::default();
    hear(&mut talk, &mut log);
    (talk, log)
}

/// A Thread of Claude Code whose adapter says in its `initialize` that it runs background helpers (`backgroundSubagents`), so that the agent begins turns by itself, with `first` typed, and the log of
/// a window that follows it.
fn begun_with_own_turns(first: &str) -> (Talk, chat::ChatLog) {
    let mut talk = Talk::new(Options { command: vec!["claude-agent-acp".into()], prompt: Some(first.into()), ..chatty() });
    talk.ev(Ev::Start);
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {
        "protocolVersion": 1,
        "agentInfo": {"name": "claude-agent-acp", "version": "0.112.0"},
        "agentCapabilities": {"loadSession": true},
        "authMethods": [],
        "_meta": {"jetbrains": {"air": {"version": 1, "capabilities": ["sessionFailure", "asyncTasks", "backgroundSubagents"]}}, "steering": {"supported": true}},
    }}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    let mut log = chat::ChatLog::default();
    hear(&mut talk, &mut log);
    (talk, log)
}

/// A cycle that the model begins with no prompt open: the adapter says its task, and the model's first words come after it.
fn cycle_begins(talk: &mut Talk, log: &mut chat::ChatLog) {
    talk.update(json!({
        "sessionUpdate": "async_task_spawned", "asyncTaskId": CYCLE, "name": "Claude is working", "taskType": "turn",
        "description": "Background command finished", "showInTranscript": false, "canStop": true,
    }));
    talk.update(said("The background command has finished."));
    hear(talk, log);
}

/// What the agent says at the result of a cycle: the totals, and the end of its task. The turn is over a moment after.
fn cycle_ends(talk: &mut Talk, log: &mut chat::ChatLog) {
    talk.update(totals(43_900, 200_000));
    talk.update(state(CYCLE, "completed", None));
    talk.later(Duration::from_secs(2));
    talk.ev(Ev::Tick);
    hear(talk, log);
}

/// What the agent says of the tokens that the context holds and the window it has.
fn totals(used: u64, size: u64) -> Value {
    json!({"sessionUpdate": "usage_update", "used": used, "size": size})
}

/// The Thread typed a message, as a person does.
fn typed(talk: &mut Talk, text: &str) {
    talk.says(chat::Input::Say { text: text.into(), files: Vec::new() });
}

/// Whether the last prompt that went to the agent was `text`: the turn of those words has begun.
fn began(talk: &Talk, text: &str) -> bool {
    prompts_sent(talk).last().map(String::as_str) == Some(text)
}

/// The words that the Thread was told as the agent's, joined.
fn words_told(told: &[chat::Event]) -> String {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Said { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

/// How many times the Thread was told where the agent compacts, which it learns from the same table.
fn points(told: &[chat::Event]) -> usize {
    told.iter().filter(|event| matches!(event, chat::Event::AutoCompact { .. })).count()
}

/// The finished card of omp's command `/context`, as the bridge tells it, with `report` as its content.
fn omp_report(number: u32, report: &str) -> Value {
    json!({
        "sessionUpdate": "tool_call_update",
        "toolCallId": format!("omp-context-{number}"),
        "kind": crate::activity::SLASH,
        "status": "completed",
        "content": [{"type": "content", "content": {"type": "text", "text": report}}]
    })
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

#[test]
fn the_answer_of_claude_code_to_context_is_told_as_the_parts_of_this_thread_and_its_words_stay_in_the_thread() {
    // Before: the words were told and nothing else, so the tray had the total of the ring to draw and no part of it. After: the same words, and a snapshot of what they say.
    let mut talk = begun_with(CLAUDE, "/context");
    talk.update(said(ANSWER));
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Said { text, .. } if text.contains("Estimated usage by category"))), "the words are where they were: {told:?}");
    let parts = parts_told(&told);
    assert_eq!(parts.len(), 1, "one answer is one snapshot: {told:?}");
    let (snapshot, older) = &parts[0];
    assert!(!older, "an answer that was just given is from now");
    assert_eq!((snapshot.source, snapshot.window, snapshot.total, snapshot.free, snapshot.buffer), (Source::ClaudeContext, Some(200_000), Some(40_200), Some(126_800), Some(33_000)));
    assert_eq!(snapshot.categories.iter().map(|category| category.id.as_str()).collect::<Vec<_>>(), ["system_prompt", "tools", "mcp", "rules", "conversation"]);
    assert_eq!(snapshot.category("rules").map(|category| category.items.len()), Some(2), "the table of memory files lists its files");
    assert!(snapshot.at > 0, "it says when it was made, for a late one to be known");
    assert!(snapshot.basis.who.is_some(), "and for which agent: {:?}", snapshot.basis);
    // The ring is not told anything else because of it but what it was told before (the window of the answer).
    let log = {
        let mut log = chat::ChatLog::default();
        for event in &told {
            log.apply(event.clone());
        }
        log
    };
    assert!(log.context_parts().is_some(), "the log holds what the window was told");
}

#[test]
fn words_that_are_not_the_answer_of_the_agents_own_command_tell_no_parts() {
    // A model that quotes the table in its own words is no answer of the command.
    let mut quoted = begun_with(CLAUDE, "what is in the context window?");
    quoted.update(said(ANSWER));
    assert!(parts_told(&quoted.heard()).is_empty(), "no count is made of what a model says about its context");
    // The command of another agent is that agent's own.
    let mut other = begun_with("/opt/fake/agent --acp", "/context");
    other.update(said(ANSWER));
    assert!(parts_told(&other.heard()).is_empty(), "the table is Claude Code's");
    // Words that are no table, and a table with no count in it.
    let mut plain = begun_with(CLAUDE, "/context");
    plain.update(said("Your context is fine, nothing to see here."));
    plain.update(said("### Estimated usage by category\n\n| Category | Tokens | Percentage |\n|---|---|---|\n| Messages | lots | many |"));
    assert!(parts_told(&plain.heard()).is_empty(), "an answer that says no count is no snapshot");
}

#[test]
fn a_window_that_comes_later_is_told_the_parts_again_and_whether_a_turn_has_begun_since() {
    let mut talk = begun_with(CLAUDE, "/context");
    talk.update(said(ANSWER));
    let first = parts_told(&talk.heard());
    assert_eq!(first.len(), 1);
    talk.says(chat::Input::Resend);
    let again = talk.heard();
    let late = parts_told(&again);
    assert_eq!(late.len(), 1, "a window that was not there is told what the Thread holds: {again:?}");
    assert_eq!((late[0].0.at, late[0].1), (first[0].0.at, false), "the same snapshot, as it was made, and from now");
    // The turn of the lookup is over, and a message of the person begins another: what was said of the context is of before it, and a window that comes later is told so.
    prompt_ends(&mut talk);
    talk.heard();
    talk.says(chat::Input::Say { text: "and now something else".into(), files: Vec::new() });
    talk.heard();
    talk.says(chat::Input::Resend);
    let later = parts_told(&talk.heard());
    assert_eq!(later.len(), 1);
    assert_eq!((later[0].0.at, later[0].1), (first[0].0.at, true), "it is not drawn as if it were the context now");
}

#[test]
fn a_message_that_waited_behind_a_turn_makes_the_parts_older_when_its_turn_begins_from_the_queue() {
    // A turn is at work, and `/context` and then another message are typed while it works: both wait, and each begins from the queue with no message told to a window with it, only that the turn
    // started. Before, the answer stayed from now through the turn of the message that came after it, and a tray drew it against the figures that had moved on.
    let mut talk = begun_with(CLAUDE, "keep working");
    for text in ["/context", "and now something else"] {
        talk.says(chat::Input::Say { text: text.into(), files: Vec::new() });
    }
    talk.heard();
    let prompts = |talk: &Talk| -> Vec<String> {
        talk.sent.iter().filter(|frame| frame["method"] == "session/prompt").map(|frame| frame["params"]["prompt"][0]["text"].as_str().unwrap_or_default().to_string()).collect()
    };
    prompt_ends(&mut talk);
    assert_eq!(prompts(&talk).last().map(String::as_str), Some("/context"), "the command that waited goes next, once: {:?}", prompts(&talk));
    talk.update(said(ANSWER));
    let first = parts_told(&talk.heard());
    assert_eq!(first.len(), 1, "the answer of the command that waited is read as the answer of one that was typed at rest");
    assert!(!first[0].1, "it is from now while the turn of the command goes on");
    talk.says(chat::Input::Resend);
    assert_eq!(parts_told(&talk.heard()).first().map(|(_, older)| *older), Some(false), "and a window that comes in that turn is told so");
    // The turn of the command is over and the message that waited behind it begins: a turn begins, and what was said is of before it.
    prompt_ends(&mut talk);
    assert_eq!(prompts(&talk).last().map(String::as_str), Some("and now something else"), "{:?}", prompts(&talk));
    talk.heard();
    talk.says(chat::Input::Resend);
    let later = parts_told(&talk.heard());
    assert_eq!(later.len(), 1);
    assert_eq!((later[0].0.at, later[0].1), (first[0].0.at, true), "the same snapshot, as it was made, and no longer from now");
}

#[test]
fn the_answer_of_omp_to_context_is_told_as_parts_from_its_finished_command_card() {
    let mut talk = omp_thread();
    talk.says(chat::Input::Say { text: "/context".into(), files: Vec::new() });
    talk.update(json!({
        "sessionUpdate": "tool_call_update",
        "toolCallId": "omp-context-1",
        "kind": crate::activity::SLASH,
        "status": "completed",
        "content": [{"type": "content", "content": {"type": "text", "text": OMP}}]
    }));
    let told = talk.heard();
    let parts = parts_told(&told);
    assert_eq!(parts.len(), 1, "{told:?}");
    assert_eq!((parts[0].0.source, parts[0].0.window, parts[0].0.free), (Source::OmpContext, Some(200_000), Some(124_000)));
    assert_eq!(parts[0].0.categories.iter().map(|category| category.id.as_str()).collect::<Vec<_>>(), ["system_prompt", "tools", "conversation"]);
}

#[test]
fn a_table_that_comes_late_into_the_next_turn_of_the_person_is_no_breakdown_whenever_in_that_turn_it_comes() {
    // The agent let its turn for `/context` end without the table (the Thread was told that it answered nothing) and the person went on. The table is released into the turn of the next message:
    // before the first words of that turn, after them, and after the totals have moved. That turn did not ask for it, so the tray gets nothing from it and where the agent compacts is not moved, and the
    // words stay where the agent said them.
    for (when, words_first, totals_first) in [("before the first words", false, false), ("after the first words", true, false), ("after the totals", true, true)] {
        let (mut talk, mut log) = begun_with_log(CLAUDE, "/context");
        prompt_ends(&mut talk);
        typed(&mut talk, "and now something else");
        hear(&mut talk, &mut log);
        assert!(began(&talk, "and now something else"), "{when}: the premise: the next turn began: {:?}", prompts_sent(&talk));
        if words_first {
            talk.update(said("Something else it is."));
        }
        if totals_first {
            talk.update(totals(43_900, 200_000));
        }
        hear(&mut talk, &mut log);
        talk.update(said(ANSWER));
        let told = hear(&mut talk, &mut log);
        assert!(words_told(&told).contains("Estimated usage by category"), "{when}: the words stay in the Thread: {told:?}");
        assert!(parts_told(&told).is_empty(), "{when}: a table that this turn did not ask for is no breakdown: {told:?}");
        assert_eq!(points(&told), 0, "{when}: and it does not say where the agent compacts: {told:?}");
        assert!(log.context_parts().is_none(), "{when}: the window holds nothing of it");
        // The turn is over, and a window that comes later is told nothing either.
        prompt_ends(&mut talk);
        hear(&mut talk, &mut log);
        talk.says(chat::Input::Resend);
        assert!(parts_told(&talk.heard()).is_empty(), "{when}: a window that comes later is told none");
    }
}

#[test]
fn the_breakdown_from_before_stays_what_the_thread_holds_as_older_while_a_table_comes_late_into_the_next_turn() {
    // What is held was made for the first `/context`. The second was typed and its turn ended with no table, and a message of the person began the next turn. The table of the second comes into that
    // turn, before its first words and again after the totals moved: the Thread keeps the breakdown that it has, marked as the older one it is, and takes nothing of the late table, whose three
    // categories are none of its five.
    let (mut talk, mut log) = begun_with_log(CLAUDE, "/context");
    talk.update(said(ANSWER));
    let first = parts_told(&hear(&mut talk, &mut log));
    assert_eq!(first.len(), 1, "the premise: the first command was read");
    prompt_ends(&mut talk);
    typed(&mut talk, "/context");
    prompt_ends(&mut talk);
    hear(&mut talk, &mut log);
    typed(&mut talk, "and now something else");
    hear(&mut talk, &mut log);
    assert!(began(&talk, "and now something else"), "the premise: the next turn began: {:?}", prompts_sent(&talk));
    assert_eq!(log.context_parts().map(|held| held.fresh), Some(Fresh::Older), "the premise: a message began a turn after it was made");
    for when in ["before the first words", "after the totals"] {
        if when == "after the totals" {
            talk.update(said("Something else it is."));
            talk.update(totals(43_900, 200_000));
            hear(&mut talk, &mut log);
        }
        talk.update(said(LATER));
        let told = hear(&mut talk, &mut log);
        assert!(parts_told(&told).is_empty(), "{when}: {told:?}");
        let held = log.context_parts().expect("the breakdown from before is held");
        assert_eq!((held.snapshot.at, held.fresh, held.snapshot.categories.len()), (first[0].0.at, Fresh::Older, 5), "{when}: it is what it was, and marked as older");
    }
    prompt_ends(&mut talk);
    hear(&mut talk, &mut log);
    talk.says(chat::Input::Resend);
    let late = parts_told(&talk.heard());
    assert_eq!(late.len(), 1);
    assert_eq!((late[0].0.at, late[0].1, late[0].0.total), (first[0].0.at, true, Some(40_200)), "a window that comes later is told the same, as older");
}

#[test]
fn a_table_in_a_turn_that_the_agent_begins_by_itself_is_no_answer_of_the_command_typed_before_it() {
    // The command was answered and its turn is over. A cycle of the model's own begins (a background command has finished), and in it comes a table of the same shape: the late release of an earlier
    // `/context`, or the model quoting one. The command belongs to the turn that it was typed in; a turn that the agent begins is another, and no person asked its words for the breakdown. Before, the
    // command stayed what the Thread read the agent's words for until the person's next message, so this table became the breakdown, from now, and moved where the agent compacts.
    let (mut talk, mut log) = begun_with_own_turns("/context");
    talk.update(said(ANSWER));
    let first = parts_told(&hear(&mut talk, &mut log));
    assert_eq!(first.len(), 1, "the premise: the command that was typed was read");
    prompt_ends(&mut talk);
    hear(&mut talk, &mut log);
    cycle_begins(&mut talk, &mut log);
    assert!(talk.engine.in_own_turn(), "the premise: the Thread is in a turn that the agent began");
    assert_eq!(log.context_parts().map(|held| held.fresh), Some(Fresh::Older), "the premise: the breakdown from before is marked as older");
    for when in ["after the first words of the cycle", "after the totals"] {
        if when == "after the totals" {
            talk.update(totals(43_900, 200_000));
            hear(&mut talk, &mut log);
        }
        talk.update(said(LATER));
        let told = hear(&mut talk, &mut log);
        assert!(words_told(&told).contains("Estimated usage by category"), "{when}: the words stay in the Thread: {told:?}");
        assert!(parts_told(&told).is_empty(), "{when}: a table in a turn that no one asked it of is no breakdown: {told:?}");
        assert_eq!(points(&told), 0, "{when}: and it does not say where the agent compacts: {told:?}");
        let held = log.context_parts().expect("the breakdown from before is held");
        assert_eq!((held.snapshot.at, held.fresh, held.snapshot.categories.len()), (first[0].0.at, Fresh::Older, 5), "{when}: it is what it was, and marked as older");
    }
    // The cycle is over, and a window that comes later is told the breakdown that was made, as older.
    cycle_ends(&mut talk, &mut log);
    assert!(!talk.engine.in_own_turn(), "the premise: the cycle is over");
    talk.says(chat::Input::Resend);
    let late = parts_told(&talk.heard());
    assert_eq!(late.len(), 1);
    assert_eq!((late[0].0.at, late[0].1, late[0].0.categories.len()), (first[0].0.at, true, 5), "a window that comes later is told the breakdown that was made, as older");
    // The person types the command again, and the answer to it is read, once.
    typed(&mut talk, "/context");
    hear(&mut talk, &mut log);
    talk.update(said(LATER));
    let told = hear(&mut talk, &mut log);
    let now = parts_told(&told);
    assert_eq!(now.len(), 1, "the command that was typed is answered: {told:?}");
    assert_eq!((now[0].1, now[0].0.categories.len(), now[0].0.total), (false, 3, Some(43_900)), "from now, with the categories of that table and no others");
    assert_eq!(prompts_sent(&talk), ["/context", "/context"], "each was typed by the person, and the Thread sent no other");
}

#[test]
fn a_report_in_a_turn_that_omp_begins_by_itself_is_no_answer_of_the_command_typed_before_it() {
    // omp hands the words of a helper that has ended back to its model as a run of its own, with no prompt of ours open: the same rule as for the cycle of Claude Code. A finished card of the same shape
    // as the report comes in that run; the command was typed in an earlier turn, and the card is read for nothing.
    let mut talk = omp_thread();
    typed(&mut talk, "/context");
    talk.update(omp_report(1, OMP));
    let first = parts_told(&talk.heard());
    assert_eq!(first.len(), 1, "the premise: the command that was typed was read");
    prompt_ends(&mut talk);
    talk.heard();
    talk.update(said("The helper has ended."));
    talk.heard();
    assert!(talk.engine.in_own_turn(), "the premise: the Thread is in a run that omp began");
    talk.update(omp_report(2, &omp_later()));
    let told = talk.heard();
    assert!(parts_told(&told).is_empty(), "a report in a turn that no one asked it of is no breakdown: {told:?}");
    talk.says(chat::Input::Resend);
    let late = parts_told(&talk.heard());
    assert_eq!(late.len(), 1);
    assert_eq!((late[0].0.at, late[0].1, late[0].0.free), (first[0].0.at, true, Some(124_000)), "a window that comes later is told the report that was made, as older");
    // The run is over when omp has been quiet for a while, and the command typed again is answered and read.
    talk.later(Duration::from_secs(13));
    talk.ev(Ev::Tick);
    talk.heard();
    assert!(!talk.engine.in_own_turn(), "the premise: the run is over");
    typed(&mut talk, "/context");
    talk.update(omp_report(3, &omp_later()));
    let now = parts_told(&talk.heard());
    assert_eq!(now.len(), 1, "the command that was typed is answered");
    assert_eq!((now[0].1, now[0].0.free), (false, Some(120_200)), "from now, with the counts of that report");
}

#[test]
fn a_report_of_omp_that_comes_late_into_the_next_turn_of_the_person_is_no_breakdown() {
    // The turn for `/context` ended with nothing said and the person went on; the card of the command is finished in that turn.
    let mut talk = omp_thread();
    typed(&mut talk, "/context");
    prompt_ends(&mut talk);
    typed(&mut talk, "and now something else");
    talk.heard();
    assert!(began(&talk, "and now something else"), "the premise: the next turn began: {:?}", prompts_sent(&talk));
    for report in [omp_report(1, OMP), omp_report(2, &omp_later())] {
        talk.update(report);
        let told = talk.heard();
        assert!(parts_told(&told).is_empty(), "a card that this turn did not ask for is no breakdown: {told:?}");
    }
    prompt_ends(&mut talk);
    talk.heard();
    talk.says(chat::Input::Resend);
    assert!(parts_told(&talk.heard()).is_empty(), "a window that comes later is told none");
}

#[test]
fn a_table_of_a_command_that_was_stopped_is_no_answer_of_the_turn_after_it_and_the_command_typed_again_is_answered_once() {
    // The person presses Stop on the command before anything came, and the agent says that the turn was cancelled. The person goes on with other words, and the table that the agent kept is released into
    // that turn: it is no breakdown, and no category is made of the totals that the agent says. The command typed again is answered, read once, and no request was made by the Thread.
    let (mut talk, mut log) = begun_with_log(CLAUDE, "/context");
    talk.says(chat::Input::Cancel);
    let id = last_prompt(&talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "cancelled"}}));
    hear(&mut talk, &mut log);
    assert_eq!(cancels(&talk), 1, "the premise: the agent was asked to stop once");
    typed(&mut talk, "and now something else");
    hear(&mut talk, &mut log);
    talk.update(said("Something else it is."));
    talk.update(totals(43_900, 200_000));
    hear(&mut talk, &mut log);
    assert!(log.context_parts().is_none(), "the totals say how much, and no part of it: no category is made up");
    talk.update(said(ANSWER));
    let told = hear(&mut talk, &mut log);
    assert!(parts_told(&told).is_empty(), "the table of a command that was stopped is no breakdown in the turn after it: {told:?}");
    assert_eq!(points(&told), 0, "and it does not say where the agent compacts: {told:?}");
    assert!(log.context_parts().is_none(), "the window holds nothing of it");
    prompt_ends(&mut talk);
    hear(&mut talk, &mut log);
    typed(&mut talk, "/context");
    hear(&mut talk, &mut log);
    talk.update(said(LATER));
    let told = hear(&mut talk, &mut log);
    let now = parts_told(&told);
    assert_eq!(now.len(), 1, "the command that was typed again is answered: {told:?}");
    assert_eq!(now[0].0.categories.iter().map(|category| category.id.as_str()).collect::<Vec<_>>(), ["system_prompt", "tools", "conversation"], "the categories of that table, and no others");
    assert_eq!(log.context_parts().map(|held| (held.snapshot.at, held.fresh)), Some((now[0].0.at, Fresh::Current)));
    prompt_ends(&mut talk);
    assert_eq!(prompts_sent(&talk), ["/context", "and now something else", "/context"], "each was typed by the person, and the Thread sent no other");
}

#[test]
fn a_command_that_waited_and_was_taken_back_for_other_words_is_never_sent_and_a_table_in_the_words_turn_is_no_breakdown() {
    // `/context` is typed while a turn works, so it waits; the person takes it back and says something else in its place, which begins from the queue at the end of the turn. Nothing of the command
    // goes to the agent, so a table that comes in the turn of the other words is the agent's own, whether the replacement is plain words or another command. The command typed afterwards is answered
    // and read once.
    for replacement in ["what is in my context?", "/cost"] {
        let (mut talk, mut log) = begun_with_log(CLAUDE, "keep working");
        typed(&mut talk, "/context");
        talk.says(chat::Input::Unqueue { at: 0, text: "/context".into() });
        typed(&mut talk, replacement);
        hear(&mut talk, &mut log);
        assert_eq!(talk.engine.waiting(), [replacement.to_string()], "{replacement}: what waits is the replacement alone");
        prompt_ends(&mut talk);
        hear(&mut talk, &mut log);
        assert_eq!(prompts_sent(&talk), ["keep working", replacement], "{replacement}: the command that was taken back is not sent, and none is sent in its place");
        talk.update(said(ANSWER));
        let told = hear(&mut talk, &mut log);
        assert!(words_told(&told).contains("Estimated usage by category"), "{replacement}: the words stay in the Thread: {told:?}");
        assert!(parts_told(&told).is_empty(), "{replacement}: a table in the turn of other words is no breakdown: {told:?}");
        assert_eq!(points(&told), 0, "{replacement}: and it does not say where the agent compacts: {told:?}");
        prompt_ends(&mut talk);
        hear(&mut talk, &mut log);
        typed(&mut talk, "/context");
        hear(&mut talk, &mut log);
        talk.update(said(LATER));
        let now = parts_told(&hear(&mut talk, &mut log));
        assert_eq!(now.len(), 1, "{replacement}: the command typed at rest is answered");
        assert_eq!((now[0].1, now[0].0.categories.len()), (false, 3), "{replacement}: from now, with the categories of that table");
        assert_eq!(prompts_sent(&talk), ["keep working", replacement, "/context"], "{replacement}: the command went once, when the person typed it at rest");
    }
}
