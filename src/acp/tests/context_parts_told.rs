//! What the Thread is told of what its context is made of. The ring says a total (`Usage`) and nothing more; Claude Code and omp say the parts only when they are asked `/context`, and then as words.
//! Before this the words stayed words in the Thread and the tray had nothing but the total to draw; now the engine reads the answer to a `/context` that a person gave and tells the Thread a snapshot
//! (`Event::ContextParts`), for the session, the agent and the model it was said for, and tells it again to a window that comes later. Nothing is asked by the engine; any other words, another agent's
//! and an answer that is not the agent's table tell nothing. The shapes are those of the recordings; no agent runs here.

use super::*;
use crate::chat::parts::{Source, Snapshot};

const CLAUDE: &str = "npx -y @agentclientprotocol/claude-agent-acp";

/// The answer of Claude Code to `/context`: the line of tokens, the table of categories with the free space and the buffer for compaction in it, and the table of what is in one of them.
const ANSWER: &str = "## Context Usage\n\n**Model:** claude-sonnet-4-5  \n**Tokens:** 40.2k / 200.0k (20%)\n\n### Estimated usage by category\n\n\
| Category | Tokens | Percentage |\n|----------|--------|------------|\n\
| System prompt | 2.7k | 1.3% |\n| System tools | 16.8k | 8.4% |\n| MCP tools | 5.1k | 2.5% |\n| Memory files | 3.0k | 1.5% |\n| Messages | 12.6k | 6.3% |\n\
| Free space | 126.8k | 63.4% |\n| Autocompact buffer | 33.0k | 16.5% |\n\n\
### Memory Files\n\n| Type | Path | Tokens |\n|------|------|--------|\n| Project | /work/app/CLAUDE.md | 2.1k |\n| User | /home/me/.claude/CLAUDE.md | 0.9k |\n";

/// The report of omp to `/context`: the header, a line for each category that has tokens, the reserve and the free room.
const OMP: &str = "Context window: 200000 tokens (23% used)\n\n  System prompt    \u{2588}\u{2588}\u{2591}\u{2591}\u{2591}\u{2591}\u{2591}\u{2591}\u{2591}\u{2591} 6200 tokens\n  System tools     \u{2588}\u{2588}\u{2588}\u{2591}\u{2591}\u{2591}\u{2591}\u{2591}\u{2591}\u{2591} 12400 tokens\n  Messages         \u{2588}\u{2588}\u{2588}\u{2588}\u{2591}\u{2591}\u{2591}\u{2591}\u{2591}\u{2591} 27400 tokens\n  Auto-compact buf \u{2591}\u{2591}\u{2591}\u{2591}\u{2591}\u{2591}\u{2591}\u{2591}\u{2591}\u{2591} 30000 tokens\n  Free             \u{2593}\u{2593}\u{2593}\u{2593}\u{2593}\u{2593}\u{2593}\u{2593}\u{2593}\u{2593} 124000 tokens\n";

fn begun_with(program: &str, first: &str) -> Talk {
    let command = program.split_whitespace().map(str::to_string).collect();
    let mut talk = Talk::new(Options { command, prompt: Some(first.into()), ..chatty() });
    talk.up();
    talk.heard();
    talk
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
